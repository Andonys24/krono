use krono_core::MemoryMetrics;

fn main() {
    let sample = MemoryMetrics {
        total_bytes: 16 * 1024 * 1024 * 1024,
        used_bytes: 4 * 1024 * 1024 * 1024,
        available_bytes: 12 * 1024 * 1024 * 1024,
        swap_total_bytes: 0,
        swap_used_bytes: 0,
    };

    println!(
        "krono-cli listo | RAM usada = {:.1}%",
        sample.usage_percent()
    );
}
