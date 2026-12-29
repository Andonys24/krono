use krono_core::{ProcessSortBy, ProcessStatus, SortDirection, format_bytes};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Gauge, Paragraph, Row, Sparkline, Table, Wrap};

use crate::app::{App, FocusPanel, StatusKind};
use crate::input::InputMode;

/// Dibuja la interfaz completa en el frame actual.
pub fn render(frame: &mut Frame, app: &mut App) {
    let show_context_bar = app.input_mode != InputMode::Normal
        || !app.search_input.is_empty()
        || app.status_message.is_some();

    let [
        header_area,
        hardware_area,
        table_area,
        context_area,
        footer_area,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(11),
        Constraint::Min(8),
        Constraint::Length(if show_context_bar { 1 } else { 0 }),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let [cpu_area, right_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .areas(hardware_area);

    let [memory_area, disks_area] =
        Layout::vertical([Constraint::Length(7), Constraint::Min(4)]).areas(right_area);

    render_header(frame, header_area, app);
    render_cpu_panel(frame, cpu_area, app);
    render_memory_panel(frame, memory_area, app);
    render_disks_panel(frame, disks_area, app);
    render_processes_table(frame, table_area, app);
    if show_context_bar {
        render_context_bar(frame, context_area, app);
    }
    render_footer(frame, footer_area, app);
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let title = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let muted = Style::default().fg(Color::DarkGray);

    let line = Line::from(vec![
        Span::styled(" krono ", title),
        Span::styled("| ", muted),
        Span::raw(format!(
            "Intervalo: {} ms ",
            app.refresh_interval.as_millis()
        )),
        Span::styled("| ", muted),
        Span::raw(format!("Procesos: {} ", app.snapshot.processes.len())),
        Span::styled("| ", muted),
        Span::raw(format!(
            "Historial: {}/{}",
            app.history.len(),
            app.history.capacity()
        )),
    ]);

    frame.render_widget(Paragraph::new(line), area);
}

fn render_cpu_panel(frame: &mut Frame, area: Rect, app: &App) {
    let cpu = &app.snapshot.cpu;
    let physical = cpu
        .physical_core_count
        .map_or_else(|| "N/D".to_string(), |n| n.to_string());

    let block = Block::default()
        .title(format!(
            " CPU ({} logicos / {} fisicos) ",
            cpu.per_core_usage.len(),
            physical
        ))
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    let [gauge_area, spark_area, cores_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(4),
        Constraint::Min(2),
    ])
    .areas(inner);

    let global_ratio = (cpu.global_usage as f64 / 100.0).clamp(0.0, 1.0);
    let gauge = Gauge::default()
        .gauge_style(
            Style::default()
                .fg(usage_color(cpu.global_usage))
                .bg(Color::DarkGray),
        )
        .ratio(global_ratio)
        .label(format!("Global: {:5.1}%", cpu.global_usage))
        .use_unicode(true);
    frame.render_widget(gauge, gauge_area);

    let cpu_series = recent_sparkline_data(app.history.cpu_series(), spark_area.width as usize);
    let sparkline = Sparkline::default()
        .data(&cpu_series)
        .max(100)
        .style(Style::default().fg(Color::Cyan));
    frame.render_widget(sparkline, spark_area);

    let core_lines: Vec<Line> = cpu
        .per_core_usage
        .chunks(4)
        .enumerate()
        .map(|(row_idx, chunk)| {
            let mut spans = Vec::with_capacity(chunk.len() * 2);
            for (offset, &usage) in chunk.iter().enumerate() {
                let core_id = row_idx * 4 + offset;
                spans.push(Span::styled(
                    format!("C{core_id}: "),
                    Style::default().fg(Color::DarkGray),
                ));
                spans.push(Span::styled(
                    format!("{usage:4.1}%  "),
                    Style::default().fg(usage_color(usage)),
                ));
            }
            Line::from(spans)
        })
        .collect();

    let cores = Paragraph::new(core_lines).wrap(Wrap { trim: false });
    frame.render_widget(cores, cores_area);
}

fn render_memory_panel(frame: &mut Frame, area: Rect, app: &App) {
    let mem = &app.snapshot.memory;
    let block = Block::default()
        .title(" Memoria y Swap ")
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    let [ram_area, swap_area, spark_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .areas(inner);

    let ram_pct = mem.usage_percent();
    let ram_gauge = Gauge::default()
        .gauge_style(
            Style::default()
                .fg(usage_color(ram_pct))
                .bg(Color::DarkGray),
        )
        .ratio((ram_pct as f64 / 100.0).clamp(0.0, 1.0))
        .label(format!(
            "RAM: {} / {} ({:.1}%)",
            format_bytes(mem.used_bytes),
            format_bytes(mem.total_bytes),
            ram_pct
        ))
        .use_unicode(true);
    frame.render_widget(ram_gauge, ram_area);

    let swap_pct = if mem.swap_total_bytes == 0 {
        0.0
    } else {
        (mem.swap_used_bytes as f64 / mem.swap_total_bytes as f64 * 100.0) as f32
    };
    let swap_gauge = Gauge::default()
        .gauge_style(
            Style::default()
                .fg(usage_color(swap_pct))
                .bg(Color::DarkGray),
        )
        .ratio((swap_pct as f64 / 100.0).clamp(0.0, 1.0))
        .label(format!(
            "Swap: {} / {} ({:.1}%)",
            format_bytes(mem.swap_used_bytes),
            format_bytes(mem.swap_total_bytes),
            swap_pct
        ))
        .use_unicode(true);
    frame.render_widget(swap_gauge, swap_area);

    let mem_series = recent_sparkline_data(app.history.memory_series(), spark_area.width as usize);
    let sparkline = Sparkline::default()
        .data(&mem_series)
        .max(100)
        .style(Style::default().fg(Color::Magenta));
    frame.render_widget(sparkline, spark_area);
}

fn render_disks_panel(frame: &mut Frame, area: Rect, app: &mut App) {
    let total_disks = app.snapshot.disks.len();
    let is_focused = app.focus == FocusPanel::Disks;

    app.disk_selection
        .sync(&app.snapshot.disks, |d| &d.mount_point);

    let inner_height = area.height.saturating_sub(2) as usize;
    let visible_range = app.disk_selection.visible_range(total_disks, inner_height);

    let scroll_hint = if total_disks > visible_range.len() && !visible_range.is_empty() {
        let up = if visible_range.start > 0 { "▲" } else { "" };
        let down = if visible_range.end < total_disks {
            "▼"
        } else {
            ""
        };
        let pos = app.disk_selection.selected_index().map_or(1, |i| i + 1);
        format!(" [{pos}/{total_disks}] {up}{down}")
    } else {
        String::new()
    };

    let block = Block::default()
        .title(format!(" Discos ({total_disks}){scroll_hint} "))
        .borders(Borders::ALL)
        .border_style(panel_border_style(is_focused));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    if total_disks == 0 {
        frame.render_widget(
            Paragraph::new("Sin discos detectados").style(Style::default().fg(Color::DarkGray)),
            inner,
        );
        return;
    }

    let visible_slice = &app.snapshot.disks[visible_range.clone()];
    let constraints = vec![Constraint::Length(1); visible_slice.len()];
    let rows = Layout::vertical(constraints).split(inner);
    let selected_idx = app.disk_selection.selected_index();

    for ((disk_idx, disk), row_area) in (visible_range.start..)
        .zip(visible_slice.iter())
        .zip(rows.iter())
    {
        let used = disk.total_bytes.saturating_sub(disk.available_bytes);
        let pct = if disk.total_bytes == 0 {
            0.0
        } else {
            (used as f64 / disk.total_bytes as f64 * 100.0) as f32
        };

        let is_selected = is_focused && selected_idx == Some(disk_idx);
        let gauge_area = if is_focused {
            let [cursor_area, bar_area] =
                Layout::horizontal([Constraint::Length(2), Constraint::Min(1)]).areas(*row_area);
            let marker = if is_selected { "> " } else { "  " };
            frame.render_widget(
                Paragraph::new(marker).style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                cursor_area,
            );
            bar_area
        } else {
            *row_area
        };

        let mut gauge_style = Style::default().fg(usage_color(pct)).bg(Color::DarkGray);
        if is_selected {
            gauge_style = gauge_style.add_modifier(Modifier::BOLD);
        }

        let gauge = Gauge::default()
            .gauge_style(gauge_style)
            .ratio((pct as f64 / 100.0).clamp(0.0, 1.0))
            .label(format!(
                "{} ({}) {} / {} ({:.1}%)",
                disk.mount_point,
                disk.file_system,
                format_bytes(used),
                format_bytes(disk.total_bytes),
                pct
            ))
            .use_unicode(true);
        frame.render_widget(gauge, gauge_area);
    }
}

fn render_processes_table(frame: &mut Frame, area: Rect, app: &mut App) {
    let processes = app.query.apply(&app.snapshot.processes);
    let shown = processes.len();
    let total = app.snapshot.processes.len();
    let is_focused = app.focus == FocusPanel::Processes;

    app.process_selection.sync(&processes, |p| &p.pid);
    app.table_state
        .select(app.process_selection.selected_index());

    if shown == 0 {
        app.table_state.select(None);
    } else {
        let clamped = app
            .table_state
            .selected()
            .map_or(0, |idx| idx.min(shown - 1));
        app.table_state.select(Some(clamped));
    }

    let header = Row::new([
        sort_header_cell("PID", Some(ProcessSortBy::Pid), &app.query),
        sort_header_cell("Nombre", Some(ProcessSortBy::Name), &app.query),
        sort_header_cell("Estado", None, &app.query),
        sort_header_cell("CPU %", Some(ProcessSortBy::Cpu), &app.query),
        sort_header_cell("Memoria", Some(ProcessSortBy::Memory), &app.query),
    ]);

    let rows: Vec<Row> = processes
        .iter()
        .map(|proc_| {
            Row::new([
                Cell::from(proc_.pid.to_string()),
                Cell::from(proc_.name.as_str()),
                Cell::from(format_status(proc_.status)),
                Cell::from(format!("{:5.1}%", proc_.cpu_usage)),
                Cell::from(format_bytes(proc_.memory_bytes)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(9),
        Constraint::Min(24),
        Constraint::Length(8),
        Constraint::Length(9),
        Constraint::Length(12),
    ];

    let filter_tag = app
        .query
        .filter
        .as_deref()
        .map(|f| format!(" — Filtro: \"{f}\""))
        .unwrap_or_default();

    let title = format!(
        " Procesos ({shown}/{total}) — Orden: {}{filter_tag} ",
        format_sort_label(app.query.sort_by, app.query.direction)
    );

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(panel_border_style(is_focused)),
        )
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol(if is_focused { "> " } else { "  " });

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn render_context_bar(frame: &mut Frame, area: Rect, app: &App) {
    let line = match app.input_mode {
        InputMode::Search => Line::from(vec![
            Span::styled(
                " Buscar (nombre o PID): ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(app.search_input.as_str()),
            Span::styled("▌", Style::default().fg(Color::Yellow)),
        ]),
        InputMode::ConfirmAction => {
            if let Some(pending) = &app.pending_action {
                Line::from(vec![
                    Span::styled(
                        format!(
                            " ¿Confirmar {} sobre {} (PID {})? ",
                            pending.action, pending.name, pending.pid
                        ),
                        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        "[s/Enter] confirmar   [n/Esc] cancelar",
                        Style::default().fg(Color::Yellow),
                    ),
                ])
            } else {
                Line::default()
            }
        }
        InputMode::Normal => {
            if let Some(status) = &app.status_message {
                let color = match status.kind {
                    StatusKind::Info => Color::Green,
                    StatusKind::Error => Color::Red,
                };
                Line::from(Span::styled(
                    format!(" {} ", status.text),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ))
            } else {
                Line::from(vec![
                    Span::styled(" Filtro activo: ", Style::default().fg(Color::Cyan)),
                    Span::raw(format!("\"{}\" ", app.search_input)),
                    Span::styled(
                        "([/] editar   [Esc] limpiar)",
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            }
        }
    };

    frame.render_widget(Paragraph::new(line), area);
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let text = match (app.input_mode, app.focus) {
        (InputMode::Normal, FocusPanel::Processes) => {
            " [Tab] discos  [↑/↓ j/k] navegar  [c/m/p/n] ordenar  [s] invertir  [/] buscar  [t] term  [x] kill  [r] refrescar  [q] salir"
        }
        (InputMode::Normal, FocusPanel::Disks) => {
            " [Tab / Esc] volver a procesos  [↑/↓ j/k] desplazar discos  [Home/End] inicio/fin  [r] refrescar  [q] salir"
        }
        (InputMode::Search, _) => {
            " [Texto] filtrar en vivo  [Backspace] borrar  [Enter] aplicar filtro  [Esc] cancelar"
        }
        (InputMode::ConfirmAction, _) => {
            " [s / y / Enter] ejecutar accion sobre el proceso  [n / Esc] cancelar"
        }
    };

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            text,
            Style::default().fg(Color::DarkGray),
        ))),
        area,
    );
}

fn panel_border_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    }
}

fn sort_header_cell(
    label: &str,
    col: Option<ProcessSortBy>,
    query: &krono_core::ProcessQuery,
) -> Cell<'static> {
    if col == Some(query.sort_by) {
        let arrow = match query.direction {
            SortDirection::Ascending => "▲",
            SortDirection::Descending => "▼",
        };
        Cell::from(format!("{label} {arrow}")).style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Cell::from(label.to_string()).style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
    }
}

fn recent_sparkline_data(series: Vec<f32>, max_points: usize) -> Vec<u64> {
    let start = series.len().saturating_sub(max_points);
    series[start..]
        .iter()
        .map(|v| v.clamp(0.0, 100.0).round() as u64)
        .collect()
}

fn usage_color(percent: f32) -> Color {
    if percent >= 80.0 {
        Color::Red
    } else if percent >= 50.0 {
        Color::Yellow
    } else {
        Color::Green
    }
}

fn format_status(status: ProcessStatus) -> &'static str {
    match status {
        ProcessStatus::Running => "Run",
        ProcessStatus::Sleeping => "Sleep",
        ProcessStatus::Idle => "Idle",
        ProcessStatus::Stopped => "Stop",
        ProcessStatus::Zombie => "Zombie",
        ProcessStatus::Unknown => "?",
    }
}

fn format_sort_label(sort_by: ProcessSortBy, direction: SortDirection) -> String {
    let col = match sort_by {
        ProcessSortBy::Cpu => "CPU",
        ProcessSortBy::Memory => "Memoria",
        ProcessSortBy::Pid => "PID",
        ProcessSortBy::Name => "Nombre",
    };
    let dir = match direction {
        SortDirection::Ascending => "asc",
        SortDirection::Descending => "desc",
    };
    format!("{col} ({dir})")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use crate::app::App;
    use crate::input::Action;

    #[test]
    fn renders_all_modes_at_normal_and_compact_sizes_without_panicking() {
        let mut app = App::new(Duration::from_millis(500));

        for (width, height) in [(120, 35), (40, 14)] {
            let backend = TestBackend::new(width, height);
            let mut terminal = Terminal::new(backend).expect("se creó TestBackend");

            terminal
                .draw(|frame| app.render(frame))
                .expect("render en modo Normal");

            app.handle_action(Action::EnterSearch);
            app.handle_action(Action::SearchChar('s'));
            terminal
                .draw(|frame| app.render(frame))
                .expect("render en modo Search");
            app.handle_action(Action::CancelSearch);
        }
    }
}
