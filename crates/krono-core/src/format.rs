const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
const BINARY_BASE: f64 = 1024.0;

/// Formatear una cantidad de bytes a su unidad binatio legible
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit_idx = 0;

    while value >= BINARY_BASE && unit_idx < UNITS.len() - 1 {
        value /= BINARY_BASE;
        unit_idx += 1;
    }

    format!("{value:.2} {}", UNITS[unit_idx])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_across_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1_u64 << 10), "1.00 KiB");
        assert_eq!(format_bytes(1_u64 << 20), "1.00 MiB");
        assert_eq!(format_bytes(16_u64 << 30), "16.00 GiB");
        assert_eq!(format_bytes(2_u64 << 40), "2.00 TiB");
    }
}
