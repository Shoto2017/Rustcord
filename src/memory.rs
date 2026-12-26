#[cfg(not(windows))]
use crate::config::TrayMemoryMode;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct ProcessMemInfo {
    pub pid: u32,
    pub name: String,
    pub working_set_bytes: u64,
    pub private_bytes: u64,
    pub is_host: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct MemoryStats {
    pub total_working_set_bytes: u64,
    pub total_private_bytes: u64,
    pub host_working_set_bytes: u64,
    pub webview_process_count: usize,
    pub processes: Vec<ProcessMemInfo>,
}

#[cfg(windows)]
mod win {
    use super::{MemoryStats, ProcessMemInfo};
    use crate::config::TrayMemoryMode;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::sync::atomic::{AtomicU64, Ordering};
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows_core::Interface;

    static VISIBILITY_GEN: AtomicU64 = AtomicU64::new(0);
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
        BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
        PROCESS_SET_QUOTA, PROCESS_VM_READ,
    };
    use wry::{MemoryUsageLevel, WebView, WebViewExtWindows};

    fn wide_buf_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    /// Collects the current process PID and all descendant PIDs without allocating process names.
    fn collect_process_pids(root_pid: u32) -> Vec<u32> {
        let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return vec![root_pid];
            }

            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    children_map
                        .entry(entry.th32ParentProcessID)
                        .or_default()
                        .push(entry.th32ProcessID);
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }

        let mut result = Vec::with_capacity(8);
        let mut visited = HashSet::with_capacity(8);
        let mut queue = VecDeque::with_capacity(8);
        queue.push_back(root_pid);
        visited.insert(root_pid);

        while let Some(pid) = queue.pop_front() {
            result.push(pid);
            if let Some(kids) = children_map.get(&pid) {
                for &child in kids {
                    if visited.insert(child) {
                        queue.push_back(child);
                    }
                }
            }
        }
        result
    }

    /// Collects the current process PID and all descendant process PIDs with their exe names.
    /// Converts UTF-16 exe names to `String` ONLY for processes in our tree (not all OS processes).
    fn collect_process_tree(root_pid: u32) -> Vec<(u32, String)> {
        let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut raw_entries: Vec<(u32, [u16; 260])> = Vec::new();
        let mut pid_to_idx: HashMap<u32, usize> = HashMap::new();

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return vec![(root_pid, "rustcord.exe".to_string())];
            }

            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let pid = entry.th32ProcessID;
                    let idx = raw_entries.len();
                    raw_entries.push((pid, entry.szExeFile));
                    pid_to_idx.insert(pid, idx);
                    children_map
                        .entry(entry.th32ParentProcessID)
                        .or_default()
                        .push(pid);
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }

        let mut result = Vec::with_capacity(8);
        let mut visited = HashSet::with_capacity(8);
        let mut queue = VecDeque::with_capacity(8);
        queue.push_back(root_pid);
        visited.insert(root_pid);

        while let Some(pid) = queue.pop_front() {
            let name = pid_to_idx
                .get(&pid)
                .map(|&idx| wide_buf_to_string(&raw_entries[idx].1))
                .unwrap_or_else(|| "process".to_string());
            result.push((pid, name));
            if let Some(kids) = children_map.get(&pid) {
                for &child in kids {
                    if visited.insert(child) {
                        queue.push_back(child);
                    }
                }
            }
        }
        result
    }

    fn process_memory_info(pid: u32) -> (u64, u64) {
        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                0,
                pid,
            );
            let handle = if handle.is_null() {
                // Sandboxed / AppContainer WebView2 children often reject PROCESS_VM_READ
                // but allow PROCESS_QUERY_LIMITED_INFORMATION for K32GetProcessMemoryInfo.
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)
            } else {
                handle
            };
            let handle = if handle.is_null() {
                OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid)
            } else {
                handle
            };
            if handle.is_null() {
                return (0, 0);
            }
            let mut counters_ex: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            counters_ex.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let ok = K32GetProcessMemoryInfo(
                handle,
                &mut counters_ex as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
                counters_ex.cb,
            );
            CloseHandle(handle);
            if ok != 0 {
                (
                    counters_ex.WorkingSetSize as u64,
                    counters_ex.PrivateUsage as u64,
                )
            } else {
                (0, 0)
            }
        }
    }

    fn stats_for_procs(root_pid: u32, procs: &[(u32, String)]) -> MemoryStats {
        let mut host_bytes = 0u64;
        let mut total_ws = 0u64;
        let mut total_priv = 0u64;
        let mut webview_count = 0usize;
        let mut list = Vec::with_capacity(procs.len());

        for (pid, name) in procs {
            let pid = *pid;
            let (ws, priv_b) = process_memory_info(pid);
            total_ws = total_ws.saturating_add(ws);
            total_priv = total_priv.saturating_add(priv_b);
            let is_host = pid == root_pid;
            if is_host {
                host_bytes = ws;
            } else if ws > 0 {
                webview_count += 1;
            }
            if ws > 0 || is_host {
                list.push(ProcessMemInfo {
                    pid,
                    name: name.clone(),
                    working_set_bytes: ws,
                    private_bytes: priv_b,
                    is_host,
                });
            }
        }

        list.sort_by_key(|a| std::cmp::Reverse(a.working_set_bytes));

        MemoryStats {
            total_working_set_bytes: total_ws,
            total_private_bytes: total_priv,
            host_working_set_bytes: host_bytes,
            webview_process_count: webview_count,
            processes: list,
        }
    }

    fn stats_for_pids(root_pid: u32, pids: &[u32]) -> MemoryStats {
        let mut host_bytes = 0u64;
        let mut total_ws = 0u64;
        let mut total_priv = 0u64;
        let mut webview_count = 0usize;

        for &pid in pids {
            let (ws, priv_b) = process_memory_info(pid);
            total_ws = total_ws.saturating_add(ws);
            total_priv = total_priv.saturating_add(priv_b);
            if pid == root_pid {
                host_bytes = ws;
            } else if ws > 0 {
                webview_count += 1;
            }
        }

        MemoryStats {
            total_working_set_bytes: total_ws,
            total_private_bytes: total_priv,
            host_working_set_bytes: host_bytes,
            webview_process_count: webview_count,
            processes: Vec::new(),
        }
    }

    pub fn get_memory_stats(include_processes: bool) -> MemoryStats {
        let root_pid = std::process::id();
        if include_processes {
            let procs = collect_process_tree(root_pid);
            stats_for_procs(root_pid, &procs)
        } else {
            let pids = collect_process_pids(root_pid);
            stats_for_pids(root_pid, &pids)
        }
    }

    /// Enables or disables Windows EcoQoS (Efficiency Mode) & BELOW_NORMAL priority on WebView2 children.
    pub fn set_background_efficiency(enable: bool) {
        let root_pid = std::process::id();
        let pids = collect_process_pids(root_pid);

        let throttling = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        let priority = if enable {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };

        for pid in pids {
            if pid == root_pid {
                continue;
            }
            unsafe {
                let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
                if !handle.is_null() {
                    let _ = SetPriorityClass(handle, priority);
                    let _ = SetProcessInformation(
                        handle,
                        ProcessPowerThrottling,
                        &throttling as *const _ as *const std::ffi::c_void,
                        std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                    );
                    CloseHandle(handle);
                }
            }
        }
    }

    fn empty_working_sets_pids(pids: &[u32]) {
        for &pid in pids {
            unsafe {
                let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, 0, pid);
                if !handle.is_null() {
                    let _ = K32EmptyWorkingSet(handle);
                    CloseHandle(handle);
                }
            }
        }
    }

    pub fn empty_working_sets_now() {
        let root_pid = std::process::id();
        let pids = collect_process_pids(root_pid);
        empty_working_sets_pids(&pids);
    }

    pub fn trim_process_tree() -> (MemoryStats, MemoryStats) {
        let root_pid = std::process::id();
        let procs = collect_process_tree(root_pid);
        let before = stats_for_procs(root_pid, &procs);
        let pids: Vec<u32> = procs.iter().map(|(pid, _)| *pid).collect();
        empty_working_sets_pids(&pids);
        let after = stats_for_procs(root_pid, &procs);
        (before, after)
    }

    pub fn restore_normal_memory_level(webview: &WebView) {
        let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
    }

    pub fn apply_startup_memory_policy(webview: &WebView) {
        // Always start in Normal memory level for instant boot and zero first-click lag;
        // Low memory level & working-set trim are applied automatically when unfocused, minimized, or hidden to tray.
        let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
    }

    /// Marks WebView2 hidden on the UI thread and returns the new visibility generation.
    /// Caller should schedule `apply_deferred_hidden(gen, eco_qos, should_trim)` ~280ms later.
    pub fn apply_hidden_state(webview: &WebView, mode: TrayMemoryMode) -> u64 {
        let gen = VISIBILITY_GEN.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = webview.set_visible(false);
        match mode {
            TrayMemoryMode::LowMemory => {
                let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
            }
            TrayMemoryMode::Hibernate => {
                let controller = webview.controller();
                unsafe {
                    if let Ok(core) = controller.CoreWebView2() {
                        if let Ok(core3) = core.cast::<ICoreWebView2_3>() {
                            let handler =
                                TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                            let _ = core3.TrySuspend(&handler);
                        }
                    }
                }
            }
            TrayMemoryMode::KeepActive => {}
        }
        gen
    }

    /// Executes deferred EcoQoS & working-set trim on a worker thread, aborting if visibility changed.
    pub fn apply_deferred_hidden(gen: u64, eco_qos: bool, should_trim: bool) {
        if VISIBILITY_GEN.load(Ordering::Acquire) != gen {
            return;
        }
        if eco_qos {
            set_background_efficiency(true);
        }
        if should_trim && VISIBILITY_GEN.load(Ordering::Acquire) == gen {
            empty_working_sets_now();
        }
    }

    pub fn apply_visible_state(webview: &WebView, mode: TrayMemoryMode, eco_qos: bool) {
        VISIBILITY_GEN.fetch_add(1, Ordering::AcqRel);
        if eco_qos {
            set_background_efficiency(false);
        }

        // Always attempt Resume() first (safe no-op if not suspended)
        let controller = webview.controller();
        unsafe {
            if let Ok(core) = controller.CoreWebView2() {
                if let Ok(core3) = core.cast::<ICoreWebView2_3>() {
                    let _ = core3.Resume();
                }
            }
        }

        if mode != TrayMemoryMode::KeepActive {
            let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
        }
        let _ = webview.set_visible(true);
    }

    /// Runs lightweight UI-thread preparation (JS media cleanup + LowMemory hint) before an async OS trim.
    pub fn prepare_webview_for_trim(webview: &WebView) {
        let _ = webview.evaluate_script(
            "if (window.__rustcordOptimizeRam) window.__rustcordOptimizeRam(true);",
        );
        let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
    }

    /// Explicitly closes the WebView2 controller so child processes release profile/cache locks before exit.
    pub fn close_webview_cleanly(webview: &WebView) {
        let controller = webview.controller();
        unsafe {
            let _ = controller.Close();
        }
    }
}

#[cfg(windows)]
pub use win::{
    apply_deferred_hidden, apply_hidden_state, apply_startup_memory_policy, apply_visible_state,
    close_webview_cleanly, empty_working_sets_now, get_memory_stats, prepare_webview_for_trim,
    restore_normal_memory_level, set_background_efficiency, trim_process_tree,
};

#[cfg(not(windows))]
pub fn get_memory_stats(_include_processes: bool) -> MemoryStats {
    MemoryStats::default()
}
#[cfg(not(windows))]
pub fn empty_working_sets_now() {}
#[cfg(not(windows))]
pub fn trim_process_tree() -> (MemoryStats, MemoryStats) {
    (MemoryStats::default(), MemoryStats::default())
}
#[cfg(not(windows))]
pub fn restore_normal_memory_level(_webview: &wry::WebView) {}
#[cfg(not(windows))]
pub fn set_background_efficiency(_enable: bool) {}
#[cfg(not(windows))]
pub fn apply_startup_memory_policy(_webview: &wry::WebView) {}
#[cfg(not(windows))]
pub fn apply_hidden_state(_webview: &wry::WebView, _mode: TrayMemoryMode) -> u64 {
    0
}
#[cfg(not(windows))]
pub fn apply_deferred_hidden(_gen: u64, _eco_qos: bool, _should_trim: bool) {}
#[cfg(not(windows))]
pub fn apply_visible_state(_webview: &wry::WebView, _mode: TrayMemoryMode, _eco_qos: bool) {}
#[cfg(not(windows))]
pub fn prepare_webview_for_trim(_webview: &wry::WebView) {}
#[cfg(not(windows))]
pub fn close_webview_cleanly(_webview: &wry::WebView) {}
