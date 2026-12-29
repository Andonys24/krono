use std::{thread, time::Duration};

use krono_core::{
    MIN_CPU_REFRESH_INTERVAL, MetricsHistory, SystemCollector, SystemSnapshot, format_bytes,
};
use ratatui::{
    Frame,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

/// Estado princial de la aplicacion
pub struct App {
    collector: SystemCollector,
    history: MetricsHistory,
    snapshot: SystemSnapshot,
    pub refresh_interval: Duration,
    pub should_quit: bool,
}

impl App {
    /// Inicializar el recolector y tomar primera snapshot
    pub fn new(refresh_interval: Duration) -> Self {
        let mut collector = SystemCollector::new();
        thread::sleep(MIN_CPU_REFRESH_INTERVAL);

        let snapshot = collector.collect();
        let mut history = MetricsHistory::new(60);
        history.record(&snapshot);

        Self {
            collector,
            history,
            snapshot,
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

    /// Dibujar la pantalla minima del resumen en vivo
    pub fn render(&self, frame: &mut Frame) {
        let cpu = &self.snapshot.cpu;
        let mem = &self.snapshot.memory;
        let physical_cores = match cpu.physical_core_count {
            Some(count) => count.to_string(),
            None => "N/D".to_string(),
        };

        let label = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD);
        let hint = Style::default().fg(Color::DarkGray);
        let lines = vec![
            Line::from(vec![
                Span::styled("CPU Global: ", label),
                Span::raw(format!(
                    "{:5.1}% ({} nucleos logicos / {} fisicos)",
                    cpu.global_usage,
                    cpu.per_core_usage.len(),
                    physical_cores,
                )),
            ]),
            Line::from(vec![
                Span::styled("RAM:    ", label),
                Span::raw(format!(
                    "{} / {} ({:.1}%)",
                    format_bytes(mem.used_bytes),
                    format_bytes(mem.total_bytes),
                    mem.usage_percent()
                )),
            ]),
            Line::from(vec![
                Span::styled("Swap:    ", label),
                Span::raw(format!(
                    "{} / {}",
                    format_bytes(mem.swap_used_bytes),
                    format_bytes(mem.swap_total_bytes)
                )),
            ]),
            Line::from(vec![
                Span::styled("Sistema:    ", label),
                Span::raw(format!(
                    "{} procesos activos | {} discos",
                    self.snapshot.processes.len(),
                    self.snapshot.disks.len()
                )),
            ]),
            Line::from(vec![
                Span::styled("Muestreo:    ", label),
                Span::raw(format!(
                    "cada {} ms | historial {}/{} ticks",
                    self.refresh_interval.as_millis(),
                    self.history.len(),
                    self.history.capacity()
                )),
            ]),
            Line::default(),
            Line::from(Span::styled(
                "[r] refrescar ahora [q / Esc / Ctrl+C] salir",
                hint,
            )),
        ];

        let block = Block::default()
            .title(" Krono - Monitor de Sistema ")
            .borders(Borders::ALL);
        let paragraph = Paragraph::new(lines).block(block);

        frame.render_widget(paragraph, frame.area());
    }
}
