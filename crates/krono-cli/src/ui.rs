use krono_core::{ProcessSortBy, ProcessStatus, SortDirection, format_bytes};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Gauge, Paragraph, Row, Sparkline, Table, Wrap},
};

use crate::app::App;

pub fn render(frame: &mut Frame, app: &mut App) {
    let [header_area, hardware_area, table_area, footer_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(11),
        Constraint::Min(8),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let [cpu_area, right_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .areas(hardware_area);

    let [memory_area, disk_area] =
        Layout::vertical([Constraint::Length(7), Constraint::Min(4)]).areas(right_area);

    render_header(frame, header_area, app);
    render_cpu_panel(frame, cpu_area, app);
    render_memory_panel(frame, memory_area, app);
    render_disks_panel(frame, disk_area, app);
    render_processes_table(frame, table_area, app);
    render_footer(frame, footer_area);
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
            "Intervalo: {} ms",
            app.refresh_interval.as_millis()
        )),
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

fn render_disks_panel(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .title(format!(" Discos ({}) ", app.snapshot.disks.len()))
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    if app.snapshot.disks.is_empty() {
        frame.render_widget(
            Paragraph::new("Sin discos detectados").style(Style::default().fg(Color::DarkGray)),
            inner,
        );
        return;
    }

    let visible_disks = app.snapshot.disks.len().min(inner.height as usize);
    let constraints = vec![Constraint::Length(1); visible_disks];
    let rows = Layout::vertical(constraints).split(inner);

    for (disk, row_area) in app.snapshot.disks.iter().zip(rows.iter()) {
        let used = disk.total_bytes.saturating_sub(disk.available_bytes);
        let pct = if disk.total_bytes == 0 {
            0.0
        } else {
            (used as f64 / disk.total_bytes as f64 * 100.0) as f32
        };

        let gauge = Gauge::default()
            .gauge_style(Style::default().fg(usage_color(pct)).bg(Color::DarkGray))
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
        frame.render_widget(gauge, *row_area);
    }
}

fn render_processes_table(frame: &mut Frame, area: Rect, app: &mut App) {
    let processes = app.query.apply(&app.snapshot.processes);
    let shown = processes.len();
    let total = app.snapshot.processes.len();

    // Mantiene la fila seleccionada dentro de los límites
    if shown == 0 {
        app.table_state.select(None);
    } else {
        let clamped = app
            .table_state
            .selected()
            .map_or(0, |idx| idx.min(shown - 1));
        app.table_state.select(Some(clamped));
    }

    let header = Row::new(["PID", "Nombre", "Estado", "CPU %", "Memoria"]).style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );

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
        Constraint::Length(8),
        Constraint::Min(24),
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Length(12),
    ];

    let title = format!(
        " Procesos ({shown}/{total}) — Orden: {} ",
        format_sort_label(app.query.sort_by, app.query.direction)
    );

    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::default().title(title).borders(Borders::ALL))
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn render_footer(frame: &mut Frame, area: Rect) {
    let line = Line::from(Span::styled(
        " [r] refrescar ahora   [q / Esc / Ctrl+C] salir",
        Style::default().fg(Color::DarkGray),
    ));
    frame.render_widget(Paragraph::new(line), area);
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

fn recent_sparkline_data(series: Vec<f32>, max_points: usize) -> Vec<u64> {
    let start = series.len().saturating_sub(max_points);
    series[start..]
        .iter()
        .map(|v| v.clamp(0.0, 100.0).round() as u64)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    #[test]
    fn renders_layout_at_normal_and_compact_sizes_without_panicking() {
        let mut app = App::new(Duration::from_millis(500));

        for (width, height) in [(120, 35), (40, 14)] {
            let backend = TestBackend::new(width, height);
            let mut terminal = Terminal::new(backend).expect("se creó TestBackend");
            terminal
                .draw(|frame| app.render(frame))
                .expect("el renderizado completó sin error");
        }
    }
}
