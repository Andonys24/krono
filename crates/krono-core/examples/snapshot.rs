use std::thread;

use krono_core::{MIN_CPU_REFRESH_INTERVAL, SystemCollector};

fn bytes_to_gib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

fn bytes_to_mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn main() {
    let mut collector = SystemCollector::new();

    thread::sleep(MIN_CPU_REFRESH_INTERVAL);

    let snapshot = collector.collect();

    println!("=== KRONO SNAPSHOT ===");
    println!(
        "CPU Global: {:5.1}% | Nucleos lógicos: {} | Fisicos: {:?}",
        snapshot.cpu.global_usage,
        snapshot.cpu.per_core_usage.len(),
        snapshot.cpu.physical_core_count,
    );

    print!("Por nucleo:");
    for (idx, usage) in snapshot.cpu.per_core_usage.iter().enumerate() {
        print!(" [C{idx}: {usage:4.1}%]");
    }
    println!("\n");

    println!(
        "RAM:  {:.2} / {:.2} GiB ({:.1}%)",
        bytes_to_gib(snapshot.memory.used_bytes),
        bytes_to_gib(snapshot.memory.total_bytes),
        snapshot.memory.usage_percent(),
    );
    println!(
        "Swap: {:.2} / {:.2} GiB\n",
        bytes_to_gib(snapshot.memory.swap_used_bytes),
        bytes_to_gib(snapshot.memory.swap_total_bytes),
    );

    println!("Discos ({}):", snapshot.disks.len());
    for disk in &snapshot.disks {
        println!(
            "  {:<12} ({:<6}) -> {:.1} GiB libres / {:.1} GiB totales",
            disk.mount_point,
            disk.file_system,
            bytes_to_gib(disk.available_bytes),
            bytes_to_gib(disk.total_bytes),
        );
    }

    println!("\nProcesos detectados: {}", snapshot.processes.len());
    println!("Primeros 5:");
    for proc_ in snapshot.processes.iter().take(5) {
        println!(
            "  PID {:<7} | CPU {:5.1}% | RAM {:7.1} MiB | {:?} | {}",
            proc_.pid,
            proc_.cpu_usage,
            bytes_to_mib(proc_.memory_bytes),
            proc_.status,
            proc_.name,
        );
    }
}
