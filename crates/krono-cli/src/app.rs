use std::{thread, time::Duration};

use krono_core::{
    MIN_CPU_REFRESH_INTERVAL, MetricsHistory, ProcessQuery, SystemCollector, SystemSnapshot,
};
use ratatui::{Frame, widgets::TableState};

use crate::ui;

/// Estado princial de la aplicacion
pub struct App {
    collector: SystemCollector,
    pub(crate) history: MetricsHistory,
    pub(crate) snapshot: SystemSnapshot,
    pub(crate) query: ProcessQuery,
    pub(crate) table_state: TableState,
    pub refresh_interval: Duration,
    pub should_quit: bool,
}

impl App {
    /// Inicializar el recolector y tomar primera snapshot
    pub fn new(refresh_interval: Duration) -> Self {
        let mut collector = SystemCollector::new();
        thread::sleep(MIN_CPU_REFRESH_INTERVAL);

        let snapshot = collector.collect();
        let mut history = MetricsHistory::new(240);
        history.record(&snapshot);

        let mut table_state = TableState::default();
        if !snapshot.processes.is_empty() {
            table_state.select(Some(0));
        }

        Self {
            collector,
            history,
            snapshot,
            query: ProcessQuery::default(),
            table_state,
            refresh_interval,
            should_quit: false,
        }
    }

    /// Recolectar una nueva snapshot del sistema y guardarla en el historial
    pub fn tick(&mut self) {
        let snapshot = self.collector.collect();
        self.history.record(&snapshot);
        self.snapshot = snapshot;
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    /// Delegar renderizado al modulo ui
    pub fn render(&mut self, frame: &mut Frame) {
        ui::render(frame, self);
    }
}
