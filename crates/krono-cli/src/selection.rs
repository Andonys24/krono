use std::ops::Range;

/// Estado reutilizable de seleccion
#[derive(Debug, Clone)]
pub struct KeyedSelection<K> {
    selected_index: Option<usize>,
    selected_key: Option<K>,
    offset: usize,
}

impl<K> Default for KeyedSelection<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> KeyedSelection<K> {
    pub fn new() -> Self {
        Self {
            selected_index: None,
            selected_key: None,
            offset: 0,
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_key(&self) -> Option<&K> {
        self.selected_key.as_ref()
    }

    /// Reancla la selección al mismo elemento tras un refresco, filtro o reordenamiento.
    pub fn sync<T>(&mut self, items: &[T], key_of: impl Fn(&T) -> &K)
    where
        K: Clone + PartialEq,
    {
        if items.is_empty() {
            self.clear();
            return;
        }

        if let Some(key) = &self.selected_key
            && let Some(idx) = items.iter().position(|item| key_of(item) == key)
        {
            self.selected_index = Some(idx);
            return;
        }

        let fallback = self.selected_index.unwrap_or(0).min(items.len() - 1);
        self.select_at(items, fallback, key_of);
    }

    /// Desplaza la selección `delta` posiciones (negativo arriba, positivo abajo) sin salir de rango.
    pub fn move_by<T>(&mut self, items: &[T], delta: isize, key_of: impl Fn(&T) -> &K)
    where
        K: Clone + PartialEq,
    {
        if items.is_empty() {
            self.clear();
            return;
        }

        let current = self
            .selected_key
            .as_ref()
            .and_then(|key| items.iter().position(|item| key_of(item) == key))
            .or(self.selected_index)
            .unwrap_or(0)
            .min(items.len() - 1);

        let next = current.saturating_add_signed(delta).min(items.len() - 1);
        self.select_at(items, next, key_of);
    }

    pub fn select_first<T>(&mut self, items: &[T], key_of: impl Fn(&T) -> &K)
    where
        K: Clone,
    {
        if items.is_empty() {
            self.clear();
            return;
        }
        self.select_at(items, 0, key_of);
    }

    pub fn select_last<T>(&mut self, items: &[T], key_of: impl Fn(&T) -> &K)
    where
        K: Clone,
    {
        if items.is_empty() {
            self.clear();
            return;
        }
        self.select_at(items, items.len() - 1, key_of);
    }

    /// Calcula el rango `start..end` visible en un viewport de altura `viewport_len`,
    /// ajustando `offset` para mantener siempre visible el elemento seleccionado.
    pub fn visible_range(&mut self, total_items: usize, viewport_len: usize) -> Range<usize> {
        if total_items == 0 || viewport_len == 0 {
            self.offset = 0;
            return 0..0;
        }

        let max_offset = total_items.saturating_sub(viewport_len);
        self.offset = self.offset.min(max_offset);

        if let Some(selected) = self.selected_index {
            let clamped = selected.min(total_items - 1);
            if clamped < self.offset {
                self.offset = clamped;
            } else if clamped >= self.offset + viewport_len {
                self.offset = clamped + 1 - viewport_len;
            }
        }

        let end = (self.offset + viewport_len).min(total_items);
        self.offset..end
    }

    fn select_at<T>(&mut self, items: &[T], idx: usize, key_of: impl Fn(&T) -> &K)
    where
        K: Clone,
    {
        self.selected_index = Some(idx);
        self.selected_key = Some(key_of(&items[idx]).clone());
    }

    fn clear(&mut self) {
        self.selected_index = None;
        self.selected_key = None;
        self.offset = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_movement_and_tracks_key_across_reorders() {
        let mut sel = KeyedSelection::<u32>::new();
        let items = [(10, "a"), (20, "b"), (30, "c")];

        sel.sync(&items, |x| &x.0);
        assert_eq!(sel.selected_index(), Some(0));

        sel.move_by(&items, 1, |x| &x.0);
        assert_eq!(sel.selected_key(), Some(&20));

        let reordered = [(30, "c"), (10, "a"), (20, "b")];
        sel.sync(&reordered, |x| &x.0);
        assert_eq!(sel.selected_index(), Some(2));
        assert_eq!(sel.selected_key(), Some(&20));

        sel.move_by(&reordered, 10, |x| &x.0);
        assert_eq!(sel.selected_index(), Some(2));

        let shrunk = [(30, "c"), (10, "a")];
        sel.sync(&shrunk, |x| &x.0);
        assert_eq!(sel.selected_index(), Some(1));
        assert_eq!(sel.selected_key(), Some(&10));
    }

    #[test]
    fn visible_range_slides_with_selection_in_compact_viewport() {
        let mut sel = KeyedSelection::<String>::new();
        let disks = vec!["C:\\".to_string(), "E:\\".to_string(), "F:\\".to_string()];

        sel.sync(&disks, |d| d);
        assert_eq!(sel.visible_range(disks.len(), 2), 0..2);

        sel.move_by(&disks, 1, |d| d);
        assert_eq!(sel.visible_range(disks.len(), 2), 0..2);

        sel.move_by(&disks, 1, |d| d);
        assert_eq!(sel.visible_range(disks.len(), 2), 1..3);

        sel.select_first(&disks, |d| d);
        assert_eq!(sel.visible_range(disks.len(), 2), 0..2);
    }
}
