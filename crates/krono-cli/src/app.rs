use std::{thread, time::Duration};

use krono_core::{
    MIN_CPU_REFRESH_INTERVAL, MetricsHistory, ProcessAction, ProcessError, ProcessQuery,
    ProcessSortBy, SortDirection, SystemCollector, SystemSnapshot,
};
use ratatui::{Frame, widgets::TableState};

use crate::{
    input::{Action, InputMode},
    selection::KeyedSelection,
    ui,
};

const PAGE_STEP: isize = 10;

/// Panel que recibe las teclas de navegación vertical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPanel {
    Processes,
    Disks,
}

impl FocusPanel {
    pub fn toggle(self) -> Self {
        match self {
            Self::Processes => Self::Disks,
            Self::Disks => Self::Processes,
        }
    }
}

/// Acción destructiva pendiente de confirmación sobre un PID concreto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingProcessAction {
    pub pid: u32,
    pub name: String,
    pub action: ProcessAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusMessage {
    pub text: String,
    pub kind: StatusKind,
}

/// Estado princial de la aplicacion
pub struct App {
    collector: SystemCollector,
    pub(crate) history: MetricsHistory,
    pub(crate) snapshot: SystemSnapshot,
    pub(crate) query: ProcessQuery,
    pub(crate) focus: FocusPanel,
    pub(crate) process_selection: KeyedSelection<u32>,
    pub(crate) disk_selection: KeyedSelection<String>,
    pub(crate) table_state: TableState,
    pub(crate) input_mode: InputMode,
    pub(crate) search_input: String,
    search_backup: String,
    pub(crate) pending_action: Option<PendingProcessAction>,
    pub(crate) status_message: Option<StatusMessage>,
    pub refresh_interval: Duration,
    pub should_quit: bool,
}

impl App {
    /// Inicializar el recolector y tomar primera snapshot
    pub fn new(refresh_interval: Duration) -> Self {
        let mut collector = SystemCollector::new();
        thread::sleep(MIN_CPU_REFRESH_INTERVAL);

        let snapshot = collector.collect();
        let mut history = MetricsHistory::new(256);
        history.record(&snapshot);

        let mut app = Self {
            collector,
            history,
            snapshot,
            query: ProcessQuery::default(),
            focus: FocusPanel::Processes,
            process_selection: KeyedSelection::new(),
            disk_selection: KeyedSelection::new(),
            table_state: TableState::default(),
            input_mode: InputMode::Normal,
            search_input: String::new(),
            search_backup: String::new(),
            pending_action: None,
            status_message: None,
            refresh_interval,
            should_quit: false,
        };

        app.sync_selections();
        app
    }

    /// Recolectar una nueva snapshot del sistema y guardarla en el historial
    pub fn tick(&mut self) {
        let snapshot = self.collector.collect();
        self.history.record(&snapshot);
        self.snapshot = snapshot;
        self.sync_selections();
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    /// Procesa una accion del usuario
    pub fn handle_action(&mut self, action: Action) -> bool {
        match action {
            Action::Quit => {
                self.quit();
                false
            }
            Action::Escape => {
                if self.focus == FocusPanel::Disks {
                    self.focus = FocusPanel::Processes;
                } else if !self.search_input.is_empty() {
                    self.clear_search();
                } else if self.status_message.is_some() {
                    self.status_message = None;
                } else {
                    self.quit();
                }
                false
            }
            Action::Refresh => {
                self.status_message = None;
                self.tick();
                true
            }
            Action::ToggleFocus => {
                self.status_message = None;
                self.focus = self.focus.toggle();
                false
            }
            Action::MoveUp => {
                self.status_message = None;
                self.move_selection(-1);
                false
            }
            Action::MoveDown => {
                self.status_message = None;
                self.move_selection(1);
                false
            }
            Action::PageUp => {
                self.status_message = None;
                self.move_selection(-PAGE_STEP);
                false
            }
            Action::PageDown => {
                self.status_message = None;
                self.move_selection(PAGE_STEP);
                false
            }
            Action::SelectFirst => {
                self.status_message = None;
                self.select_edge(true);
                false
            }
            Action::SelectLast => {
                self.status_message = None;
                self.select_edge(false);
                false
            }
            Action::SortBy(sort_by) => {
                self.status_message = None;
                self.set_sort(sort_by);
                false
            }
            Action::ToggleSortDirection => {
                self.status_message = None;
                self.toggle_sort_direction();
                false
            }
            Action::EnterSearch => {
                self.status_message = None;
                self.search_backup = self.search_input.clone();
                self.input_mode = InputMode::Search;
                false
            }
            Action::SearchChar(ch) => {
                self.search_input.push(ch);
                self.apply_search_buffer();
                false
            }
            Action::SearchBackspace => {
                self.search_input.pop();
                self.apply_search_buffer();
                false
            }
            Action::ConfirmSearch => {
                self.input_mode = InputMode::Normal;
                false
            }
            Action::CancelSearch => {
                self.search_input = self.search_backup.clone();
                self.apply_search_buffer();
                self.input_mode = InputMode::Normal;
                false
            }
            Action::RequestProcess(proc_action) => {
                self.request_process_action(proc_action);
                false
            }
            Action::ConfirmProcess => self.execute_pending_action(),
            Action::CancelProcess => {
                self.pending_action = None;
                self.input_mode = InputMode::Normal;
                false
            }
        }
    }

    /// Delega el renderizado completo al módulo `ui`.
    pub fn render(&mut self, frame: &mut Frame) {
        ui::render(frame, self);
    }

    /// Mantiene la seleccion sincronizada con el mismo PID tras cada tick, filtro o reordenamiento.
    fn sync_selections(&mut self) {
        let visible = self.query.apply(&self.snapshot.processes);
        self.process_selection.sync(&visible, |p| &p.pid);
        self.table_state
            .select(self.process_selection.selected_index());

        self.disk_selection
            .sync(&self.snapshot.disks, |d| &d.mount_point);
    }

    fn move_selection(&mut self, delta: isize) {
        match self.focus {
            FocusPanel::Processes => {
                let visible = self.query.apply(&self.snapshot.processes);
                self.process_selection.move_by(&visible, delta, |p| &p.pid);
                self.table_state
                    .select(self.process_selection.selected_index());
            }
            FocusPanel::Disks => {
                self.disk_selection
                    .move_by(&self.snapshot.disks, delta, |d| &d.mount_point);
            }
        }
    }

    fn select_edge(&mut self, first: bool) {
        match self.focus {
            FocusPanel::Processes => {
                let visible = self.query.apply(&self.snapshot.processes);
                if first {
                    self.process_selection.select_first(&visible, |p| &p.pid);
                } else {
                    self.process_selection.select_last(&visible, |p| &p.pid);
                }
                self.table_state
                    .select(self.process_selection.selected_index());
            }
            FocusPanel::Disks => {
                if first {
                    self.disk_selection
                        .select_first(&self.snapshot.disks, |d| &d.mount_point);
                } else {
                    self.disk_selection
                        .select_last(&self.snapshot.disks, |d| &d.mount_point);
                }
            }
        }
    }

    fn set_sort(&mut self, sort_by: ProcessSortBy) {
        if self.query.sort_by == sort_by {
            self.toggle_sort_direction();
            return;
        }

        self.query.sort_by = sort_by;
        self.query.direction = match sort_by {
            ProcessSortBy::Cpu | ProcessSortBy::Memory => SortDirection::Descending,
            ProcessSortBy::Pid | ProcessSortBy::Name => SortDirection::Ascending,
        };
        self.sync_selections();
    }

    fn toggle_sort_direction(&mut self) {
        self.query.direction = match self.query.direction {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        };
        self.sync_selections();
    }

    fn apply_search_buffer(&mut self) {
        let trimmed = self.search_input.trim();
        self.query.filter = (!trimmed.is_empty()).then(|| self.search_input.clone());
        self.sync_selections();
    }

    fn clear_search(&mut self) {
        self.search_input.clear();
        self.search_backup.clear();
        self.query.filter = None;
        self.sync_selections();
    }

    fn request_process_action(&mut self, action: ProcessAction) {
        if self.focus != FocusPanel::Processes {
            return;
        }

        let visible = self.query.apply(&self.snapshot.processes);
        let target = self
            .process_selection
            .selected_key()
            .and_then(|&pid| visible.iter().find(|p| p.pid == pid).copied())
            .or_else(|| {
                self.process_selection
                    .selected_index()
                    .and_then(|idx| visible.get(idx).copied())
            });

        let Some(proc_) = target else {
            return;
        };

        self.pending_action = Some(PendingProcessAction {
            pid: proc_.pid,
            name: proc_.name.clone(),
            action,
        });
        self.status_message = None;
        self.input_mode = InputMode::ConfirmAction;
    }

    fn execute_pending_action(&mut self) -> bool {
        self.input_mode = InputMode::Normal;
        let Some(pending) = self.pending_action.take() else {
            return false;
        };

        match self.collector.control_process(pending.pid, pending.action) {
            Ok(()) => {
                self.status_message = Some(StatusMessage {
                    text: format!(
                        "Señal '{}' enviada a {} (PID {})",
                        pending.action, pending.name, pending.pid
                    ),
                    kind: StatusKind::Info,
                });
                self.tick();
                true
            }
            Err(err) => {
                self.status_message = Some(StatusMessage {
                    text: format_process_error(err),
                    kind: StatusKind::Error,
                });
                false
            }
        }
    }
}

fn format_process_error(err: ProcessError) -> String {
    match err {
        ProcessError::NotFound { pid } => format!("El proceso PID {pid} ya no está activo"),
        ProcessError::ProtectedProcess { pid } => {
            format!("Bloqueado por seguridad: el proceso PID {pid} está protegido")
        }
        ProcessError::UnsupportedAction { action } => {
            format!("'{action}' no está soportado en este SO (usa [x] para kill)")
        }
        ProcessError::ActionFailed { pid, action } => {
            format!("No se pudo ejecutar '{action}' en PID {pid} (¿faltan permisos?)")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use krono_core::{CpuMetrics, DiskInfo, MemoryMetrics, ProcessInfo, ProcessStatus};

    use super::*;

    fn snapshot_with(processes: Vec<ProcessInfo>, disks: Vec<DiskInfo>) -> SystemSnapshot {
        SystemSnapshot {
            timestamp: SystemTime::UNIX_EPOCH,
            cpu: CpuMetrics {
                global_usage: 10.0,
                per_core_usage: vec![10.0],
                physical_core_count: Some(1),
            },
            memory: MemoryMetrics {
                total_bytes: 1_000,
                used_bytes: 500,
                available_bytes: 500,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
            },
            disks,
            processes,
        }
    }

    fn proc_item(pid: u32, name: &str, cpu: f32, mem: u64) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid: None,
            name: name.to_string(),
            cpu_usage: cpu,
            memory_bytes: mem,
            status: ProcessStatus::Running,
        }
    }

    fn disk_item(mount: &str) -> DiskInfo {
        DiskInfo {
            name: mount.to_string(),
            mount_point: mount.to_string(),
            file_system: "NTFS".to_string(),
            total_bytes: 1_000,
            available_bytes: 500,
            is_removable: false,
        }
    }

    fn test_app(processes: Vec<ProcessInfo>, disks: Vec<DiskInfo>) -> App {
        let mut app = App {
            collector: SystemCollector::new(),
            history: MetricsHistory::new(10),
            snapshot: snapshot_with(processes, disks),
            query: ProcessQuery::default(),
            focus: FocusPanel::Processes,
            process_selection: KeyedSelection::new(),
            disk_selection: KeyedSelection::new(),
            table_state: TableState::default(),
            input_mode: InputMode::Normal,
            search_input: String::new(),
            search_backup: String::new(),
            pending_action: None,
            status_message: None,
            refresh_interval: Duration::from_millis(500),
            should_quit: false,
        };
        app.sync_selections();
        app
    }

    #[test]
    fn selection_follows_selected_pid_when_processes_reorder() {
        let mut app = test_app(
            vec![
                proc_item(10, "alpha.exe", 50.0, 100),
                proc_item(20, "beta.exe", 10.0, 200),
            ],
            Vec::new(),
        );

        app.handle_action(Action::MoveDown);
        assert_eq!(app.process_selection.selected_key(), Some(&20));
        assert_eq!(app.table_state.selected(), Some(1));

        app.snapshot = snapshot_with(
            vec![
                proc_item(10, "alpha.exe", 5.0, 100),
                proc_item(20, "beta.exe", 90.0, 200),
            ],
            Vec::new(),
        );
        app.sync_selections();

        assert_eq!(app.process_selection.selected_key(), Some(&20));
        assert_eq!(app.table_state.selected(), Some(0));
    }

    #[test]
    fn search_filters_live_and_cancel_restores_previous_filter() {
        let mut app = test_app(
            vec![
                proc_item(10, "Discord.exe", 20.0, 500),
                proc_item(20, "Zed.exe", 30.0, 300),
            ],
            Vec::new(),
        );

        app.handle_action(Action::EnterSearch);
        for ch in "disc".chars() {
            app.handle_action(Action::SearchChar(ch));
        }
        assert_eq!(app.process_selection.selected_key(), Some(&10));
        app.handle_action(Action::ConfirmSearch);
        assert_eq!(app.input_mode, InputMode::Normal);

        app.handle_action(Action::EnterSearch);
        app.handle_action(Action::SearchChar('x'));
        assert_eq!(app.process_selection.selected_key(), None);
        app.handle_action(Action::CancelSearch);

        assert_eq!(app.search_input, "disc");
        assert_eq!(app.process_selection.selected_key(), Some(&10));
    }

    #[test]
    fn sorting_switches_columns_and_toggles_direction() {
        let mut app = test_app(
            vec![
                proc_item(10, "zeta.exe", 5.0, 900),
                proc_item(20, "alpha.exe", 25.0, 100),
            ],
            Vec::new(),
        );

        app.handle_action(Action::SortBy(ProcessSortBy::Cpu));
        assert_eq!(app.query.direction, SortDirection::Ascending);

        app.handle_action(Action::SortBy(ProcessSortBy::Memory));
        assert_eq!(app.query.sort_by, ProcessSortBy::Memory);
        assert_eq!(app.query.direction, SortDirection::Descending);

        app.handle_action(Action::SortBy(ProcessSortBy::Name));
        assert_eq!(app.query.sort_by, ProcessSortBy::Name);
        assert_eq!(app.query.direction, SortDirection::Ascending);
    }

    #[test]
    fn tab_focuses_disks_and_scrolls_without_moving_process_selection() {
        let mut app = test_app(
            vec![
                proc_item(10, "alpha.exe", 50.0, 100),
                proc_item(20, "beta.exe", 10.0, 200),
            ],
            vec![disk_item("C:\\"), disk_item("E:\\"), disk_item("F:\\")],
        );

        app.handle_action(Action::ToggleFocus);
        assert_eq!(app.focus, FocusPanel::Disks);

        app.handle_action(Action::MoveDown);
        app.handle_action(Action::MoveDown);
        assert_eq!(
            app.disk_selection.selected_key().map(String::as_str),
            Some("F:\\")
        );
        // La seleccion de procesos permaneció intacta en el PID 10.
        assert_eq!(app.process_selection.selected_key(), Some(&10));

        // Esc desde Discos vuelve a Procesos sin cerrar la aplicación.
        app.handle_action(Action::Escape);
        assert_eq!(app.focus, FocusPanel::Processes);
        assert!(!app.should_quit);
    }
}
