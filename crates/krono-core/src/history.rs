use std::{collections::VecDeque, time::SystemTime};

use crate::SystemSnapshot;

/// Bufer Circular generico de capacidad fija
#[derive(Debug, Clone)]
pub struct RingBuffer<T> {
    capacity: usize,
    items: VecDeque<T>,
}

impl<T> RingBuffer<T> {
    /// Crear bufer circular con capacidad maxima indicada
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            items: VecDeque::with_capacity(capacity),
        }
    }

    /// Insertar un nuevo elemento, si el bufer esta lleno, descartar el mas antiguo
    pub fn push(&mut self, value: T) {
        if self.capacity == 0 {
            return;
        }

        if self.items.len() == self.capacity {
            self.items.pop_front();
        }

        self.items.push_back(value);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn latest(&self) -> Option<&T> {
        self.items.back()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, T> {
        self.items.iter()
    }
}

/// Punto Historico Compactado
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricsSample {
    pub timestamp: SystemTime,
    pub cpu_global_usage: f32,
    pub memory_usage_percent: f32,
    pub memory_used_bytes: u64,
}

impl From<&SystemSnapshot> for MetricsSample {
    fn from(snapshot: &SystemSnapshot) -> Self {
        Self {
            timestamp: snapshot.timestamp,
            cpu_global_usage: snapshot.cpu.global_usage,
            memory_usage_percent: snapshot.memory.usage_percent(),
            memory_used_bytes: snapshot.memory.used_bytes,
        }
    }
}

/// Historial acotado en los ultimos N ticks del CPU y memoria
#[derive(Debug, Clone)]
pub struct MetricsHistory {
    samples: RingBuffer<MetricsSample>,
}

impl MetricsHistory {
    /// Historial que mantiene max_samples lecturas mas recientes
    pub fn new(max_samples: usize) -> Self {
        Self {
            samples: RingBuffer::new(max_samples),
        }
    }

    /// Extraer los datos agregados de una snapshot y agregar al historial
    pub fn record(&mut self, snapshot: &SystemSnapshot) {
        self.samples.push(MetricsSample::from(snapshot));
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.samples.capacity()
    }

    pub fn latest(&self) -> Option<&MetricsSample> {
        self.samples.latest()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, MetricsSample> {
        self.samples.iter()
    }

    /// Serie cronologica del uso global de CPU
    pub fn cpu_series(&self) -> Vec<f32> {
        self.samples.iter().map(|s| s.cpu_global_usage).collect()
    }

    /// Serie cronologica del porcentaje de RAM usada
    pub fn memory_series(&self) -> Vec<f32> {
        self.samples
            .iter()
            .map(|s| s.memory_usage_percent)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use crate::{
        SystemSnapshot,
        history::{MetricsHistory, RingBuffer},
        models::{CpuMetrics, MemoryMetrics},
    };

    fn fake_snapshot(cpu: f32, used_ram: u64, total_ram: u64) -> SystemSnapshot {
        SystemSnapshot {
            timestamp: SystemTime::UNIX_EPOCH,
            cpu: CpuMetrics {
                global_usage: cpu,
                per_core_usage: vec![cpu],
                physical_core_count: Some(1),
            },
            memory: MemoryMetrics {
                total_bytes: total_ram,
                used_bytes: used_ram,
                available_bytes: total_ram.saturating_sub(used_ram),
                swap_total_bytes: 0,
                swap_used_bytes: 0,
            },
            disks: Vec::new(),
            processes: Vec::new(),
        }
    }

    #[test]
    fn ring_buffer_overwrites_oldest_when_full() {
        let mut buf = RingBuffer::new(3);
        buf.push(10);
        buf.push(20);
        buf.push(30);
        buf.push(40);

        let collected: Vec<i32> = buf.iter().copied().collect();
        assert_eq!(collected, vec![20, 30, 40]);
        assert_eq!(buf.latest(), Some(&40));
    }

    #[test]
    fn ring_buffer_with_zero_capacity_stays_empty() {
        let mut buf = RingBuffer::new(0);
        buf.push(1);
        assert!(buf.is_empty());
        assert_eq!(buf.latest(), None);
    }

    #[test]
    fn metrics_history_keeps_last_n_samples_in_order() {
        let mut history = MetricsHistory::new(2);
        history.record(&fake_snapshot(10.0, 25, 100));
        history.record(&fake_snapshot(50.0, 50, 100));
        history.record(&fake_snapshot(80.0, 75, 100));

        assert_eq!(history.len(), 2);
        assert_eq!(history.cpu_series(), vec![50.0, 80.0]);
        assert_eq!(history.memory_series(), vec![50.0, 75.0]);
    }
}
