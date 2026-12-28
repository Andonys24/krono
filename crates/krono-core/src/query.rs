use crate::models::ProcessInfo;

/// Columnas que se ordenaran las listas de procesos
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSortBy {
    Cpu,
    Memory,
    Pid,
    Name,
}

/// Direccion del ordenamiento
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

/// Especificaciones de filtrados y ordenamiento
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessQuery {
    pub sort_by: ProcessSortBy,
    pub direction: SortDirection,
    pub filter: Option<String>,
}

impl Default for ProcessQuery {
    fn default() -> Self {
        Self {
            sort_by: ProcessSortBy::Cpu,
            direction: SortDirection::Descending,
            filter: None,
        }
    }
}

impl ProcessQuery {
    pub fn new(sort_by: ProcessSortBy, direction: SortDirection) -> Self {
        Self {
            sort_by,
            direction,
            filter: None,
        }
    }

    pub fn with_filter(mut self, filter: impl Into<String>) -> Self {
        self.filter = Some(filter.into());
        self
    }

    /// Filtrar y ordenar proceso con referencias prestadas
    pub fn apply<'a>(&self, processes: &'a [ProcessInfo]) -> Vec<&'a ProcessInfo> {
        let needle = self
            .filter
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let mut result: Vec<&'a ProcessInfo> = processes
            .iter()
            .filter(|proc_| match &needle {
                None => true,
                Some(query) => {
                    proc_.name.to_lowercase().contains(query)
                        || proc_.pid.to_string().contains(query)
                }
            })
            .collect();

        result.sort_by(|a, b| {
            let primary = match self.sort_by {
                ProcessSortBy::Cpu => a.cpu_usage.total_cmp(&b.cpu_usage),
                ProcessSortBy::Memory => a.memory_bytes.cmp(&b.memory_bytes),
                ProcessSortBy::Pid => a.pid.cmp(&b.pid),
                ProcessSortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };

            let directed = match self.direction {
                SortDirection::Ascending => primary,
                SortDirection::Descending => primary.reverse(),
            };

            directed.then_with(|| a.pid.cmp(&b.pid))
        });

        result
    }
}

#[cfg(test)]
mod test {
    use crate::{
        ProcessInfo,
        models::ProcessStatus,
        query::{ProcessQuery, ProcessSortBy, SortDirection},
    };

    fn sample_processes() -> Vec<ProcessInfo> {
        vec![
            ProcessInfo {
                pid: 300,
                parent_pid: None,
                name: "zeta.exe".into(),
                cpu_usage: 0.0,
                memory_bytes: 500,
                status: ProcessStatus::Running,
            },
            ProcessInfo {
                pid: 100,
                parent_pid: Some(1),
                name: "Alpha.exe".into(),
                cpu_usage: 25.5,
                memory_bytes: 1_000,
                status: ProcessStatus::Running,
            },
            ProcessInfo {
                pid: 200,
                parent_pid: Some(1),
                name: "beta.exe".into(),
                cpu_usage: 0.0,
                memory_bytes: 2_000,
                status: ProcessStatus::Sleeping,
            },
        ]
    }

    #[test]
    fn sorts_by_cpu_descending_with_pid_tiebreaker() {
        let procs = sample_processes();
        let query = ProcessQuery::default();

        let pids: Vec<u32> = query.apply(&procs).iter().map(|p| p.pid).collect();
        assert_eq!(pids, vec![100, 200, 300]);
    }

    #[test]
    fn sorts_by_memory_and_name() {
        let procs = sample_processes();

        let by_mem: Vec<u32> = ProcessQuery::new(ProcessSortBy::Memory, SortDirection::Descending)
            .apply(&procs)
            .iter()
            .map(|p| p.pid)
            .collect();
        assert_eq!(by_mem, vec![200, 100, 300]);

        let by_name: Vec<u32> = ProcessQuery::new(ProcessSortBy::Name, SortDirection::Ascending)
            .apply(&procs)
            .iter()
            .map(|p| p.pid)
            .collect();
        assert_eq!(by_name, vec![100, 200, 300]);
    }

    #[test]
    fn filters_by_name_case_insensitive_or_pid() {
        let procs = sample_processes();

        let by_name = ProcessQuery::default()
            .with_filter("  alpha ")
            .apply(&procs);
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].pid, 100);

        let by_pid = ProcessQuery::default().with_filter("200").apply(&procs);
        assert_eq!(by_pid.len(), 1);
        assert_eq!(by_pid[0].name, "beta.exe");
    }
}
