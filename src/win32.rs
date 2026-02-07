use std::collections::HashMap;

use serde::Deserialize;
use winapi::shared::minwindef::{
    DWORD,
    FALSE,
    FILETIME,
};
use winapi::um::handleapi::{
    CloseHandle,
    INVALID_HANDLE_VALUE,
};
use winapi::um::processthreadsapi::{
    GetProcessTimes,
    OpenProcess,
    OpenThread,
    ResumeThread,
    SuspendThread,
};
use winapi::um::tlhelp32::{
    CreateToolhelp32Snapshot,
    PROCESSENTRY32,
    Process32First,
    Process32Next,
    TH32CS_SNAPPROCESS,
    TH32CS_SNAPTHREAD,
    THREADENTRY32,
    Thread32First,
    Thread32Next,
};
use winapi::um::winnt::{
    PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_SUSPEND_RESUME,
};
use wincorda::prelude::*;
use wmi::{
    FilterValue,
    WMIConnection,
};

/// WMI query struct for getting process command line.
#[derive(Deserialize)]
#[serde(rename = "Win32_Process")]
#[serde(rename_all = "PascalCase")]
struct WmiProcess {
    command_line: Option<String>,
}

#[derive(Debug, Clone, Copy)]
enum ThreadOp {
    Suspend,
    Resume,
}

/// Get the process creation time by PID.
pub fn get_process_creation_time(pid: DWORD) -> Option<FILETIME> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
        if handle.is_null() {
            return None;
        }

        let mut creation: FILETIME = std::mem::zeroed();
        let mut exit: FILETIME = std::mem::zeroed();
        let mut kernel: FILETIME = std::mem::zeroed();
        let mut user: FILETIME = std::mem::zeroed();

        let ok = GetProcessTimes(
            handle,
            &raw mut creation,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        );
        CloseHandle(handle);

        if ok == FALSE { None } else { Some(creation) }
    }
}

/// Apply a [`ThreadOp`] to all threads of a process by PID.
fn update_threads(pid: DWORD, op: ThreadOp) -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }

        let mut success = false;
        let mut te: THREADENTRY32 = std::mem::zeroed();
        te.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;

        if Thread32First(snap, &raw mut te) != FALSE {
            loop {
                if te.th32OwnerProcessID == pid {
                    let h = OpenThread(THREAD_SUSPEND_RESUME, FALSE, te.th32ThreadID);
                    if !h.is_null() {
                        match op {
                            ThreadOp::Suspend => {
                                SuspendThread(h);
                            }
                            ThreadOp::Resume => {
                                ResumeThread(h);
                            }
                        }
                        CloseHandle(h);
                        success = true;
                    }
                }
                if Thread32Next(snap, &raw mut te) == FALSE {
                    break;
                }
            }
        }

        CloseHandle(snap);
        success
    }
}

/// Suspend all threads of a process by PID.
pub fn suspend_process(pid: DWORD) -> bool {
    update_threads(pid, ThreadOp::Suspend)
}

/// Resume all threads of a process by PID.
///
/// This lowers the suspend count by one, making it compatible with "resuming"
/// after attaching a debugger.
pub fn resume_process(pid: DWORD) -> bool {
    update_threads(pid, ThreadOp::Resume)
}

/// A single entry from a process snapshot.
pub struct ProcessEntry {
    pub pid: DWORD,
    pub parent_pid: DWORD,
    pub name: String,
}

/// Snapshot all running processes.
pub fn snapshot_processes() -> Vec<ProcessEntry> {
    let mut result = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return result;
        }

        let mut pe: PROCESSENTRY32 = std::mem::zeroed();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32>() as u32;

        if Process32First(snap, &raw mut pe) != FALSE {
            loop {
                let name = NullTerminated::try_from(pe.szExeFile.as_ptr().cast::<wincorda::CHAR>())
                    .unwrap()
                    .to_string();
                result.push(ProcessEntry {
                    pid: pe.th32ProcessID,
                    parent_pid: pe.th32ParentProcessID,
                    name,
                });
                if Process32Next(snap, &raw mut pe) == FALSE {
                    break;
                }
            }
        }

        CloseHandle(snap);
    }
    result
}

/// Query the command line of a process via WMI.
pub fn get_command_line(wmi_con: &WMIConnection, pid: DWORD) -> Option<String> {
    let filters = HashMap::from([("ProcessId".to_string(), FilterValue::Number(i64::from(pid)))]);
    let results: Vec<WmiProcess> = wmi_con.filtered_query(&filters).ok()?;
    results.into_iter().next()?.command_line
}
