use std::collections::HashMap;

use winapi::shared::minwindef::{
    DWORD,
    FILETIME,
};

use crate::util::filetime_eq;
use crate::win32::{
    get_process_creation_time,
    snapshot_processes,
};

/// Information about a newly discovered process.
#[derive(Debug)]
pub struct ProcessInfo {
    /// PID.
    pub pid: DWORD,
    /// Process name matching to [`ProcessInfo::pid`].
    pub name: String,
    /// Parent PID.
    pub parent_pid: DWORD,
    /// Process name matching to [`ProcessInfo::parent_pid`].
    pub parent_name: String,
}

/// Tracks known processes to detect newly spawned ones between polling cycles.
///
/// A process is considered "new" if its PID hasn't been seen before, or if the
/// PID was reused by a different process (detected via differing creation times).
pub struct ProcessTracker {
    known: HashMap<DWORD, FILETIME>,
}

impl ProcessTracker {
    /// Take an initial snapshot of all running processes and register them as known.
    pub fn new() -> Self {
        let mut known = HashMap::new();
        for entry in snapshot_processes() {
            if let Some(ct) = get_process_creation_time(entry.pid) {
                known.insert(entry.pid, ct);
            }
        }
        Self { known }
    }

    /// Take a new snapshot and return processes that appeared since the last call.
    pub fn update(&mut self) -> Vec<ProcessInfo> {
        let processes = snapshot_processes();
        let names: HashMap<DWORD, &str> =
            processes.iter().map(|e| (e.pid, e.name.as_str())).collect();

        let mut new_processes = Vec::new();
        for entry in &processes {
            let Some(ct) = get_process_creation_time(entry.pid) else {
                continue;
            };

            let is_new = !self
                .known
                .get(&entry.pid)
                .is_some_and(|known_ct| filetime_eq(*known_ct, ct));

            if is_new {
                self.known.insert(entry.pid, ct);
                new_processes.push(ProcessInfo {
                    pid: entry.pid,
                    name: entry.name.clone(),
                    parent_pid: entry.parent_pid,
                    parent_name: (*names.get(&entry.parent_pid).unwrap_or(&"?")).to_string(),
                });
            }
        }

        new_processes
    }
}
