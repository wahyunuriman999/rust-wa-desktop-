use std::collections::{HashSet, VecDeque};
use std::ffi::c_void;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
    TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx;
use windows_sys::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetCurrentProcessId, NORMAL_PRIORITY_CLASS,
    OpenProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
};

/// Toggles Windows Efficiency Mode (EcoQoS) + working-set RAM trimming across this host
/// process and all descendant WebView2 processes (`msedgewebview2.exe`).
/// Returns the number of processes updated.
pub fn set_efficiency_mode(enabled: bool) -> usize {
    let mut affected = 0usize;
    unsafe {
        let self_handle = GetCurrentProcess();
        apply_to_handle(self_handle, enabled);
        affected += 1;
    }

    let root_pid = unsafe { GetCurrentProcessId() };
    for pid in collect_descendant_pids(root_pid) {
        let access =
            PROCESS_SET_INFORMATION | PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION;
        let handle = unsafe { OpenProcess(access, 0, pid) };
        if !handle.is_null() {
            unsafe {
                apply_to_handle(handle, enabled);
                CloseHandle(handle);
            }
            affected += 1;
        }
    }

    affected
}

/// Immediately trims unused working-set RAM pages for this process and child WebView2 processes
/// without changing EcoQoS priority (safe to trigger on-demand while active).
pub fn trim_process_tree_ram() -> usize {
    let mut trimmed = 0usize;
    unsafe {
        if SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0) != 0 {
            trimmed += 1;
        }
    }
    let root_pid = unsafe { GetCurrentProcessId() };
    for pid in collect_descendant_pids(root_pid) {
        let handle = unsafe { OpenProcess(PROCESS_SET_QUOTA, 0, pid) };
        if !handle.is_null() {
            unsafe {
                if SetProcessWorkingSetSizeEx(handle, usize::MAX, usize::MAX, 0) != 0 {
                    trimmed += 1;
                }
                CloseHandle(handle);
            }
        }
    }
    trimmed
}

unsafe fn apply_to_handle(handle: HANDLE, eco_on: bool) {
    let mask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION;
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: mask,
        StateMask: if eco_on { mask } else { 0 },
    };
    unsafe {
        let _ = SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            (&raw const state).cast::<c_void>(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        let priority = if eco_on {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        let _ = SetPriorityClass(handle, priority);
        if eco_on {
            let _ = SetProcessWorkingSetSizeEx(handle, usize::MAX, usize::MAX, 0);
        }
    }
}

fn collect_descendant_pids(root_pid: u32) -> Vec<u32> {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return Vec::new();
    }

    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

    unsafe {
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    let mut seen = HashSet::new();
    seen.insert(root_pid);
    let mut queue = VecDeque::new();
    queue.push_back(root_pid);
    let mut descendants = Vec::new();

    while let Some(parent) = queue.pop_front() {
        for &(pid, ppid) in &pairs {
            if ppid == parent && seen.insert(pid) {
                descendants.push(pid);
                queue.push_back(pid);
            }
        }
    }

    descendants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn efficiency_mode_and_ram_trim_succeed_on_current_process() {
        assert!(set_efficiency_mode(true) >= 1);
        assert!(trim_process_tree_ram() >= 1);
        assert!(set_efficiency_mode(false) >= 1);
    }
}
