use std::time::SystemTime;

/// Toma completa del estado de sistema en un instante
#[derive(Debug, Clone, PartialEq)]
pub struct SystemSnapshot {
    pub timestamp: SystemTime,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub disks: Vec<DiskInfo>,
    pub processes: Vec<ProcessInfo>,
}

/// Metricas de uso de procesador global y por nucleo logico
#[derive(Debug, Clone, PartialEq)]
pub struct CpuMetrics {
    /// Porcentaje de uso global
    pub global_usage: f32,
    /// Porcentaje de uso por cada nucleo logico
    pub per_core_usage: Vec<f32>,
    /// Cantidad de nucleos fisicos
    pub physical_core_count: Option<usize>,
}

/// Metricas de memoria RAM y Swap expresadas en bytes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryMetrics {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

impl MemoryMetrics {
    pub fn usage_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }

        (self.used_bytes as f64 / self.total_bytes as f64 * 100.0) as f32
    }
}

/// Informacion de una unidad o punto de montaje
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub is_removable: bool,
}

/// Estado normalizado de un proceso, independiente de la libreria de recoleccion
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStatus {
    Running,
    Sleeping,
    Idle,
    Stopped,
    Zombie,
    Unknown,
}

/// Informacion basica de un proceso activo en el sistema
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub name: String,
    pub cpu_usage: f32,
    pub memory_bytes: u64,
    pub status: ProcessStatus,
}
