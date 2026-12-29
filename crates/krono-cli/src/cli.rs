use std::time::Duration;

use clap::Parser;
use krono_core::MIN_CPU_REFRESH_INTERVAL;

/// Monitor de sistema y procesos en el tiempo real en terminal
#[derive(Debug, Parser)]
#[command(name = "krono", version, about)]
pub struct CliArgs {
    /// Intervalo de actualizacion en milisegundos (minimo recomendado: 200 ms)
    #[arg(short, long, default_value_t = 1000, value_parser = parse_interval_ms)]
    pub interval: u64,
}
impl CliArgs {
    pub fn refresh_interval(&self) -> Duration {
        Duration::from_millis(self.interval)
    }
}

fn parse_interval_ms(raw: &str) -> Result<u64, String> {
    let ms: u64 = raw
        .parse()
        .map_err(|_| format!("'{raw}' no es un numero entero valido en milisegundos"))?;
    let min_ms = MIN_CPU_REFRESH_INTERVAL.as_millis() as u64;

    if ms < min_ms {
        return Err(format!(
            "El intervalo minimo es {min_ms} ms para obtener lectura reales de CPU"
        ));
    }

    Ok(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_interval_ms() {
        assert_eq!(parse_interval_ms("1000"), Ok(1000));
        assert_eq!(parse_interval_ms("200"), Ok(200));
    }

    #[test]
    fn rejects_too_small_or_invalid_interval() {
        assert!(parse_interval_ms("50").is_err());
        assert!(parse_interval_ms("abc").is_err());
    }
}
