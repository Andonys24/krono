pub mod collectors;
pub mod model;

pub use collectors::{MIN_CPU_REFRESH_INTERVAL, SystemCollector};
pub use model::{CpuMetrics, DiskInfo, MemoryMetrics, ProcessInfo, ProcessStatus, SystemSnapshot};
