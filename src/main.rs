#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod cache;
mod config;
mod features;
mod icon;
mod memory;
mod particles;
mod settings_ui;
mod themes;
mod tray;

use config::{AppConfig, DiscordBranch};
use muda::MenuEvent;
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Fullscreen, Icon as WindowIcon, ResizeDirection, Window, WindowBuilder};
use tray::{
    AppTray, ID_BRANCH_CANARY, ID_BRANCH_PTB, ID_BRANCH_STABLE, ID_CLEAR_CACHE, ID_GAME_MODE,
    ID_QUIT, ID_RELOAD, ID_SETTINGS, ID_TOGGLE, ID_TRIM_RAM,
};
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use wry::{PageLoadEvent, Theme, WebContext, WebView, WebViewBuilder};

#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

const MAIN_WINDOW_TITLE: &str = "Rustcord";

#[derive(Debug)]
enum UserEvent {
    TrayEvent(TrayIconEvent),
    MenuEvent(MenuEvent),
    OpenSettings,
    TurboTrim,
    MainPageLoaded,
    MainWinDrag,
    MainWinMinimize,
    MainWinMaximize,
    MainWinFullscreen,
    MainWinClose,
    MainWinResize(ResizeDirection),
    MainWinAlwaysOnTop(bool),
    ProxyTestResult {
        ok: bool,
        message: String,
    },
    SettingsIpc(String),
    AutoTrimTick,
    BlurTrimTick,
    TitleRamTick,
    RamStatsReady {
        stats: memory::MemoryStats,
        push_to_settings: bool,
    },
    CacheStatsReady(cache::CacheStats),
    BgAutoTrimDone {
        before: memory::MemoryStats,
        after: memory::MemoryStats,
    },
    ManualTrimDone {
        before: memory::MemoryStats,
        after: memory::MemoryStats,
        notify_toast: bool,
        push_to_settings: bool,
    },
    DeferredHiddenTick {
        gen: u64,
        eco_qos: bool,
        should_trim: bool,
    },
    TrimFollowupTick {
        restore_normal: bool,
    },
    VerifyHidden,
    UnreadPings(bool),
    RestoreNormalMemory,
    ShowFromSecondInstance,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SettingsCmd {
    Init,
    RefreshRamOnly,
    TrimRam,
    EnterGameMode,
    WinClose,
    SwitchBranch {
        branch: DiscordBranch,
    },
    SetShowRamTitle {
        enabled: bool,
    },
    SetAutoTrim {
        seconds: u64,
    },
    Save {
        config: AppConfig,
        restart: bool,
    },
    PreviewCss {
        theme_id: String,
        #[serde(default)]
        theme_style: config::ThemeStyle,
        hide_nitro_upsells: bool,
        reduce_motion: bool,
        aggressive_dom_cleaner: bool,
        show_overlay_badge: bool,
        show_red_button: bool,
        custom_css: String,
        #[serde(default)]
        features: Option<config::FeatureFlags>,
    },
    ClearCache {
        full_reset: bool,
    },
    OpenThemesDir,
    OpenDataDir,
    OpenParticlesDir,
    ReloadParticles,
    TestRedButton,
    TestProxy {
        proxy: config::ProxyConfig,
    },
    SavePinnedDms {
        pinned_dms: Vec<config::PinnedDm>,
    },
}

#[derive(Debug, Default)]
struct CliArgs {
    minimized: bool,
    clear_cache: bool,
    reset_profile: bool,
    wait_pid: Option<u32>,
}

fn parse_cli_args_from<I, S>(args: I) -> CliArgs
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = CliArgs::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_ref() {
            "--minimized" => out.minimized = true,
            "--clear-cache" => out.clear_cache = true,
            "--reset-profile" => out.reset_profile = true,
            "--wait-pid" => {
                if let Some(pid_str) = iter.next() {
                    out.wait_pid = pid_str.as_ref().parse::<u32>().ok();
                }
            }
            _ => {}
        }
    }
    out
}

fn parse_cli_args() -> CliArgs {
    parse_cli_args_from(std::env::args().skip(1))
}

#[cfg(windows)]
fn wait_for_pid_exit(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            let _ = WaitForSingleObject(handle, 6000);
            CloseHandle(handle);
        }
    }
    std::thread::sleep(Duration::from_millis(350));
}

#[cfg(not(windows))]
fn wait_for_pid_exit(_pid: u32) {}

#[cfg(windows)]
struct SingleInstanceGuard {
    mutex: windows_sys::Win32::Foundation::HANDLE,
    wake_event: windows_sys::Win32::Foundation::HANDLE,
    stopping: Arc<AtomicBool>,
    listener: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl SingleInstanceGuard {
    const MUTEX_NAME: &'static str = "Local\\Rustcord_SingleInstance_Mutex_v1";
    const WAKE_EVENT_NAME: &'static str = "Local\\Rustcord_ShowWindow_Event_v1";

    fn wide_name(s: &str) -> Vec<u16> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn signal_existing_instance() -> bool {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

        let name = Self::wide_name(Self::WAKE_EVENT_NAME);
        unsafe {
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
            if !ev.is_null() {
                let ok = SetEvent(ev) != 0;
                CloseHandle(ev);
                return ok;
            }
        }
        false
    }

    fn acquire() -> Option<Self> {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW};

        let mutex_name = Self::wide_name(Self::MUTEX_NAME);
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
            if handle.is_null() {
                return Some(Self {
                    mutex: std::ptr::null_mut(),
                    wake_event: std::ptr::null_mut(),
                    stopping: Arc::new(AtomicBool::new(false)),
                    listener: None,
                });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                if !Self::signal_existing_instance() {
                    focus_existing_window();
                }
                return None;
            }
            let ev_name = Self::wide_name(Self::WAKE_EVENT_NAME);
            let wake_event = CreateEventW(std::ptr::null(), 0, 0, ev_name.as_ptr());
            Some(Self {
                mutex: handle,
                wake_event,
                stopping: Arc::new(AtomicBool::new(false)),
                listener: None,
            })
        }
    }

    fn start_wake_listener(&mut self, proxy: EventLoopProxy<UserEvent>) {
        if self.wake_event.is_null() || self.listener.is_some() {
            return;
        }
        let raw_handle = self.wake_event as usize;
        let stopping = Arc::clone(&self.stopping);
        let jh = std::thread::spawn(move || {
            use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
            use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

            let handle = raw_handle as HANDLE;
            loop {
                let res = unsafe { WaitForSingleObject(handle, INFINITE) };
                if stopping.load(Ordering::Acquire) || res != WAIT_OBJECT_0 {
                    break;
                }
                if proxy.send_event(UserEvent::ShowFromSecondInstance).is_err() {
                    break;
                }
            }
        });
        self.listener = Some(jh);
    }

    fn shutdown(&mut self, release_mutex: bool) {
        self.stopping.store(true, Ordering::Release);
        unsafe {
            if !self.wake_event.is_null() {
                let signaled = windows_sys::Win32::System::Threading::SetEvent(self.wake_event) != 0;
                if let Some(jh) = self.listener.take() {
                    if signaled {
                        let _ = jh.join();
                    }
                }
                windows_sys::Win32::Foundation::CloseHandle(self.wake_event);
                self.wake_event = std::ptr::null_mut();
            }
            if !self.mutex.is_null() {
                if release_mutex {
                    let _ = windows_sys::Win32::System::Threading::ReleaseMutex(self.mutex);
                }
                windows_sys::Win32::Foundation::CloseHandle(self.mutex);
                self.mutex = std::ptr::null_mut();
            }
        }
    }

    fn release(mut self) {
        self.shutdown(true);
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.shutdown(false);
    }
}

#[cfg(windows)]
fn focus_existing_window() {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, _: LPARAM) -> BOOL {
        let mut buf = [0u16; 128];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == MAIN_WINDOW_TITLE || title.starts_with("Rustcord •") {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return 0;
            }
        }
        1
    }

    unsafe {
        EnumWindows(Some(enum_proc), 0);
    }
}

#[cfg(not(windows))]
struct SingleInstanceGuard;

#[cfg(not(windows))]
impl SingleInstanceGuard {
    fn acquire() -> Option<Self> {
        Some(Self)
    }
    fn start_wake_listener(&mut self, _proxy: EventLoopProxy<UserEvent>) {}
    fn release(self) {}
}

fn is_valid_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

fn open_in_external_browser(url: &str) {
    let url = url.trim();
    if !is_valid_http_url(url) {
        return;
    }
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = OsStr::new(url).encode_wide().chain(Some(0)).collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn open_folder_in_explorer(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn is_trusted_discord_origin(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    const ORIGINS: [&str; 4] = [
        "https://discord.com",
        "https://ptb.discord.com",
        "https://canary.discord.com",
        "https://discordapp.com",
    ];
    ORIGINS.iter().any(|origin| {
        lower == *origin
            || lower
                .strip_prefix(origin)
                .is_some_and(|rest| rest.starts_with('/') || rest.starts_with('?') || rest.starts_with('#'))
    })
}

fn is_trusted_ipc_origin(url: &str) -> bool {
    is_trusted_discord_origin(url)
        || url.trim().eq_ignore_ascii_case("chrome-error://chromewebdata/")
}

fn is_discord_internal_url(url: &str) -> bool {
    is_trusted_discord_origin(url) || url.trim().eq_ignore_ascii_case("about:blank")
}

fn parse_resize_dir(s: &str) -> Option<ResizeDirection> {
    match s {
        "North" => Some(ResizeDirection::North),
        "South" => Some(ResizeDirection::South),
        "East" => Some(ResizeDirection::East),
        "West" => Some(ResizeDirection::West),
        "NorthEast" => Some(ResizeDirection::NorthEast),
        "NorthWest" => Some(ResizeDirection::NorthWest),
        "SouthEast" => Some(ResizeDirection::SouthEast),
        "SouthWest" => Some(ResizeDirection::SouthWest),
        _ => None,
    }
}

#[cfg(windows)]
fn apply_windows_window_theme(window: &Window, maximized: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND,
    };
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    let pref: i32 = if maximized {
        DWMWCP_DONOTROUND
    } else {
        DWMWCP_ROUND
    };
    let dark: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

#[cfg(not(windows))]
fn apply_windows_window_theme(_window: &Window, _maximized: bool) {}

#[cfg(windows)]
fn is_window_maximized(window: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsZoomed;
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    unsafe { IsZoomed(hwnd) != 0 }
}

#[cfg(not(windows))]
fn is_window_maximized(window: &Window) -> bool {
    window.is_maximized()
}

#[cfg(windows)]
fn is_window_minimized(window: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    unsafe { IsIconic(hwnd) != 0 }
}

#[cfg(not(windows))]
fn is_window_minimized(window: &Window) -> bool {
    window.is_minimized()
}

/// Minimizes the window to the taskbar via Win32 `WM_SYSCOMMAND(SC_MINIMIZE)` so `tao`'s cached
/// `WindowFlags::VISIBLE` can never accidentally turn a minimize into `SW_HIDE`.
#[cfg(windows)]
fn minimize_window(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, SC_MINIMIZE, WM_SYSCOMMAND};
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
    }
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let _ = SendMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
    }
}

#[cfg(not(windows))]
fn minimize_window(window: &Window) {
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
    }
    window.set_minimized(true);
}

/// Toggles maximize/restore using real Win32 `IsZoomed` + `WM_SYSCOMMAND(SC_MAXIMIZE / SC_RESTORE)`
/// so maximizing never hides the window when `tao`'s internal flags drifted, and always respects
/// the monitor work area (taskbar) cleanly.
#[cfg(windows)]
fn toggle_maximize_window(window: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsZoomed, SendMessageW, SC_MAXIMIZE, SC_RESTORE, WM_SYSCOMMAND,
    };
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
        return is_window_maximized(window);
    }
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let cmd = if IsZoomed(hwnd) != 0 {
            SC_RESTORE
        } else {
            SC_MAXIMIZE
        };
        let _ = SendMessageW(hwnd, WM_SYSCOMMAND, cmd as usize, 0);
    }
    // Keep tao's internal VISIBLE flag synchronized after OS state transition
    window.set_visible(true);
    let now_max = is_window_maximized(window);
    apply_windows_window_theme(window, now_max);
    now_max
}

#[cfg(not(windows))]
fn toggle_maximize_window(window: &Window) -> bool {
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
        return window.is_maximized();
    }
    let next = !window.is_maximized();
    window.set_maximized(next);
    next
}

/// Prevents an oversized saved window size (e.g. from older builds that saved maximized bounds)
/// from making unmaximized mode indistinguishable from maximized mode.
#[cfg(windows)]
fn sanitize_startup_window_size(width: u32, height: u32) -> (u32, u32) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

    let w = width.max(720);
    let h = height.max(500);
    unsafe {
        let mut work: RECT = std::mem::zeroed();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut work as *mut RECT as *mut std::ffi::c_void,
            0,
        ) != 0
        {
            let work_w = (work.right - work.left).max(800) as u32;
            let work_h = (work.bottom - work.top).max(600) as u32;
            if w >= work_w && h >= work_h {
                return (1240.min(work_w.saturating_sub(80)).max(720), 800.min(work_h.saturating_sub(80)).max(500));
            }
        }
    }
    (w, h)
}

#[cfg(not(windows))]
fn sanitize_startup_window_size(width: u32, height: u32) -> (u32, u32) {
    (width.max(720), height.max(500))
}

/// Synchronously hides the Win32 HWND via both `tao` and native Win32 APIs so a frameless
/// WebView2 window can never get stuck on screen as a bare white rectangle.
#[cfg(windows)]
fn force_hide_window(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SW_HIDE,
    };
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    window.set_visible(false);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
}

#[cfg(not(windows))]
fn force_hide_window(window: &Window) {
    window.set_visible(false);
}

#[cfg(windows)]
fn is_hwnd_visible(window: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    unsafe { IsWindowVisible(hwnd) != 0 }
}

#[cfg(not(windows))]
fn is_hwnd_visible(_window: &Window) -> bool {
    false
}

#[cfg(windows)]
fn force_show_window(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SendMessageW, SetForegroundWindow, ShowWindow, SC_RESTORE, SW_SHOW, WM_SYSCOMMAND,
    };
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    window.set_visible(true);
    unsafe {
        if IsIconic(hwnd) != 0 {
            let _ = SendMessageW(hwnd, WM_SYSCOMMAND, SC_RESTORE as usize, 0);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    window.set_focus();
}

#[cfg(not(windows))]
fn force_show_window(window: &Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

fn spawn_restart(extra_args: &[&str], guard: &mut Option<SingleInstanceGuard>) {
    if let Some(g) = guard.take() {
        g.release();
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = Command::new(exe);
        cmd.arg("--wait-pid").arg(std::process::id().to_string());
        for a in extra_args {
            cmd.arg(a);
        }
        let _ = cmd.spawn();
    }
}

enum WorkerTask {
    RamStats { push_to_settings: bool },
    CacheStats(PathBuf),
    BgAutoTrim,
    ManualTrim {
        apply_eco_qos: bool,
        notify_toast: bool,
        push_to_settings: bool,
    },
    DeferredHidden {
        gen: u64,
        eco_qos: bool,
        should_trim: bool,
    },
    TrimFollowup {
        restore_normal: bool,
    },
}

#[derive(Clone)]
struct BackgroundWorker {
    tx: mpsc::Sender<WorkerTask>,
}

impl BackgroundWorker {
    fn start(proxy: EventLoopProxy<UserEvent>) -> Self {
        let (tx, rx) = mpsc::channel::<WorkerTask>();
        std::thread::spawn(move || {
            while let Ok(task) = rx.recv() {
                match task {
                    WorkerTask::RamStats { push_to_settings } => {
                        let stats = memory::get_memory_stats(push_to_settings);
                        RAM_STATS_IN_FLIGHT.store(false, Ordering::Release);
                        let _ = proxy.send_event(UserEvent::RamStatsReady {
                            stats,
                            push_to_settings,
                        });
                    }
                    WorkerTask::CacheStats(dir) => {
                        let stats = cache::get_cache_stats(&dir);
                        CACHE_STATS_IN_FLIGHT.store(false, Ordering::Release);
                        let _ = proxy.send_event(UserEvent::CacheStatsReady(stats));
                    }
                    WorkerTask::BgAutoTrim => {
                        let (before, after) = memory::trim_process_tree();
                        BG_TRIM_IN_FLIGHT.store(false, Ordering::Release);
                        let _ = proxy.send_event(UserEvent::BgAutoTrimDone { before, after });
                    }
                    WorkerTask::ManualTrim {
                        apply_eco_qos,
                        notify_toast,
                        push_to_settings,
                    } => {
                        if apply_eco_qos {
                            memory::set_background_efficiency(true);
                        }
                        let (before, after) = memory::trim_process_tree();
                        MANUAL_TRIM_IN_FLIGHT.store(false, Ordering::Release);
                        let _ = proxy.send_event(UserEvent::ManualTrimDone {
                            before,
                            after,
                            notify_toast,
                            push_to_settings,
                        });
                    }
                    WorkerTask::DeferredHidden {
                        gen,
                        eco_qos,
                        should_trim,
                    } => {
                        memory::apply_deferred_hidden(gen, eco_qos, should_trim);
                    }
                    WorkerTask::TrimFollowup { restore_normal } => {
                        memory::empty_working_sets_now();
                        if restore_normal {
                            let _ = proxy.send_event(UserEvent::RestoreNormalMemory);
                        }
                    }
                }
            }
        });
        Self { tx }
    }

    fn request_ram_stats(&self, push_to_settings: bool) {
        if RAM_STATS_IN_FLIGHT.swap(true, Ordering::AcqRel) {
            return;
        }
        if self
            .tx
            .send(WorkerTask::RamStats { push_to_settings })
            .is_err()
        {
            RAM_STATS_IN_FLIGHT.store(false, Ordering::Release);
        }
    }

    fn request_cache_stats(&self, webview_dir: &std::path::Path) {
        if CACHE_STATS_IN_FLIGHT.swap(true, Ordering::AcqRel) {
            return;
        }
        if self
            .tx
            .send(WorkerTask::CacheStats(webview_dir.to_path_buf()))
            .is_err()
        {
            CACHE_STATS_IN_FLIGHT.store(false, Ordering::Release);
        }
    }

    fn request_bg_auto_trim(&self) {
        if BG_TRIM_IN_FLIGHT.swap(true, Ordering::AcqRel) {
            return;
        }
        if self.tx.send(WorkerTask::BgAutoTrim).is_err() {
            BG_TRIM_IN_FLIGHT.store(false, Ordering::Release);
        }
    }

    fn request_manual_trim(
        &self,
        apply_eco_qos: bool,
        notify_toast: bool,
        push_to_settings: bool,
    ) {
        if MANUAL_TRIM_IN_FLIGHT.swap(true, Ordering::AcqRel) {
            return;
        }
        if self
            .tx
            .send(WorkerTask::ManualTrim {
                apply_eco_qos,
                notify_toast,
                push_to_settings,
            })
            .is_err()
        {
            MANUAL_TRIM_IN_FLIGHT.store(false, Ordering::Release);
        }
    }

    fn request_deferred_hidden(&self, gen: u64, eco_qos: bool, should_trim: bool) {
        let _ = self.tx.send(WorkerTask::DeferredHidden {
            gen,
            eco_qos,
            should_trim,
        });
    }

    fn request_trim_followup(&self, restore_normal: bool) {
        let _ = self.tx.send(WorkerTask::TrimFollowup { restore_normal });
    }
}

struct SchedulerState {
    generation: u64,
    hidden: bool,
    focused: bool,
    settings_open: bool,
    trim_on_blur: bool,
    show_ram_in_title: bool,
    auto_trim_sec: u64,
    verify_deadlines: [Option<Instant>; 2],
    hidden_defer: Option<(Instant, u64, bool, bool)>,
    trim_followup: Option<(Instant, bool)>,
}

#[derive(Clone)]
struct SchedulerHandle {
    inner: Arc<(Mutex<SchedulerState>, Condvar)>,
}

impl SchedulerHandle {
    fn start(initial: SchedulerState, proxy: EventLoopProxy<UserEvent>) -> Self {
        let inner = Arc::new((Mutex::new(initial), Condvar::new()));
        let bg = Arc::clone(&inner);
        std::thread::spawn(move || {
            let mut last_trim = Instant::now();
            let mut last_title_tick = Instant::now();
            let mut blur_since: Option<Instant> = None;
            let mut blur_trimmed = false;

            loop {
                let mut events_to_send: Vec<UserEvent> = Vec::new();
                let (lock, cvar) = &*bg;
                let (wait_dur, gen_before) = {
                    let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                    let now = Instant::now();
                    let mut next_wait = Duration::from_secs(60);

                    // 1. Verify-hidden watchdog deadlines (replaces spawning a thread per hide)
                    for slot in &mut st.verify_deadlines {
                        if let Some(deadline) = *slot {
                            if now >= deadline {
                                *slot = None;
                                events_to_send.push(UserEvent::VerifyHidden);
                            } else {
                                next_wait = next_wait.min(deadline.saturating_duration_since(now));
                            }
                        }
                    }

                    // 1b. Deferred hidden EcoQoS + trim (280ms after hiding to tray)
                    if let Some((deadline, gen, eco_qos, should_trim)) = st.hidden_defer {
                        if now >= deadline {
                            st.hidden_defer = None;
                            events_to_send.push(UserEvent::DeferredHiddenTick {
                                gen,
                                eco_qos,
                                should_trim,
                            });
                        } else {
                            next_wait = next_wait.min(deadline.saturating_duration_since(now));
                        }
                    }

                    // 1c. Follow-up working-set flush (450ms after manual/blur trim)
                    if let Some((deadline, restore_normal)) = st.trim_followup {
                        if now >= deadline {
                            st.trim_followup = None;
                            events_to_send.push(UserEvent::TrimFollowupTick { restore_normal });
                        } else {
                            next_wait = next_wait.min(deadline.saturating_duration_since(now));
                        }
                    }

                    // 2. Titlebar/tray RAM telemetry (skip when settings modal is open & polling every 2s)
                    if !(st.settings_open && !st.hidden) {
                        let title_interval = Duration::from_secs(if st.hidden {
                            15
                        } else if st.show_ram_in_title {
                            3
                        } else {
                            10
                        });
                        let elapsed = now.saturating_duration_since(last_title_tick);
                        if elapsed >= title_interval {
                            last_title_tick = now;
                            events_to_send.push(UserEvent::TitleRamTick);
                            next_wait = next_wait.min(title_interval);
                        } else {
                            next_wait = next_wait.min(title_interval - elapsed);
                        }
                    }

                    // 3. Auto-trim 10s after losing focus (e.g. user alt-tabbed to a game)
                    if !st.hidden && !st.focused && st.trim_on_blur {
                        let started = *blur_since.get_or_insert(now);
                        if !blur_trimmed {
                            let blur_target = Duration::from_secs(10);
                            let elapsed = now.saturating_duration_since(started);
                            if elapsed >= blur_target {
                                blur_trimmed = true;
                                events_to_send.push(UserEvent::BlurTrimTick);
                            } else {
                                next_wait = next_wait.min(blur_target - elapsed);
                            }
                        }
                    } else {
                        blur_since = None;
                        blur_trimmed = false;
                    }

                    // 4. Periodic working-set auto-trim
                    if st.auto_trim_sec > 0 {
                        let trim_interval = Duration::from_secs(st.auto_trim_sec);
                        let elapsed = now.saturating_duration_since(last_trim);
                        if elapsed >= trim_interval {
                            last_trim = now;
                            events_to_send.push(UserEvent::AutoTrimTick);
                            next_wait = next_wait.min(trim_interval);
                        } else {
                            next_wait = next_wait.min(trim_interval - elapsed);
                        }
                    }

                    if events_to_send.is_empty() {
                        // Sleep atomically under the same lock — zero lost-wakeup window
                        let _ = cvar.wait_timeout(st, next_wait);
                        continue;
                    }
                    (next_wait, st.generation)
                };

                for ev in events_to_send {
                    if proxy.send_event(ev).is_err() {
                        return;
                    }
                }

                let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                if guard.generation == gen_before {
                    let _ = cvar.wait_timeout(guard, wait_dur);
                }
            }
        });
        Self { inner }
    }

    fn update(&self, f: impl FnOnce(&mut SchedulerState)) {
        let (lock, cvar) = &*self.inner;
        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut st);
        st.generation = st.generation.wrapping_add(1);
        cvar.notify_one();
    }

    fn schedule_verify_hidden(&self) {
        let now = Instant::now();
        self.update(|st| {
            st.verify_deadlines = [
                Some(now + Duration::from_millis(60)),
                Some(now + Duration::from_millis(220)),
            ];
        });
    }

    fn schedule_hidden_defer(&self, gen: u64, eco_qos: bool, should_trim: bool) {
        if !eco_qos && !should_trim {
            return;
        }
        let deadline = Instant::now() + Duration::from_millis(280);
        self.update(|st| {
            st.hidden_defer = Some((deadline, gen, eco_qos, should_trim));
        });
    }

    fn schedule_trim_followup(&self, restore_normal: bool) {
        let deadline = Instant::now() + Duration::from_millis(450);
        self.update(|st| {
            let keep_restore = restore_normal
                || st.trim_followup.is_some_and(|(_, prev_restore)| prev_restore);
            st.trim_followup = Some((deadline, keep_restore));
        });
    }
}

static RAM_STATS_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static CACHE_STATS_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static BG_TRIM_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static MANUAL_TRIM_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct AppState {
    window: Window,
    webview: WebView,
    tray: Option<AppTray>,
    guard: Option<SingleInstanceGuard>,
    cfg: AppConfig,
    startup_cfg: AppConfig,
    webview_dir: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
    worker: BackgroundWorker,
    scheduler: SchedulerHandle,
    is_hidden: bool,
    is_focused: bool,
    is_maximized: bool,
    in_game_mode: bool,
    hidden_since: Option<Instant>,
    settings_open: bool,
    last_title_meta: String,
    last_ram_stats: Option<memory::MemoryStats>,
    current_effective_args: String,
    particles_loaded: bool,
    particle_urls_json: String,
}

impl AppState {
    fn exit_cleanly(&mut self) -> ! {
        let _ = self.cfg.save();
        force_hide_window(&self.window);
        // Close WebView2 controller explicitly so msedgewebview2.exe releases profile/cache locks
        memory::close_webview_cleanly(&self.webview);
        // Drop tray icon explicitly before process exit so Windows removes it immediately
        self.tray = None;
        if let Some(g) = self.guard.take() {
            g.release();
        }
        std::process::exit(0);
    }

    fn restart_and_exit(&mut self, extra_args: &[&str]) -> ! {
        let _ = self.cfg.save();
        spawn_restart(extra_args, &mut self.guard);
        self.exit_cleanly()
    }

    fn set_settings_open(&mut self, open: bool) {
        self.settings_open = open;
        self.scheduler.update(|st| st.settings_open = open);
    }

    fn close_settings_overlay(&mut self) {
        if self.settings_open {
            self.set_settings_open(false);
            let _ = self
                .webview
                .evaluate_script(&settings_ui::build_close_settings_script(false));
        }
    }

    fn build_settings_init_payload(&mut self) -> serde_json::Value {
        let files = particles::list_texture_names();
        let autostart_actual = autostart::is_enabled();
        self.cfg.autostart = autostart_actual;
        json!({
            "type": "init",
            "config": &self.cfg,
            "startup_config": &self.startup_cfg,
            "themes": themes::builtin_themes(),
            "ram": self.last_ram_stats.as_ref(),
            "cache": serde_json::Value::Null,
            "autostart_actual": autostart_actual,
            "effective_args": &self.current_effective_args,
            "themes_dir": AppConfig::themes_dir().display().to_string(),
            "particles_dir": particles::particles_dir().display().to_string(),
            "particle_files": files,
        })
    }

    fn send_to_settings(&self, payload: &serde_json::Value) {
        if let Some(script) = settings_ui::build_settings_message_script(payload) {
            let _ = self.webview.evaluate_script(&script);
        }
    }

    fn update_window_and_tray_ram(&mut self, ram_bytes: u64) {
        let mb = (ram_bytes as f64) / (1024.0 * 1024.0);
        if let Some(ref t) = self.tray {
            t.set_tooltip_with_ram(self.cfg.branch, Some(mb), self.in_game_mode);
        }
        // Never touch window title or run JS in WebView2 while hidden in tray / Game Mode / Hibernate
        if self.is_hidden {
            return;
        }
        let meta = if self.cfg.show_ram_in_title {
            format!("• {} • {:.0} МБ ОЗУ", self.cfg.branch.label(), mb)
        } else {
            format!("• {}", self.cfg.branch.label())
        };
        if meta == self.last_title_meta {
            return;
        }
        self.last_title_meta = meta.clone();

        if self.cfg.show_ram_in_title {
            self.window.set_title(&format!(
                "Rustcord • {} • {:.0} МБ ОЗУ",
                self.cfg.branch.label(),
                mb
            ));
        } else {
            self.window.set_title(MAIN_WINDOW_TITLE);
        }
        let _ = self
            .webview
            .evaluate_script(&themes::build_title_meta_script(&meta));
    }

    fn sync_lazy_particles(&mut self) -> bool {
        if self.cfg.show_red_button && !self.particles_loaded {
            let (urls_json, _) = particles::load_textures_json();
            self.particle_urls_json = urls_json;
            self.particles_loaded = true;
            true
        } else if !self.cfg.show_red_button && self.particles_loaded {
            self.particle_urls_json = "[]".to_string();
            self.particles_loaded = false;
            true
        } else {
            false
        }
    }

    fn apply_live_ui(&mut self, include_loaded_particles: bool) {
        let send_particles = if include_loaded_particles {
            self.particles_loaded
        } else {
            self.sync_lazy_particles()
        };
        let particles_arg = send_particles.then_some(self.particle_urls_json.as_str());
        let css = themes::build_combined_css(&self.cfg);
        let features_json =
            serde_json::to_string(&self.cfg.features).unwrap_or_else(|_| "{}".to_string());
        let script = themes::build_live_update_script(
            &css,
            self.cfg.aggressive_dom_cleaner,
            self.cfg.show_overlay_badge,
            self.cfg.show_red_button,
            self.cfg.reduce_motion,
            self.cfg.always_on_top,
            particles_arg,
            &features_json,
        );
        let _ = self.webview.evaluate_script(&script);
    }

    fn sync_maximized_ui(&mut self, force: bool) {
        let is_max = is_window_maximized(&self.window) || self.window.fullscreen().is_some();
        if !force && is_max == self.is_maximized {
            return;
        }
        self.is_maximized = is_max;
        apply_windows_window_theme(&self.window, is_max);
        if !self.is_hidden {
            let _ = self
                .webview
                .evaluate_script(&themes::build_maximized_script(is_max));
        }
    }

    fn show_from_hidden(&mut self) {
        self.hidden_since = None;
        self.in_game_mode = false;
        self.is_hidden = false;
        self.is_focused = true;
        self.scheduler.update(|st| {
            st.hidden = false;
            st.focused = true;
            st.hidden_defer = None;
        });
        memory::apply_visible_state(
            &self.webview,
            self.cfg.tray_memory_mode,
            self.cfg.eco_qos_in_background,
        );
        force_show_window(&self.window);
        self.sync_maximized_ui(true);
        self.last_title_meta.clear();
        self.worker.request_ram_stats(false);
    }

    /// Unified, race-free hide-to-tray routine:
    /// 1. Runs JS cleanup BEFORE hiding WebView2
    /// 2. Synchronously hides the parent Win32 HWND (ShowWindow + SetWindowPos)
    /// 3. Hides WebView2 and schedules background EcoQoS/trim (never blocking the Win32 message pump)
    /// 4. Schedules a 60ms + 220ms visibility watchdog via scheduler (zero extra thread spawn).
    fn hide_to_tray(&mut self, mode: config::TrayMemoryMode, eco_qos: bool, game_mode: bool) {
        self.close_settings_overlay();
        if mode != config::TrayMemoryMode::KeepActive {
            let _ = self.webview.evaluate_script(
                "if (window.__rustcordOptimizeRam) window.__rustcordOptimizeRam(true);",
            );
        }

        self.hidden_since = Some(Instant::now());
        self.is_hidden = true;
        self.is_focused = false;
        self.in_game_mode = game_mode;
        self.scheduler.update(|st| {
            st.hidden = true;
            st.focused = false;
            st.settings_open = false;
        });

        force_hide_window(&self.window);
        let gen = memory::apply_hidden_state(&self.webview, mode);
        let should_trim = mode != config::TrayMemoryMode::KeepActive;
        self.scheduler.schedule_hidden_defer(gen, eco_qos, should_trim);

        if let Some(ref t) = self.tray {
            t.set_tooltip_with_ram(self.cfg.branch, None, game_mode);
        }

        self.scheduler.schedule_verify_hidden();
    }

    fn enter_game_mode(&mut self) {
        self.hide_to_tray(config::TrayMemoryMode::LowMemory, true, true);
    }

    /// Returns `true` if the application should exit completely.
    fn handle_close(&mut self) -> bool {
        if self.cfg.auto_game_mode_on_close && self.tray.is_some() {
            self.enter_game_mode();
            false
        } else if self.cfg.minimize_to_tray && self.tray.is_some() {
            self.hide_to_tray(
                self.cfg.tray_memory_mode,
                self.cfg.eco_qos_in_background,
                false,
            );
            false
        } else {
            let _ = self.cfg.save();
            true
        }
    }

    fn toggle_window(&mut self) {
        if self.is_hidden || !self.is_focused {
            self.show_from_hidden();
        } else if self.cfg.auto_game_mode_on_close {
            self.enter_game_mode();
        } else {
            self.hide_to_tray(
                self.cfg.tray_memory_mode,
                self.cfg.eco_qos_in_background,
                false,
            );
        }
    }

    fn trigger_async_trim(
        &self,
        apply_eco_qos: bool,
        notify_toast: bool,
        push_to_settings: bool,
        restore_normal_after: bool,
    ) {
        memory::prepare_webview_for_trim(&self.webview);
        self.worker
            .request_manual_trim(apply_eco_qos, notify_toast, push_to_settings);
        self.scheduler.schedule_trim_followup(restore_normal_after);
    }

    fn run_turbo_trim(&mut self) {
        let visible = !self.is_hidden;
        self.trigger_async_trim(false, visible, self.settings_open, visible);
    }

    fn switch_branch(&mut self, branch: DiscordBranch) {
        self.cfg.branch = branch;
        let _ = self.cfg.save();
        self.set_settings_open(false);
        self.last_title_meta.clear();
        if let Some(ref t) = self.tray {
            t.set_branch(branch);
        }
        if let Some(ws) = self
            .last_ram_stats
            .as_ref()
            .map(|s| s.total_working_set_bytes)
        {
            self.update_window_and_tray_ram(ws);
        }
        self.worker.request_ram_stats(false);
        let _ = self.webview.load_url(branch.url());
    }

    fn open_or_toggle_settings(&mut self, allow_toggle_close: bool) {
        let was_hidden = self.is_hidden;
        if was_hidden {
            self.hidden_since = None;
            self.in_game_mode = false;
            self.is_hidden = false;
            self.is_focused = true;
            self.scheduler.update(|st| {
                st.hidden = false;
                st.focused = true;
                st.hidden_defer = None;
            });
            memory::apply_visible_state(
                &self.webview,
                self.cfg.tray_memory_mode,
                self.cfg.eco_qos_in_background,
            );
            force_show_window(&self.window);
            self.sync_maximized_ui(true);
        } else if is_window_minimized(&self.window) {
            force_show_window(&self.window);
            self.sync_maximized_ui(true);
        } else {
            self.window.set_visible(true);
            self.window.set_focus();
        }

        if self.settings_open && allow_toggle_close && !was_hidden {
            self.close_settings_overlay();
            return;
        }

        themes::invalidate_external_themes_cache();
        let payload = self.build_settings_init_payload();
        let script = settings_ui::build_open_settings_script(&payload);
        let _ = self.webview.evaluate_script(&script);
        self.set_settings_open(true);

        // Fetch fresh RAM & disk cache stats asynchronously without delaying modal open
        self.worker.request_ram_stats(true);
        self.worker.request_cache_stats(&self.webview_dir);
    }
}

fn spawn_proxy_test(proxy_cfg: config::ProxyConfig, event_proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        use std::net::{TcpStream, ToSocketAddrs};

        let Some((host, port)) = proxy_cfg.target_host_port() else {
            let _ = event_proxy.send_event(UserEvent::ProxyTestResult {
                ok: false,
                message: "Укажите корректный хост и порт прокси (например 127.0.0.1 и 1080)."
                    .to_string(),
            });
            return;
        };

        let addr_str = format!("{}:{}", host, port);
        let started = Instant::now();
        let res = match addr_str.to_socket_addrs() {
            Ok(mut addrs) => {
                if let Some(sock_addr) = addrs.next() {
                    TcpStream::connect_timeout(&sock_addr, Duration::from_secs(2))
                        .map(|_| started.elapsed().as_millis())
                        .map_err(|e| format!("{e}"))
                } else {
                    Err("Не удалось разрешить адрес прокси".to_string())
                }
            }
            Err(e) => Err(format!("Ошибка адреса: {e}")),
        };

        let (ok, message) = match res {
            Ok(ms) => (
                true,
                format!("✓ Прокси {addr_str} отвечает ({ms} мс)! Сохраните и перезапустите Rustcord."),
            ),
            Err(err) => (
                false,
                format!("✕ Не удалось подключиться к {addr_str} ({err}). Проверьте, запущен ли ваш прокси-клиент."),
            ),
        };
        let _ = event_proxy.send_event(UserEvent::ProxyTestResult { ok, message });
    });
}

fn main() {
    let cli = parse_cli_args();

    if let Some(pid) = cli.wait_pid {
        wait_for_pid_exit(pid);
    }

    let mut instance_guard = match SingleInstanceGuard::acquire() {
        Some(g) => Some(g),
        None => return,
    };

    let webview_dir = AppConfig::webview_data_dir();
    if cli.reset_profile {
        cache::reset_entire_profile(&webview_dir);
    } else if cli.clear_cache {
        cache::clear_cache_dirs(&webview_dir);
    }

    let mut cfg = AppConfig::load();
    cfg.autostart = autostart::is_enabled();

    let start_hidden = cli.minimized || cfg.start_minimized;
    let effective_args = cfg.build_browser_args();
    // Lazy-load particle textures only when the Red Button is actually enabled
    let particles_loaded = cfg.show_red_button;
    let particle_urls_json = if cfg.show_red_button {
        particles::load_textures_json().0
    } else {
        "[]".to_string()
    };
    let combined_css = themes::build_combined_css(&cfg);
    let initial_meta = format!("• {}", cfg.branch.label());
    let pinned_dms_json =
        serde_json::to_string(&cfg.pinned_dms).unwrap_or_else(|_| "[]".to_string());
    let features_json =
        serde_json::to_string(&cfg.features).unwrap_or_else(|_| "{}".to_string());
    let init_script = themes::build_init_script(
        &combined_css,
        cfg.aggressive_dom_cleaner,
        cfg.show_overlay_badge,
        cfg.show_red_button,
        cfg.reduce_motion,
        cfg.always_on_top,
        &particle_urls_json,
        &pinned_dms_json,
        &features_json,
        &initial_meta,
    );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    if let Some(ref mut g) = instance_guard {
        g.start_wake_listener(proxy.clone());
    }

    let proxy_tray = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |ev| {
        let _ = proxy_tray.send_event(UserEvent::TrayEvent(ev));
    }));
    let proxy_menu = proxy.clone();
    MenuEvent::set_event_handler(Some(move |ev| {
        let _ = proxy_menu.send_event(UserEvent::MenuEvent(ev));
    }));

    let (icon64_rgba, icon64_w, icon64_h) = icon::generate_icon_rgba_sized(64);
    let app_tray = AppTray::new(cfg.branch, &icon64_rgba).ok();
    let window_icon = WindowIcon::from_rgba(icon64_rgba, icon64_w, icon64_h).ok();

    let (init_w, init_h) = sanitize_startup_window_size(cfg.window_width, cfg.window_height);
    cfg.window_width = init_w;
    cfg.window_height = init_h;

    let main_window = WindowBuilder::new()
        .with_title(MAIN_WINDOW_TITLE)
        .with_decorations(false)
        .with_resizable(true)
        .with_always_on_top(cfg.always_on_top)
        .with_inner_size(LogicalSize::new(init_w as f64, init_h as f64))
        .with_min_inner_size(LogicalSize::new(640.0, 440.0))
        .with_visible(!start_hidden)
        .with_window_icon(window_icon)
        .build(&event_loop)
        .expect("Failed to create main Rustcord window");
    apply_windows_window_theme(&main_window, false);

    let main_window_id = main_window.id();
    let mut web_context = WebContext::new(Some(webview_dir.clone()));

    let proxy_ipc = proxy.clone();
    let proxy_load = proxy.clone();
    #[allow(unused_mut)]
    let mut builder = WebViewBuilder::with_web_context(&mut web_context)
        .with_url(cfg.branch.url())
        .with_initialization_script(&init_script)
        .with_theme(Theme::Dark)
        .with_background_color((17, 14, 14, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_on_page_load_handler(move |event, _url| {
            if matches!(event, PageLoadEvent::Finished) {
                let _ = proxy_load.send_event(UserEvent::MainPageLoaded);
            }
        })
        .with_ipc_handler(move |req| {
            let body = req.body().as_str();
            // Always allow native window chrome controls regardless of current URL/redirect state
            match body {
                "win_drag" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinDrag);
                    return;
                }
                "win_minimize" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinMinimize);
                    return;
                }
                "win_maximize" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinMaximize);
                    return;
                }
                "win_fullscreen" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinFullscreen);
                    return;
                }
                "win_close" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinClose);
                    return;
                }
                other if other.starts_with("win_resize:") => {
                    if let Some(dir) = other.strip_prefix("win_resize:").and_then(parse_resize_dir)
                    {
                        let _ = proxy_ipc.send_event(UserEvent::MainWinResize(dir));
                    }
                    return;
                }
                _ => {}
            }

            let origin = req.uri().to_string();
            if !is_trusted_ipc_origin(&origin) {
                return;
            }
            if body.starts_with('{') {
                let _ = proxy_ipc.send_event(UserEvent::SettingsIpc(body.to_string()));
                return;
            }
            match body {
                "open_settings" => {
                    let _ = proxy_ipc.send_event(UserEvent::OpenSettings);
                }
                "turbo_trim" => {
                    let _ = proxy_ipc.send_event(UserEvent::TurboTrim);
                }
                "win_aot:1" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinAlwaysOnTop(true));
                }
                "win_aot:0" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinAlwaysOnTop(false));
                }
                "unread:1" => {
                    let _ = proxy_ipc.send_event(UserEvent::UnreadPings(true));
                }
                "unread:0" => {
                    let _ = proxy_ipc.send_event(UserEvent::UnreadPings(false));
                }
                other => {
                    if let Some(url) = other.strip_prefix("open_url:") {
                        if is_trusted_discord_origin(&origin) {
                            open_in_external_browser(url);
                        }
                    }
                }
            }
        })
        .with_new_window_req_handler(|url: String| {
            if is_discord_internal_url(&url) {
                true
            } else {
                if is_valid_http_url(&url) {
                    open_in_external_browser(&url);
                }
                false
            }
        });

    #[cfg(windows)]
    {
        if !effective_args.is_empty() {
            builder = builder.with_additional_browser_args(&effective_args);
        }
    }

    let main_webview = builder
        .build(&main_window)
        .expect("Failed to initialize WebView2");

    memory::apply_startup_memory_policy(&main_webview);

    let worker = BackgroundWorker::start(proxy.clone());
    let scheduler = SchedulerHandle::start(
        SchedulerState {
            generation: 0,
            hidden: start_hidden,
            focused: !start_hidden,
            settings_open: false,
            trim_on_blur: cfg.trim_on_blur,
            show_ram_in_title: cfg.show_ram_in_title,
            auto_trim_sec: cfg.auto_trim_interval_sec,
            verify_deadlines: [None, None],
            hidden_defer: None,
            trim_followup: None,
        },
        proxy.clone(),
    );

    if start_hidden {
        let gen = memory::apply_hidden_state(&main_webview, cfg.tray_memory_mode);
        let should_trim = cfg.tray_memory_mode != config::TrayMemoryMode::KeepActive;
        scheduler.schedule_hidden_defer(gen, cfg.eco_qos_in_background, should_trim);
    }

    let startup_cfg = cfg.clone();
    let mut app = AppState {
        window: main_window,
        webview: main_webview,
        tray: app_tray,
        guard: instance_guard,
        cfg,
        startup_cfg,
        webview_dir,
        proxy,
        worker,
        scheduler,
        is_hidden: start_hidden,
        is_focused: !start_hidden,
        is_maximized: false,
        in_game_mode: false,
        hidden_since: if start_hidden {
            Some(Instant::now())
        } else {
            None
        },
        settings_open: false,
        last_title_meta: String::new(),
        last_ram_stats: None,
        current_effective_args: effective_args,
        particles_loaded,
        particle_urls_json,
    };

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                window_id,
                event: win_event,
                ..
            } => {
                if window_id == main_window_id {
                    match win_event {
                        WindowEvent::CloseRequested => {
                            if app.handle_close() {
                                app.exit_cleanly();
                            }
                        }
                        WindowEvent::Focused(focused) => {
                            if focused && app.is_hidden {
                                // Guard against stale WM_SETFOCUS from the close button click racing SW_HIDE
                                if let Some(ts) = app.hidden_since {
                                    if ts.elapsed() < Duration::from_millis(450) {
                                        force_hide_window(&app.window);
                                        app.is_focused = false;
                                        app.scheduler.update(|st| {
                                            st.hidden = true;
                                            st.focused = false;
                                        });
                                        return;
                                    }
                                }
                                app.hidden_since = None;
                                app.is_hidden = false;
                                app.is_focused = true;
                                app.in_game_mode = false;
                                app.scheduler.update(|st| {
                                    st.hidden = false;
                                    st.focused = true;
                                    st.hidden_defer = None;
                                });
                                // Keep tao's internal WindowFlags::VISIBLE in sync when shown externally
                                app.window.set_visible(true);
                                memory::apply_visible_state(
                                    &app.webview,
                                    app.cfg.tray_memory_mode,
                                    app.cfg.eco_qos_in_background,
                                );
                                app.sync_maximized_ui(true);
                                return;
                            }
                            app.is_focused = focused;
                            app.scheduler.update(|st| st.focused = focused);
                            if focused {
                                app.in_game_mode = false;
                                if app.cfg.eco_qos_in_background {
                                    memory::set_background_efficiency(false);
                                }
                                memory::restore_normal_memory_level(&app.webview);
                            }
                        }
                        WindowEvent::Resized(size) => {
                            if size.width == 0 || size.height == 0 || is_window_minimized(&app.window)
                            {
                                // Minimized to taskbar — offload EcoQoS + trim to worker (never block UI thread)
                                app.trigger_async_trim(
                                    app.cfg.eco_qos_in_background,
                                    false,
                                    false,
                                    false,
                                );
                            } else {
                                app.sync_maximized_ui(false);
                                if size.width >= 640
                                    && size.height >= 440
                                    && !is_window_maximized(&app.window)
                                    && app.window.fullscreen().is_none()
                                {
                                    let scale = app.window.scale_factor();
                                    app.cfg.window_width =
                                        (size.width as f64 / scale).round() as u32;
                                    app.cfg.window_height =
                                        (size.height as f64 / scale).round() as u32;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }

            Event::UserEvent(user_event) => match user_event {
                UserEvent::TrayEvent(ev) => {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        app.toggle_window();
                    }
                }

                UserEvent::MenuEvent(ev) => match ev.id.0.as_str() {
                    ID_TOGGLE => app.toggle_window(),
                    ID_GAME_MODE => app.enter_game_mode(),
                    ID_SETTINGS => app.open_or_toggle_settings(false),
                    ID_BRANCH_STABLE => app.switch_branch(DiscordBranch::Stable),
                    ID_BRANCH_PTB => app.switch_branch(DiscordBranch::Ptb),
                    ID_BRANCH_CANARY => app.switch_branch(DiscordBranch::Canary),
                    ID_TRIM_RAM => app.run_turbo_trim(),
                    ID_RELOAD => {
                        app.set_settings_open(false);
                        let _ = app.webview.load_url(app.cfg.branch.url());
                    }
                    ID_CLEAR_CACHE => app.restart_and_exit(&["--clear-cache"]),
                    ID_QUIT => app.exit_cleanly(),
                    _ => {}
                },

                UserEvent::OpenSettings => app.open_or_toggle_settings(true),
                UserEvent::TurboTrim => app.run_turbo_trim(),

                UserEvent::MainPageLoaded => {
                    app.set_settings_open(false);
                    app.last_title_meta.clear();
                    app.apply_live_ui(true);
                    app.sync_maximized_ui(true);
                    // Non-blocking RAM telemetry refresh (keep Working Set warm for instant first clicks!)
                    app.worker.request_ram_stats(false);
                }

                UserEvent::MainWinDrag => {
                    let _ = app.window.drag_window();
                }

                UserEvent::MainWinMinimize => {
                    minimize_window(&app.window);
                }

                UserEvent::MainWinMaximize => {
                    let _ = toggle_maximize_window(&app.window);
                    app.sync_maximized_ui(true);
                }

                UserEvent::MainWinFullscreen => {
                    if app.window.fullscreen().is_some() {
                        app.window.set_fullscreen(None);
                    } else {
                        app.window.set_visible(true);
                        app.window
                            .set_fullscreen(Some(Fullscreen::Borderless(None)));
                    }
                    app.sync_maximized_ui(true);
                }

                UserEvent::MainWinClose => {
                    if app.handle_close() {
                        app.exit_cleanly();
                    }
                }

                UserEvent::MainWinResize(dir) => {
                    let _ = app.window.drag_resize_window(dir);
                }

                UserEvent::MainWinAlwaysOnTop(enabled) => {
                    app.cfg.always_on_top = enabled;
                    if !app.is_hidden {
                        app.window.set_visible(true);
                    }
                    app.window.set_always_on_top(enabled);
                    let _ = app.cfg.save();
                }

                UserEvent::ProxyTestResult { ok, message } => {
                    if app.settings_open {
                        let payload = json!({
                            "type": "proxy_test",
                            "ok": ok,
                            "message": message,
                        });
                        app.send_to_settings(&payload);
                    }
                }

                UserEvent::AutoTrimTick => {
                    // Only auto-trim when hidden in tray or unfocused — never evict active Working Set!
                    if app.is_hidden || !app.is_focused {
                        app.worker.request_bg_auto_trim();
                    }
                }

                UserEvent::BgAutoTrimDone { before, after } => {
                    let ws = after.total_working_set_bytes;
                    app.last_ram_stats = Some(after.clone());
                    app.update_window_and_tray_ram(ws);
                    if app.settings_open && !app.is_hidden {
                        let payload = json!({
                            "type": "auto_trimmed",
                            "before": before,
                            "after": after,
                        });
                        app.send_to_settings(&payload);
                    }
                }

                UserEvent::ManualTrimDone {
                    before,
                    after,
                    notify_toast,
                    push_to_settings,
                } => {
                    let ws = after.total_working_set_bytes;
                    let freed_mb = (before
                        .total_working_set_bytes
                        .saturating_sub(ws) as f64)
                        / (1024.0 * 1024.0);
                    let now_mb = (ws as f64) / (1024.0 * 1024.0);
                    app.last_ram_stats = Some(after.clone());
                    app.update_window_and_tray_ram(ws);
                    if notify_toast && !app.is_hidden {
                        let msg = format!(
                            "✡ Очищено {:.1} МБ ОЗУ • Сейчас {:.1} МБ",
                            freed_mb, now_mb
                        );
                        let _ = app
                            .webview
                            .evaluate_script(&themes::build_toast_script(&msg));
                    }
                    if push_to_settings && app.settings_open && !app.is_hidden {
                        let payload = json!({
                            "type": "trimmed",
                            "before": before,
                            "after": after,
                        });
                        app.send_to_settings(&payload);
                    }
                }

                UserEvent::DeferredHiddenTick {
                    gen,
                    eco_qos,
                    should_trim,
                } => {
                    if app.is_hidden {
                        app.worker
                            .request_deferred_hidden(gen, eco_qos, should_trim);
                    }
                }

                UserEvent::TrimFollowupTick { restore_normal } => {
                    app.worker.request_trim_followup(restore_normal);
                }

                UserEvent::BlurTrimTick => {
                    if !app.settings_open && !app.is_focused && !app.is_hidden {
                        app.trigger_async_trim(
                            app.cfg.eco_qos_in_background,
                            false,
                            false,
                            false,
                        );
                    }
                }

                UserEvent::TitleRamTick => {
                    app.worker.request_ram_stats(false);
                }

                UserEvent::RamStatsReady {
                    mut stats,
                    push_to_settings,
                } => {
                    app.update_window_and_tray_ram(stats.total_working_set_bytes);
                    if push_to_settings && app.settings_open && !app.is_hidden {
                        let payload = json!({
                            "type": "stats",
                            "ram": &stats,
                        });
                        app.send_to_settings(&payload);
                    }
                    if stats.processes.is_empty() {
                        if let Some(ref prev) = app.last_ram_stats {
                            stats.processes = prev.processes.clone();
                        }
                    }
                    app.last_ram_stats = Some(stats);
                }

                UserEvent::CacheStatsReady(cache_stats) => {
                    if app.settings_open && !app.is_hidden {
                        let payload = json!({
                            "type": "stats",
                            "cache": cache_stats,
                        });
                        app.send_to_settings(&payload);
                    }
                }

                UserEvent::VerifyHidden => {
                    if app.is_hidden && is_hwnd_visible(&app.window) {
                        force_hide_window(&app.window);
                    }
                }

                UserEvent::UnreadPings(has_unread) => {
                    if let Some(ref mut t) = app.tray {
                        t.set_unread_pings(has_unread);
                    }
                }

                UserEvent::RestoreNormalMemory => {
                    if !app.is_hidden && app.is_focused {
                        memory::restore_normal_memory_level(&app.webview);
                    }
                }

                UserEvent::ShowFromSecondInstance => {
                    app.show_from_hidden();
                }

                UserEvent::SettingsIpc(raw) => {
                    let Ok(cmd) = serde_json::from_str::<SettingsCmd>(&raw) else {
                        return;
                    };
                    match cmd {
                        SettingsCmd::Init => {
                            themes::invalidate_external_themes_cache();
                            app.set_settings_open(true);
                            let payload = app.build_settings_init_payload();
                            app.send_to_settings(&payload);
                            app.worker.request_ram_stats(true);
                            app.worker.request_cache_stats(&app.webview_dir);
                        }
                        SettingsCmd::RefreshRamOnly => {
                            if app.settings_open && !app.is_hidden {
                                app.worker.request_ram_stats(true);
                            }
                        }
                        SettingsCmd::TrimRam => {
                            let visible = !app.is_hidden;
                            app.trigger_async_trim(false, false, true, visible);
                        }
                        SettingsCmd::EnterGameMode => app.enter_game_mode(),
                        SettingsCmd::WinClose => app.set_settings_open(false),
                        SettingsCmd::SwitchBranch { branch } => app.switch_branch(branch),
                        SettingsCmd::SetShowRamTitle { enabled } => {
                            app.cfg.show_ram_in_title = enabled;
                            app.scheduler.update(|st| st.show_ram_in_title = enabled);
                            let _ = app.cfg.save();
                            app.last_title_meta.clear();
                            if let Some(ws) = app
                                .last_ram_stats
                                .as_ref()
                                .map(|s| s.total_working_set_bytes)
                            {
                                app.update_window_and_tray_ram(ws);
                            }
                            app.worker.request_ram_stats(app.settings_open);
                        }
                        SettingsCmd::SetAutoTrim { seconds } => {
                            app.cfg.auto_trim_interval_sec = seconds;
                            app.scheduler.update(|st| st.auto_trim_sec = seconds);
                            let _ = app.cfg.save();
                        }
                        SettingsCmd::PreviewCss {
                            theme_id,
                            theme_style,
                            hide_nitro_upsells,
                            reduce_motion,
                            aggressive_dom_cleaner,
                            show_overlay_badge,
                            show_red_button,
                            custom_css,
                            features,
                        } => {
                            app.cfg.theme_id = theme_id;
                            app.cfg.theme_style = theme_style;
                            app.cfg.hide_nitro_upsells = hide_nitro_upsells;
                            app.cfg.reduce_motion = reduce_motion;
                            app.cfg.aggressive_dom_cleaner = aggressive_dom_cleaner;
                            app.cfg.show_overlay_badge = show_overlay_badge;
                            app.cfg.show_red_button = show_red_button;
                            app.cfg.custom_css = custom_css;
                            if let Some(f) = features {
                                app.cfg.features = f;
                            }
                            let _ = app.cfg.save();
                            app.apply_live_ui(false);
                        }
                        SettingsCmd::Save {
                            config: mut new_cfg,
                            restart,
                        } => {
                            // Preserve live titlebar toggles, pinned DMs & window size
                            new_cfg.window_width = app.cfg.window_width;
                            new_cfg.window_height = app.cfg.window_height;
                            new_cfg.always_on_top = app.cfg.always_on_top;
                            new_cfg.pinned_dms = app.cfg.pinned_dms.clone();

                            let need_restart = app.startup_cfg.requires_restart(&new_cfg);
                            let branch_changed = app.cfg.branch != new_cfg.branch;

                            let autostart_err =
                                autostart::set_enabled(new_cfg.autostart, new_cfg.start_minimized)
                                    .err();
                            if autostart_err.is_some() {
                                new_cfg.autostart = autostart::is_enabled();
                            }
                            let save_err = new_cfg.save().err();

                            let combined_err = match (save_err.as_ref(), autostart_err.as_ref()) {
                                (Some(a), Some(b)) => Some(format!("{a}; {b}")),
                                (Some(a), None) => Some(a.clone()),
                                (None, Some(b)) => Some(b.clone()),
                                (None, None) => None,
                            };

                            if save_err.is_none() {
                                app.cfg = new_cfg;
                                app.scheduler.update(|st| {
                                    st.auto_trim_sec = app.cfg.auto_trim_interval_sec;
                                    st.trim_on_blur = app.cfg.trim_on_blur;
                                    st.show_ram_in_title = app.cfg.show_ram_in_title;
                                });
                                app.current_effective_args = app.cfg.build_browser_args();
                                themes::invalidate_external_themes_cache();
                                app.apply_live_ui(false);

                                if branch_changed {
                                    if let Some(ref t) = app.tray {
                                        t.set_branch(app.cfg.branch);
                                    }
                                    if !restart {
                                        app.set_settings_open(false);
                                        let _ = app.webview.load_url(app.cfg.branch.url());
                                    }
                                }

                                app.last_title_meta.clear();
                                if let Some(ws) = app
                                    .last_ram_stats
                                    .as_ref()
                                    .map(|s| s.total_working_set_bytes)
                                {
                                    app.update_window_and_tray_ram(ws);
                                }
                                app.worker.request_ram_stats(app.settings_open);

                                if restart && combined_err.is_none() {
                                    app.restart_and_exit(&[]);
                                }
                            }

                            if app.settings_open {
                                let payload = json!({
                                    "type": "saved",
                                    "error": combined_err,
                                    "effective_args": &app.current_effective_args,
                                    "restart_recommended": need_restart,
                                });
                                app.send_to_settings(&payload);
                            }
                        }
                        SettingsCmd::ClearCache { full_reset } => {
                            let flag = if full_reset {
                                "--reset-profile"
                            } else {
                                "--clear-cache"
                            };
                            app.restart_and_exit(&[flag]);
                        }
                        SettingsCmd::OpenThemesDir => {
                            themes::invalidate_external_themes_cache();
                            open_folder_in_explorer(&AppConfig::themes_dir());
                        }
                        SettingsCmd::OpenDataDir => {
                            open_folder_in_explorer(&app.webview_dir);
                        }
                        SettingsCmd::OpenParticlesDir => {
                            particles::ensure_default_textures();
                            particles::invalidate_texture_names_cache();
                            open_folder_in_explorer(&particles::particles_dir());
                        }
                        SettingsCmd::ReloadParticles => {
                            particles::invalidate_texture_names_cache();
                            let files = if app.cfg.show_red_button || app.particles_loaded {
                                let (urls_json, files) = particles::load_textures_json();
                                app.particle_urls_json = urls_json;
                                app.particles_loaded = true;
                                let script = format!(
                                    "if (window.__rustcordSetParticles) window.__rustcordSetParticles({});",
                                    app.particle_urls_json
                                );
                                let _ = app.webview.evaluate_script(&script);
                                files
                            } else {
                                particles::list_texture_names()
                            };
                            if app.settings_open {
                                let payload = json!({
                                    "type": "particles_reloaded",
                                    "particles_dir": particles::particles_dir().display().to_string(),
                                    "particle_files": files,
                                });
                                app.send_to_settings(&payload);
                            }
                        }
                        SettingsCmd::TestRedButton => {
                            if !app.particles_loaded {
                                let (urls_json, _) = particles::load_textures_json();
                                app.particle_urls_json = urls_json;
                                app.particles_loaded = true;
                                let load_script = format!(
                                    "if (window.__rustcordSetParticles) window.__rustcordSetParticles({});",
                                    app.particle_urls_json
                                );
                                let _ = app.webview.evaluate_script(&load_script);
                            }
                            let _ = app.webview.evaluate_script(
                                "if (window.__rustcordBurstSparks) window.__rustcordBurstSparks();",
                            );
                        }
                        SettingsCmd::TestProxy { proxy: proxy_cfg } => {
                            spawn_proxy_test(proxy_cfg, app.proxy.clone());
                        }
                        SettingsCmd::SavePinnedDms { pinned_dms } => {
                            app.cfg.pinned_dms = pinned_dms;
                            let _ = app.cfg.save();
                        }
                    }
                }
            },

            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_http_url_validation() {
        assert!(is_valid_http_url("https://www.youtube.com/watch?v=abc&t=42"));
        assert!(is_valid_http_url("http://localhost:8080/test"));
        assert!(is_valid_http_url("HTTPS://EXAMPLE.COM/path"));
        assert!(!is_valid_http_url(""));
        assert!(!is_valid_http_url("javascript:alert(1)"));
        assert!(!is_valid_http_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_valid_http_url("ms-msdt:/id"));
        assert!(!is_valid_http_url("https://example.com/\r\nInjected"));
    }

    #[test]
    fn test_discord_origin_checks() {
        assert!(is_trusted_discord_origin("https://discord.com/app"));
        assert!(is_trusted_discord_origin("https://discord.com"));
        assert!(is_trusted_discord_origin("https://ptb.discord.com/channels/@me"));
        assert!(is_trusted_discord_origin("https://canary.discord.com/?foo=1"));
        assert!(is_trusted_discord_origin("https://discordapp.com/invite/abc"));

        assert!(!is_trusted_discord_origin("https://discord.com.evil.com/app"));
        assert!(!is_trusted_discord_origin("http://discord.com/app"));
        assert!(!is_trusted_discord_origin("about:blank"));
        assert!(!is_trusted_discord_origin("https://evil.example/"));

        assert!(is_discord_internal_url("about:blank"));
        assert!(is_discord_internal_url("https://discord.com/channels/@me"));
        assert!(!is_discord_internal_url("https://discord.com.evil.com/"));

        assert!(is_trusted_ipc_origin("https://discord.com/channels/@me"));
        assert!(is_trusted_ipc_origin("chrome-error://chromewebdata/"));
        assert!(!is_trusted_ipc_origin("about:blank"));
        assert!(!is_trusted_ipc_origin("https://evil.example/"));
    }

    #[test]
    fn test_parse_cli_args_and_resize_dir() {
        let cli = parse_cli_args_from([
            "--minimized",
            "--clear-cache",
            "--wait-pid",
            "4242",
            "--unknown",
        ]);
        assert!(cli.minimized);
        assert!(cli.clear_cache);
        assert!(!cli.reset_profile);
        assert_eq!(cli.wait_pid, Some(4242));

        assert!(matches!(
            parse_resize_dir("SouthEast"),
            Some(ResizeDirection::SouthEast)
        ));
        assert!(parse_resize_dir("Invalid").is_none());

        let (sw, sh) = sanitize_startup_window_size(100, 100);
        assert_eq!((sw, sh), (720, 500));
        let (nw, nh) = sanitize_startup_window_size(1240, 800);
        assert_eq!((nw, nh), (1240, 800));
    }
}
