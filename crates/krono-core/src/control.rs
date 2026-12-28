use std::error::Error;
use std::fmt;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};

/// Acciones soportadas sobre un proceso activo
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessAction {
    /// Solicitar cierre ordenado
    Terminate,
    /// Terminacion Forzada
    Kill,
}

impl fmt::Display for ProcessAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Terminate => write!(f, "terminate"),
            Self::Kill => write!(f, "kill"),
        }
    }
}

/// Errores posibles al intentar controlar un proceso del sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessError {
    /// No existe un proceso activo con el PID indicado
    NotFound { pid: u32 },
    /// Se bloqueo la accion por seguridad (PID 0 o el mismo proceso)
    ProtectedProcess { pid: u32 },
    /// El sistema operativo no soporta esta accion
    UnsupportedAction { action: ProcessAction },
    /// El sistema operativo rechazo la senal
    ActionFailed { pid: u32, action: ProcessAction },
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { pid } => write!(f, "process with PID {pid} was not found"),
            Self::ProtectedProcess { pid } => {
                write!(f, "refusing to signal protected process (PID {pid})")
            }
            Self::UnsupportedAction { action } => {
                write!(f, "action '{action}' is not supported on this platform")
            }
            Self::ActionFailed { pid, action } => {
                write!(
                    f,
                    "failed to {action} process with PID {pid} (insufficient permissions or already exited)"
                )
            }
        }
    }
}

impl Error for ProcessError {}

pub(crate) fn apply_process_action(
    system: &mut System,
    pid: u32,
    action: ProcessAction,
) -> Result<(), ProcessError> {
    if pid == 0 || pid == std::process::id() {
        return Err(ProcessError::ProtectedProcess { pid });
    }

    let sys_pid = Pid::from_u32(pid);

    // Refrescar solo el PID objetivo
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[sys_pid]),
        true,
        ProcessRefreshKind::nothing(),
    );

    let Some(process) = system.process(sys_pid) else {
        return Err(ProcessError::NotFound { pid });
    };

    match action {
        ProcessAction::Terminate => match process.kill_with(Signal::Term) {
            Some(true) => Ok(()),
            Some(false) => Err(ProcessError::ActionFailed { pid, action }),
            None => Err(ProcessError::UnsupportedAction { action }),
        },
        ProcessAction::Kill => {
            if process.kill() {
                Ok(())
            } else {
                Err(ProcessError::ActionFailed { pid, action })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use crate::{SystemCollector, control::ProcessError};

    #[test]
    fn blocks_protected_pids() {
        let mut collector = SystemCollector::new();

        assert_eq!(
            collector.kill_process(0),
            Err(ProcessError::ProtectedProcess { pid: 0 })
        );

        let own_pid = std::process::id();
        assert_eq!(
            collector.terminate_process(own_pid),
            Err(ProcessError::ProtectedProcess { pid: own_pid })
        );
    }

    #[test]
    fn returns_not_found_for_nonexistent_pid() {
        let mut collector = SystemCollector::new();

        assert_eq!(
            collector.kill_process(u32::MAX),
            Err(ProcessError::NotFound { pid: u32::MAX })
        );
    }

    #[test]
    fn kills_spawned_child_process_safely() {
        #[cfg(windows)]
        let mut child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("no se pudo lanzar el proceso de prueba en Windows");

        #[cfg(unix)]
        let mut child = Command::new("sleep")
            .arg("30")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("no se pudo lanzar el proceso de prueba en Unix");

        let pid = child.id();
        let mut collector = SystemCollector::new();

        let result = collector.kill_process(pid);

        // Si la prueba falla, limpiar el proceso hijo.
        if result.is_err() {
            let _ = child.kill();
        }
        let _ = child.wait();

        assert_eq!(result, Ok(()));
    }
}
