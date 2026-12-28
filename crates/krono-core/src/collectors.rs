use std::time::{Duration, SystemTime};

use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::control::{self, ProcessAction, ProcessError};
use crate::{CpuMetrics, DiskInfo, MemoryMetrics, ProcessInfo, ProcessStatus, SystemSnapshot};

/// Intervalo minimo recomendado
pub const MIN_CPU_REFRESH_INTERVAL: Duration = sysinfo::MINIMUM_CPU_UPDATE_INTERVAL;

/// Recolector que encapsula sysinfo y produce SystemSanpshots limpios
pub struct SystemCollector {
    system: System,
    disks: Disks,
}

impl SystemCollector {
    /// Inicializar lecturas internas y tomar una primera lactura
    pub fn new() -> Self {
        let mut collector = Self {
            system: System::new(),
            disks: Disks::new_with_refreshed_list(),
        };

        // Primera lectura
        collector.refresh_system_metrics();
        collector
    }

    /// Actualizar las metricas del sistema con una toma inmutable del estado actual
    pub fn collect(&mut self) -> SystemSnapshot {
        self.refresh_system_metrics();
        self.disks.refresh(true);

        let cpu = CpuMetrics {
            global_usage: self.system.global_cpu_usage(),
            per_core_usage: self.system.cpus().iter().map(|c| c.cpu_usage()).collect(),
            physical_core_count: System::physical_core_count(),
        };

        let memory = MemoryMetrics {
            total_bytes: self.system.total_memory(),
            used_bytes: self.system.used_memory(),
            available_bytes: self.system.available_memory(),
            swap_total_bytes: self.system.total_swap(),
            swap_used_bytes: self.system.used_swap(),
        };

        let disks = self
            .disks
            .iter()
            .map(|disk| DiskInfo {
                name: disk.name().to_string_lossy().into_owned(),
                mount_point: disk.mount_point().to_string_lossy().into_owned(),
                file_system: disk.file_system().to_string_lossy().into_owned(),
                total_bytes: disk.total_space(),
                available_bytes: disk.available_space(),
                is_removable: disk.is_removable(),
            })
            .collect();

        let processes = self
            .system
            .processes()
            .iter()
            .map(|(pid, proc_)| ProcessInfo {
                pid: pid.as_u32(),
                parent_pid: proc_.parent().map(|p| p.as_u32()),
                name: proc_.name().to_string_lossy().into_owned(),
                cpu_usage: proc_.cpu_usage(),
                memory_bytes: proc_.memory(),
                status: proc_.status().into(),
            })
            .collect();

        SystemSnapshot {
            timestamp: SystemTime::now(),
            cpu,
            memory,
            disks,
            processes,
        }
    }

    /// Ejecutar accion de control
    pub fn control_process(&mut self, pid: u32, action: ProcessAction) -> Result<(), ProcessError> {
        control::apply_process_action(&mut self.system, pid, action)
    }

    /// Solicitar el cierre ordenado de un proceso
    pub fn terminate_process(&mut self, pid: u32) -> Result<(), ProcessError> {
        self.control_process(pid, ProcessAction::Terminate)
    }

    /// Termina forzosamente un  proceso de inmediato
    pub fn kill_process(&mut self, pid: u32) -> Result<(), ProcessError> {
        self.control_process(pid, ProcessAction::Kill)
    }

    /// Definir que campos de cada proces refrescar
    fn process_refresh_kind() -> ProcessRefreshKind {
        ProcessRefreshKind::nothing().with_cpu().with_memory()
    }

    /// Refrescar CPU, memoria y los campos de procesos
    fn refresh_system_metrics(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            Self::process_refresh_kind(),
        );
    }
}

impl Default for SystemCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl From<sysinfo::ProcessStatus> for ProcessStatus {
    fn from(status: sysinfo::ProcessStatus) -> Self {
        match status {
            sysinfo::ProcessStatus::Run => Self::Running,
            sysinfo::ProcessStatus::Sleep
            | sysinfo::ProcessStatus::UninterruptibleDiskSleep
            | sysinfo::ProcessStatus::LockBlocked => Self::Idle,
            sysinfo::ProcessStatus::Stop
            | sysinfo::ProcessStatus::Tracing
            | sysinfo::ProcessStatus::Parked
            | sysinfo::ProcessStatus::Suspended => Self::Stopped,
            sysinfo::ProcessStatus::Zombie | sysinfo::ProcessStatus::Dead => Self::Zombie,
            _ => Self::Unknown,
        }
    }
}

#[cfg(test)]
mod test {
    use crate::collectors::{MIN_CPU_REFRESH_INTERVAL, SystemCollector};
    use std::thread;

    #[test]
    fn collect_returns_populated_snapshot() {
        let mut collector = SystemCollector::new();
        thread::sleep(MIN_CPU_REFRESH_INTERVAL);

        let snapshot = collector.collect();

        assert!(!snapshot.cpu.per_core_usage.is_empty());
        assert!(snapshot.memory.total_bytes > 0);
        assert!(!snapshot.processes.is_empty());
    }
}
