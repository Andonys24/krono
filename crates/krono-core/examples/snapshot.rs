use std::thread;

use krono_core::{
    MIN_CPU_REFRESH_INTERVAL, MetricsHistory, ProcessQuery, ProcessSortBy, SortDirection,
    SystemCollector,
};

fn bytes_to_gib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

fn bytes_to_mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn main() {
    let mut collector = SystemCollector::new();
    let mut history = MetricsHistory::new(3);

    let mut latest = None;
    for _ in 0..3 {
        thread::sleep(MIN_CPU_REFRESH_INTERVAL);
        let snap = collector.collect();
        history.record(&snap);
        latest = Some(snap);
    }

    let snapshot = latest.expect("se recolecto al menos un snapshot");

    println!("=== KRONO SNAPSHOT ===");
    println!(
        "CPU Global: {:5.1}% | RAM: {:.2} / {:.2} GiB ({:.1}%)",
        snapshot.cpu.global_usage,
        bytes_to_gib(snapshot.memory.used_bytes),
        bytes_to_gib(snapshot.memory.total_bytes),
        snapshot.memory.usage_percent(),
    );
    println!(
        "Historial CPU (ultimos 3 ticks): {:?}",
        history.cpu_series()
    );
    println!(
        "Historial RAM (ultimos 3 ticks): {:?}\n",
        history.memory_series()
    );

    let top_cpu =
        ProcessQuery::new(ProcessSortBy::Cpu, SortDirection::Descending).apply(&snapshot.processes);

    println!("Top 5 por CPU:");
    for proc_ in top_cpu.iter().take(5) {
        println!(
            "  PID {:<7} | CPU {:5.1}% | RAM {:7.1} MiB | {}",
            proc_.pid,
            proc_.cpu_usage,
            bytes_to_mib(proc_.memory_bytes),
            proc_.name,
        );
    }

    let top_ram = ProcessQuery::new(ProcessSortBy::Memory, SortDirection::Descending)
        .apply(&snapshot.processes);

    println!("\nTop 5 por RAM:");
    for proc_ in top_ram.iter().take(5) {
        println!(
            "  PID {:<7} | RAM {:7.1} MiB | CPU {:5.1}% | {}",
            proc_.pid,
            bytes_to_mib(proc_.memory_bytes),
            proc_.cpu_usage,
            proc_.name,
        );
    }

    if let Some(heaviest) = top_ram.first() {
        let prefix: String = heaviest.name.chars().take(4).collect();
        let filtered = ProcessQuery::default()
            .with_filter(&prefix)
            .apply(&snapshot.processes);
        println!(
            "\nFiltro \"{}\" -> {} coincidencias (primera: {} / PID {})",
            prefix,
            filtered.len(),
            filtered[0].name,
            filtered[0].pid,
        );
    }
}
