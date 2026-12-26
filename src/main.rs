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
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon as WindowIcon, ResizeDirection, Window, WindowBuilder};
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
    VerifyHidden,
    UnreadPings(bool),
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

fn parse_cli_args() -> CliArgs {
    let mut out = CliArgs::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--minimized" => out.minimized = true,
            "--clear-cache" => out.clear_cache = true,
            "--reset-profile" => out.reset_profile = true,
            "--wait-pid" => {
                if let Some(pid_str) = args.next() {
                    out.wait_pid = pid_str.parse::<u32>().ok();
                }
            }
            _ => {}
        }
    }
    out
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
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl SingleInstanceGuard {
    fn acquire() -> Option<Self> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name: Vec<u16> = OsStr::new("Local\\Rustcord_SingleInstance_Mutex_v1")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
            if handle.is_null() {
                return Some(Self(std::ptr::null_mut()));
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                windows_sys::Win32::Foundation::CloseHandle(handle);
                focus_existing_window();
                return None;
            }
            Some(Self(handle))
        }
    }

    fn release(mut self) {
        unsafe {
            if !self.0.is_null() {
                windows_sys::Win32::System::Threading::ReleaseMutex(self.0);
                windows_sys::Win32::Foundation::CloseHandle(self.0);
                self.0 = std::ptr::null_mut();
            }
        }
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
                self.0 = std::ptr::null_mut();
            }
        }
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
    fn release(self) {}
}

fn open_in_external_browser(url: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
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

fn is_discord_internal_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://discord.com/")
        || lower.starts_with("https://ptb.discord.com/")
        || lower.starts_with("https://canary.discord.com/")
        || lower.starts_with("https://discordapp.com/")
        || lower == "about:blank"
}

fn make_window_icon() -> Option<WindowIcon> {
    let (rgba, w, h) = icon::generate_icon_rgba_sized(64);
    WindowIcon::from_rgba(rgba, w, h).ok()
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
fn apply_windows_rounded_corners(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    };
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    let pref: i32 = DWMWCP_ROUND;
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
fn apply_windows_rounded_corners(_window: &Window) {}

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
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_RESTORE, SW_SHOW};
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    window.set_visible(true);
    unsafe {
        if IsIconic(hwnd) != 0 {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
    }
    window.set_focus();
}

#[cfg(not(windows))]
fn force_show_window(window: &Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

fn exit_cleanly(
    cfg: &AppConfig,
    main_window: &Window,
    app_tray: &mut Option<AppTray>,
    guard: &mut Option<SingleInstanceGuard>,
) -> ! {
    let _ = cfg.save();
    force_hide_window(main_window);
    // Drop tray icon explicitly before process exit so Windows removes it immediately
    *app_tray = None;
    if let Some(g) = guard.take() {
        g.release();
    }
    std::process::exit(0);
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

static RAM_STATS_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static CACHE_STATS_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static BG_TRIM_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

fn spawn_ram_stats(proxy: &EventLoopProxy<UserEvent>, push_to_settings: bool) {
    if RAM_STATS_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let p = proxy.clone();
    std::thread::spawn(move || {
        let stats = memory::get_memory_stats();
        RAM_STATS_IN_FLIGHT.store(false, Ordering::Release);
        let _ = p.send_event(UserEvent::RamStatsReady {
            stats,
            push_to_settings,
        });
    });
}

fn spawn_cache_stats(proxy: &EventLoopProxy<UserEvent>, webview_dir: &std::path::Path) {
    if CACHE_STATS_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let p = proxy.clone();
    let dir = webview_dir.to_path_buf();
    std::thread::spawn(move || {
        let stats = cache::get_cache_stats(&dir);
        CACHE_STATS_IN_FLIGHT.store(false, Ordering::Release);
        let _ = p.send_event(UserEvent::CacheStatsReady(stats));
    });
}

fn build_settings_init_payload(
    cfg: &AppConfig,
    startup_cfg: &AppConfig,
    effective_args: &str,
    last_ram: Option<&memory::MemoryStats>,
) -> serde_json::Value {
    let files = particles::list_texture_names();
    json!({
        "type": "init",
        "config": cfg,
        "startup_config": startup_cfg,
        "themes": themes::builtin_themes(),
        "ram": last_ram,
        "cache": serde_json::Value::Null,
        "autostart_actual": cfg.autostart,
        "effective_args": effective_args,
        "themes_dir": AppConfig::themes_dir().display().to_string(),
        "particles_dir": particles::particles_dir().display().to_string(),
        "particle_files": files,
    })
}

fn send_to_settings(main_webview: &WebView, payload: &serde_json::Value) {
    if let Some(script) = settings_ui::build_settings_message_script(payload) {
        let _ = main_webview.evaluate_script(&script);
    }
}

fn close_settings_overlay(main_webview: &WebView, settings_open: &mut bool) {
    if *settings_open {
        *settings_open = false;
        let _ = main_webview.evaluate_script(&settings_ui::build_close_settings_script(false));
    }
}

#[allow(clippy::too_many_arguments)]
fn update_window_and_tray_ram(
    window: &Window,
    webview: &WebView,
    tray: Option<&AppTray>,
    cfg: &AppConfig,
    ram_bytes: u64,
    game_mode: bool,
    is_hidden: bool,
    last_meta: &mut String,
) {
    let mb = (ram_bytes as f64) / (1024.0 * 1024.0);
    if let Some(t) = tray {
        t.set_tooltip_with_ram(cfg.branch, Some(mb), game_mode);
    }
    // Never touch window title or run JS in WebView2 while hidden in tray / Game Mode / Hibernate
    if is_hidden {
        return;
    }
    let meta = if cfg.show_ram_in_title {
        format!("• {} • {:.0} МБ ОЗУ", cfg.branch.label(), mb)
    } else {
        format!("• {}", cfg.branch.label())
    };
    if meta == *last_meta {
        return;
    }
    *last_meta = meta.clone();

    if cfg.show_ram_in_title {
        window.set_title(&format!(
            "Rustcord • {} • {:.0} МБ ОЗУ",
            cfg.branch.label(),
            mb
        ));
    } else {
        window.set_title(MAIN_WINDOW_TITLE);
    }
    let _ = webview.evaluate_script(&themes::build_title_meta_script(&meta));
}

fn spawn_proxy_test(proxy_cfg: config::ProxyConfig, event_proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        use std::net::{TcpStream, ToSocketAddrs};

        let target = match proxy_cfg.proxy_type {
            config::ProxyType::Custom => {
                let mut rule = proxy_cfg.custom_rule.trim().to_string();
                for pfx in ["socks5://", "socks4://", "http://", "https://"] {
                    if rule.to_ascii_lowercase().starts_with(pfx) {
                        rule = rule[pfx.len()..].to_string();
                        break;
                    }
                }
                if let Some((before, _)) = rule.split_once('/') {
                    rule = before.to_string();
                }
                if let Some((h, p)) = rule.rsplit_once(':') {
                    p.trim().parse::<u16>().ok().map(|port| (h.trim().to_string(), port))
                } else {
                    None
                }
            }
            _ => proxy_cfg.normalized_host_port(),
        };

        let Some((host, port)) = target else {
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
    let mut particles_loaded = cfg.show_red_button;
    let mut particle_urls_json = if cfg.show_red_button {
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

    let proxy_tray = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |ev| {
        let _ = proxy_tray.send_event(UserEvent::TrayEvent(ev));
    }));
    let proxy_menu = proxy.clone();
    MenuEvent::set_event_handler(Some(move |ev| {
        let _ = proxy_menu.send_event(UserEvent::MenuEvent(ev));
    }));

    let mut app_tray = AppTray::new(cfg.branch).ok();

    let main_window = WindowBuilder::new()
        .with_title(MAIN_WINDOW_TITLE)
        .with_decorations(false)
        .with_resizable(true)
        .with_always_on_top(cfg.always_on_top)
        .with_inner_size(LogicalSize::new(
            cfg.window_width.max(720) as f64,
            cfg.window_height.max(500) as f64,
        ))
        .with_min_inner_size(LogicalSize::new(640.0, 440.0))
        .with_visible(!start_hidden)
        .with_window_icon(make_window_icon())
        .build(&event_loop)
        .expect("Failed to create main Rustcord window");
    apply_windows_rounded_corners(&main_window);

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
                "win_drag" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinDrag);
                }
                "win_minimize" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinMinimize);
                }
                "win_maximize" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinMaximize);
                }
                "win_close" => {
                    let _ = proxy_ipc.send_event(UserEvent::MainWinClose);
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
                    if let Some(dir_str) = other.strip_prefix("win_resize:") {
                        if let Some(dir) = parse_resize_dir(dir_str) {
                            let _ = proxy_ipc.send_event(UserEvent::MainWinResize(dir));
                        }
                    } else if let Some(url) = other.strip_prefix("open_url:") {
                        if url.starts_with("https://") || url.starts_with("http://") {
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
                open_in_external_browser(&url);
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

    memory::apply_startup_memory_policy(&main_webview, cfg.ram_preset);

    let is_hidden = Arc::new(AtomicBool::new(start_hidden));
    let is_focused = Arc::new(AtomicBool::new(!start_hidden));
    let in_game_mode = Arc::new(AtomicBool::new(false));
    let trim_on_blur = Arc::new(AtomicBool::new(cfg.trim_on_blur));
    let show_ram_title_flag = Arc::new(AtomicBool::new(cfg.show_ram_in_title));
    let auto_trim_secs = Arc::new(AtomicU64::new(cfg.auto_trim_interval_sec));

    if start_hidden {
        memory::apply_hidden_state(&main_webview, cfg.tray_memory_mode, cfg.eco_qos_in_background);
    }

    // Single lightweight background scheduler for:
    // 1. Live titlebar/tray RAM telemetry (3s visible with title RAM, 10s visible without, 15s tray-only when hidden)
    // 2. Blur-idle trim (10s after losing window focus)
    // 3. Periodic working-set auto-trim
    {
        let proxy_bg = proxy.clone();
        let hidden_flag = Arc::clone(&is_hidden);
        let focused_flag = Arc::clone(&is_focused);
        let blur_enabled = Arc::clone(&trim_on_blur);
        let title_ram_enabled = Arc::clone(&show_ram_title_flag);
        let interval_atomic = Arc::clone(&auto_trim_secs);

        std::thread::spawn(move || {
            let mut last_trim = Instant::now();
            let mut last_title_tick = Instant::now();
            let mut blur_since: Option<Instant> = None;
            let mut blur_trimmed = false;

            loop {
                std::thread::sleep(Duration::from_secs(1));

                let hidden = hidden_flag.load(Ordering::Relaxed);
                let focused = focused_flag.load(Ordering::Relaxed);

                // Avoid waking WebView2 in tray: when hidden, refresh only tray tooltip every 15s
                let title_interval_sec = if hidden {
                    15
                } else if title_ram_enabled.load(Ordering::Relaxed) {
                    3
                } else {
                    10
                };
                if last_title_tick.elapsed() >= Duration::from_secs(title_interval_sec) {
                    last_title_tick = Instant::now();
                    let _ = proxy_bg.send_event(UserEvent::TitleRamTick);
                }

                // Auto-trim after 10s unfocused (e.g. user alt-tabbed to a game)
                if !hidden && !focused && blur_enabled.load(Ordering::Relaxed) {
                    let started = blur_since.get_or_insert_with(Instant::now);
                    if !blur_trimmed && started.elapsed() >= Duration::from_secs(10) {
                        blur_trimmed = true;
                        let _ = proxy_bg.send_event(UserEvent::BlurTrimTick);
                    }
                } else {
                    blur_since = None;
                    blur_trimmed = false;
                }

                // Periodic working-set auto-trim (works both when visible AND when hidden in tray)
                let interval = interval_atomic.load(Ordering::Relaxed);
                if interval > 0 && last_trim.elapsed() >= Duration::from_secs(interval) {
                    last_trim = Instant::now();
                    let _ = proxy_bg.send_event(UserEvent::AutoTrimTick);
                }
            }
        });
    }

    let mut settings_open = false;
    let mut last_title_meta = String::new();
    let mut last_ram_stats: Option<memory::MemoryStats> = None;
    let mut hidden_since: Option<Instant> = if start_hidden { Some(Instant::now()) } else { None };
    let startup_cfg = cfg.clone();
    let mut current_effective_args = effective_args;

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
                            if handle_main_window_close(
                                &main_window,
                                &main_webview,
                                &mut settings_open,
                                &cfg,
                                &is_hidden,
                                &is_focused,
                                &in_game_mode,
                                &mut hidden_since,
                                &proxy,
                                app_tray.as_ref(),
                            ) {
                                exit_cleanly(
                                    &cfg,
                                    &main_window,
                                    &mut app_tray,
                                    &mut instance_guard,
                                );
                            }
                        }
                        WindowEvent::Focused(focused) => {
                            if focused && is_hidden.load(Ordering::Relaxed) {
                                // Guard against stale WM_SETFOCUS from the close button click racing SW_HIDE
                                if let Some(ts) = hidden_since {
                                    if ts.elapsed() < Duration::from_millis(450) {
                                        force_hide_window(&main_window);
                                        is_focused.store(false, Ordering::Relaxed);
                                        return;
                                    }
                                }
                                hidden_since = None;
                                is_hidden.store(false, Ordering::Relaxed);
                                is_focused.store(true, Ordering::Relaxed);
                                in_game_mode.store(false, Ordering::Relaxed);
                                memory::apply_visible_state(
                                    &main_webview,
                                    cfg.tray_memory_mode,
                                    cfg.ram_preset,
                                    cfg.eco_qos_in_background,
                                );
                                return;
                            }
                            is_focused.store(focused, Ordering::Relaxed);
                            if focused {
                                in_game_mode.store(false, Ordering::Relaxed);
                                if cfg.eco_qos_in_background {
                                    memory::set_background_efficiency(false);
                                }
                                memory::restore_normal_memory_level(
                                    &main_webview,
                                    cfg.ram_preset,
                                );
                            }
                        }
                        WindowEvent::Resized(size) => {
                            if size.width == 0 || size.height == 0 {
                                // Minimized to taskbar — immediately trim RAM & enable EcoQoS
                                if cfg.eco_qos_in_background {
                                    memory::set_background_efficiency(true);
                                }
                                let _ = memory::trim_webview_now(&main_webview, cfg.ram_preset);
                            } else if size.width >= 640 && size.height >= 440 {
                                let scale = main_window.scale_factor();
                                cfg.window_width = (size.width as f64 / scale).round() as u32;
                                cfg.window_height = (size.height as f64 / scale).round() as u32;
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
                        toggle_main_window(
                            &main_window,
                            &main_webview,
                            &mut settings_open,
                            &cfg,
                            &is_hidden,
                            &is_focused,
                            &in_game_mode,
                            &mut hidden_since,
                            &proxy,
                            app_tray.as_ref(),
                            &mut last_title_meta,
                        );
                    }
                }

                UserEvent::MenuEvent(ev) => {
                    let id = ev.id.0.as_str();
                    match id {
                        ID_TOGGLE => {
                            toggle_main_window(
                                &main_window,
                                &main_webview,
                                &mut settings_open,
                                &cfg,
                                &is_hidden,
                                &is_focused,
                                &in_game_mode,
                                &mut hidden_since,
                                &proxy,
                                app_tray.as_ref(),
                                &mut last_title_meta,
                            );
                        }
                        ID_GAME_MODE => {
                            enter_game_mode(
                                &main_window,
                                &main_webview,
                                &mut settings_open,
                                &cfg,
                                &is_hidden,
                                &is_focused,
                                &in_game_mode,
                                &mut hidden_since,
                                &proxy,
                                app_tray.as_ref(),
                            );
                        }
                        ID_SETTINGS => {
                            open_or_toggle_settings(
                                &main_window,
                                &main_webview,
                                &cfg,
                                &startup_cfg,
                                &webview_dir,
                                &current_effective_args,
                                last_ram_stats.as_ref(),
                                &proxy,
                                &is_hidden,
                                &is_focused,
                                &in_game_mode,
                                &mut hidden_since,
                                &mut settings_open,
                                false,
                            );
                        }
                        ID_BRANCH_STABLE => {
                            switch_branch(
                                DiscordBranch::Stable,
                                &mut cfg,
                                &main_window,
                                &main_webview,
                                app_tray.as_ref(),
                                &mut settings_open,
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                        }
                        ID_BRANCH_PTB => {
                            switch_branch(
                                DiscordBranch::Ptb,
                                &mut cfg,
                                &main_window,
                                &main_webview,
                                app_tray.as_ref(),
                                &mut settings_open,
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                        }
                        ID_BRANCH_CANARY => {
                            switch_branch(
                                DiscordBranch::Canary,
                                &mut cfg,
                                &main_window,
                                &main_webview,
                                app_tray.as_ref(),
                                &mut settings_open,
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                        }
                        ID_TRIM_RAM => {
                            run_turbo_trim(
                                &main_window,
                                &main_webview,
                                &cfg,
                                app_tray.as_ref(),
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                        }
                        ID_RELOAD => {
                            settings_open = false;
                            let _ = main_webview.load_url(cfg.branch.url());
                        }
                        ID_CLEAR_CACHE => {
                            let _ = cfg.save();
                            spawn_restart(&["--clear-cache"], &mut instance_guard);
                            exit_cleanly(
                                &cfg,
                                &main_window,
                                &mut app_tray,
                                &mut instance_guard,
                            );
                        }
                        ID_QUIT => {
                            exit_cleanly(
                                &cfg,
                                &main_window,
                                &mut app_tray,
                                &mut instance_guard,
                            );
                        }
                        _ => {}
                    }
                }

                UserEvent::OpenSettings => {
                    open_or_toggle_settings(
                        &main_window,
                        &main_webview,
                        &cfg,
                        &startup_cfg,
                        &webview_dir,
                        &current_effective_args,
                        last_ram_stats.as_ref(),
                        &proxy,
                        &is_hidden,
                        &is_focused,
                        &in_game_mode,
                        &mut hidden_since,
                        &mut settings_open,
                        true,
                    );
                }

                UserEvent::TurboTrim => {
                    run_turbo_trim(
                        &main_window,
                        &main_webview,
                        &cfg,
                        app_tray.as_ref(),
                        is_hidden.load(Ordering::Relaxed),
                        &mut last_title_meta,
                    );
                }

                UserEvent::MainPageLoaded => {
                    settings_open = false;
                    last_title_meta.clear();
                    let css = themes::build_combined_css(&cfg);
                    let particles_arg = if particles_loaded {
                        Some(particle_urls_json.as_str())
                    } else {
                        None
                    };
                    let features_json =
                        serde_json::to_string(&cfg.features).unwrap_or_else(|_| "{}".to_string());
                    let script = themes::build_live_update_script(
                        &css,
                        cfg.aggressive_dom_cleaner,
                        cfg.show_overlay_badge,
                        cfg.show_red_button,
                        cfg.reduce_motion,
                        cfg.always_on_top,
                        particles_arg,
                        &features_json,
                    );
                    let _ = main_webview.evaluate_script(&script);
                    // Non-blocking RAM telemetry refresh (keep Working Set warm for instant first clicks!)
                    spawn_ram_stats(&proxy, false);
                }

                UserEvent::MainWinDrag => {
                    let _ = main_window.drag_window();
                }

                UserEvent::MainWinMinimize => {
                    main_window.set_minimized(true);
                }

                UserEvent::MainWinMaximize => {
                    main_window.set_maximized(!main_window.is_maximized());
                }

                UserEvent::MainWinClose => {
                    if handle_main_window_close(
                        &main_window,
                        &main_webview,
                        &mut settings_open,
                        &cfg,
                        &is_hidden,
                        &is_focused,
                        &in_game_mode,
                        &mut hidden_since,
                        &proxy,
                        app_tray.as_ref(),
                    ) {
                        exit_cleanly(
                            &cfg,
                            &main_window,
                            &mut app_tray,
                            &mut instance_guard,
                        );
                    }
                }

                UserEvent::MainWinResize(dir) => {
                    let _ = main_window.drag_resize_window(dir);
                }

                UserEvent::MainWinAlwaysOnTop(enabled) => {
                    cfg.always_on_top = enabled;
                    main_window.set_always_on_top(enabled);
                    let _ = cfg.save();
                }

                UserEvent::ProxyTestResult { ok, message } => {
                    if settings_open {
                        let payload = json!({
                            "type": "proxy_test",
                            "ok": ok,
                            "message": message,
                        });
                        send_to_settings(&main_webview, &payload);
                    }
                }

                UserEvent::AutoTrimTick => {
                    // Only auto-trim when hidden in tray or unfocused — never evict active Working Set!
                    let hidden = is_hidden.load(Ordering::Relaxed);
                    let focused = is_focused.load(Ordering::Relaxed);
                    if (hidden || !focused) && !BG_TRIM_IN_FLIGHT.swap(true, Ordering::AcqRel) {
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            let (before, after) = memory::trim_process_tree();
                            BG_TRIM_IN_FLIGHT.store(false, Ordering::Release);
                            let _ = p.send_event(UserEvent::BgAutoTrimDone { before, after });
                        });
                    }
                }

                UserEvent::BgAutoTrimDone { before, after } => {
                    let hidden = is_hidden.load(Ordering::Relaxed);
                    let ws = after.total_working_set_bytes;
                    last_ram_stats = Some(after.clone());
                    update_window_and_tray_ram(
                        &main_window,
                        &main_webview,
                        app_tray.as_ref(),
                        &cfg,
                        ws,
                        in_game_mode.load(Ordering::Relaxed),
                        hidden,
                        &mut last_title_meta,
                    );
                    if settings_open && !hidden {
                        let payload = json!({
                            "type": "auto_trimmed",
                            "before": before,
                            "after": after,
                        });
                        send_to_settings(&main_webview, &payload);
                    }
                }

                UserEvent::BlurTrimTick => {
                    if !settings_open
                        && !is_focused.load(Ordering::Relaxed)
                        && !is_hidden.load(Ordering::Relaxed)
                    {
                        if cfg.eco_qos_in_background {
                            memory::set_background_efficiency(true);
                        }
                        let (_, after) = memory::trim_webview_now(&main_webview, cfg.ram_preset);
                        update_window_and_tray_ram(
                            &main_window,
                            &main_webview,
                            app_tray.as_ref(),
                            &cfg,
                            after.total_working_set_bytes,
                            in_game_mode.load(Ordering::Relaxed),
                            false,
                            &mut last_title_meta,
                        );
                    }
                }

                UserEvent::TitleRamTick => {
                    spawn_ram_stats(&proxy, false);
                }

                UserEvent::RamStatsReady {
                    stats,
                    push_to_settings,
                } => {
                    let ws = stats.total_working_set_bytes;
                    let hidden = is_hidden.load(Ordering::Relaxed);
                    update_window_and_tray_ram(
                        &main_window,
                        &main_webview,
                        app_tray.as_ref(),
                        &cfg,
                        ws,
                        in_game_mode.load(Ordering::Relaxed),
                        hidden,
                        &mut last_title_meta,
                    );
                    if push_to_settings && settings_open && !hidden {
                        let payload = json!({
                            "type": "stats",
                            "ram": &stats,
                        });
                        send_to_settings(&main_webview, &payload);
                    }
                    last_ram_stats = Some(stats);
                }

                UserEvent::CacheStatsReady(cache_stats) => {
                    if settings_open && !is_hidden.load(Ordering::Relaxed) {
                        let payload = json!({
                            "type": "stats",
                            "cache": cache_stats,
                        });
                        send_to_settings(&main_webview, &payload);
                    }
                }

                UserEvent::VerifyHidden => {
                    if is_hidden.load(Ordering::Relaxed) && is_hwnd_visible(&main_window) {
                        force_hide_window(&main_window);
                    }
                }

                UserEvent::UnreadPings(has_unread) => {
                    if let Some(ref mut t) = app_tray {
                        t.set_unread_pings(has_unread);
                    }
                }

                UserEvent::SettingsIpc(raw) => {
                    let Ok(cmd) = serde_json::from_str::<SettingsCmd>(&raw) else {
                        return;
                    };
                    match cmd {
                        SettingsCmd::Init => {
                            settings_open = true;
                            let payload = build_settings_init_payload(
                                &cfg,
                                &startup_cfg,
                                &current_effective_args,
                                last_ram_stats.as_ref(),
                            );
                            send_to_settings(&main_webview, &payload);
                            spawn_ram_stats(&proxy, true);
                            spawn_cache_stats(&proxy, &webview_dir);
                        }
                        SettingsCmd::RefreshRamOnly => {
                            if settings_open && !is_hidden.load(Ordering::Relaxed) {
                                spawn_ram_stats(&proxy, true);
                            }
                        }
                        SettingsCmd::TrimRam => {
                            let (before, after) =
                                memory::trim_webview_now(&main_webview, cfg.ram_preset);
                            update_window_and_tray_ram(
                                &main_window,
                                &main_webview,
                                app_tray.as_ref(),
                                &cfg,
                                after.total_working_set_bytes,
                                in_game_mode.load(Ordering::Relaxed),
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                            if settings_open {
                                let payload = json!({
                                    "type": "trimmed",
                                    "before": before,
                                    "after": after,
                                });
                                send_to_settings(&main_webview, &payload);
                            }
                        }
                        SettingsCmd::EnterGameMode => {
                            enter_game_mode(
                                &main_window,
                                &main_webview,
                                &mut settings_open,
                                &cfg,
                                &is_hidden,
                                &is_focused,
                                &in_game_mode,
                                &mut hidden_since,
                                &proxy,
                                app_tray.as_ref(),
                            );
                        }
                        SettingsCmd::WinClose => {
                            settings_open = false;
                        }
                        SettingsCmd::SwitchBranch { branch } => {
                            switch_branch(
                                branch,
                                &mut cfg,
                                &main_window,
                                &main_webview,
                                app_tray.as_ref(),
                                &mut settings_open,
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                        }
                        SettingsCmd::SetShowRamTitle { enabled } => {
                            cfg.show_ram_in_title = enabled;
                            show_ram_title_flag.store(enabled, Ordering::Relaxed);
                            let _ = cfg.save();
                            last_title_meta.clear();
                            let stats = memory::get_memory_stats();
                            update_window_and_tray_ram(
                                &main_window,
                                &main_webview,
                                app_tray.as_ref(),
                                &cfg,
                                stats.total_working_set_bytes,
                                in_game_mode.load(Ordering::Relaxed),
                                is_hidden.load(Ordering::Relaxed),
                                &mut last_title_meta,
                            );
                        }
                        SettingsCmd::SetAutoTrim { seconds } => {
                            cfg.auto_trim_interval_sec = seconds;
                            auto_trim_secs.store(seconds, Ordering::Relaxed);
                            let _ = cfg.save();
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
                        } => {
                            cfg.theme_id = theme_id;
                            cfg.theme_style = theme_style;
                            cfg.hide_nitro_upsells = hide_nitro_upsells;
                            cfg.reduce_motion = reduce_motion;
                            cfg.aggressive_dom_cleaner = aggressive_dom_cleaner;
                            cfg.show_overlay_badge = show_overlay_badge;
                            cfg.show_red_button = show_red_button;
                            cfg.custom_css = custom_css;
                            let _ = cfg.save();

                            let particles_arg = sync_lazy_particles(
                                cfg.show_red_button,
                                &mut particles_loaded,
                                &mut particle_urls_json,
                            );
                            let css = themes::build_combined_css(&cfg);
                            let features_json = serde_json::to_string(&cfg.features)
                                .unwrap_or_else(|_| "{}".to_string());
                            let script = themes::build_live_update_script(
                                &css,
                                cfg.aggressive_dom_cleaner,
                                cfg.show_overlay_badge,
                                cfg.show_red_button,
                                cfg.reduce_motion,
                                cfg.always_on_top,
                                particles_arg,
                                &features_json,
                            );
                            let _ = main_webview.evaluate_script(&script);
                        }
                        SettingsCmd::Save {
                            config: mut new_cfg,
                            restart,
                        } => {
                            // Preserve live titlebar toggles, pinned DMs & window size
                            new_cfg.window_width = cfg.window_width;
                            new_cfg.window_height = cfg.window_height;
                            new_cfg.always_on_top = cfg.always_on_top;
                            new_cfg.pinned_dms = cfg.pinned_dms.clone();

                            let need_restart = startup_cfg.requires_restart(&new_cfg);
                            let branch_changed = cfg.branch != new_cfg.branch;

                            let autostart_err =
                                autostart::set_enabled(new_cfg.autostart, new_cfg.start_minimized)
                                    .err();
                            let save_err = new_cfg.save().err();

                            let combined_err = match (save_err, autostart_err) {
                                (Some(a), Some(b)) => Some(format!("{a}; {b}")),
                                (Some(a), None) => Some(a),
                                (None, Some(b)) => Some(b),
                                (None, None) => None,
                            };

                            if combined_err.is_none() {
                                cfg = new_cfg;
                                auto_trim_secs
                                    .store(cfg.auto_trim_interval_sec, Ordering::Relaxed);
                                trim_on_blur.store(cfg.trim_on_blur, Ordering::Relaxed);
                                show_ram_title_flag
                                    .store(cfg.show_ram_in_title, Ordering::Relaxed);
                                current_effective_args = cfg.build_browser_args();

                                let particles_arg = sync_lazy_particles(
                                    cfg.show_red_button,
                                    &mut particles_loaded,
                                    &mut particle_urls_json,
                                );
                                let css = themes::build_combined_css(&cfg);
                                let features_json = serde_json::to_string(&cfg.features)
                                    .unwrap_or_else(|_| "{}".to_string());
                                let script = themes::build_live_update_script(
                                    &css,
                                    cfg.aggressive_dom_cleaner,
                                    cfg.show_overlay_badge,
                                    cfg.show_red_button,
                                    cfg.reduce_motion,
                                    cfg.always_on_top,
                                    particles_arg,
                                    &features_json,
                                );
                                let _ = main_webview.evaluate_script(&script);

                                if branch_changed {
                                    if let Some(ref t) = app_tray {
                                        t.set_branch(cfg.branch);
                                    }
                                    if !restart {
                                        settings_open = false;
                                        let _ = main_webview.load_url(cfg.branch.url());
                                    }
                                }

                                last_title_meta.clear();
                                let stats = memory::get_memory_stats();
                                update_window_and_tray_ram(
                                    &main_window,
                                    &main_webview,
                                    app_tray.as_ref(),
                                    &cfg,
                                    stats.total_working_set_bytes,
                                    in_game_mode.load(Ordering::Relaxed),
                                    is_hidden.load(Ordering::Relaxed),
                                    &mut last_title_meta,
                                );

                                if restart {
                                    spawn_restart(&[], &mut instance_guard);
                                    exit_cleanly(
                                        &cfg,
                                        &main_window,
                                        &mut app_tray,
                                        &mut instance_guard,
                                    );
                                }
                            }

                            if settings_open {
                                let payload = json!({
                                    "type": "saved",
                                    "error": combined_err,
                                    "effective_args": current_effective_args,
                                    "restart_recommended": need_restart,
                                });
                                send_to_settings(&main_webview, &payload);
                            }
                        }
                        SettingsCmd::ClearCache { full_reset } => {
                            let _ = cfg.save();
                            let flag = if full_reset {
                                "--reset-profile"
                            } else {
                                "--clear-cache"
                            };
                            spawn_restart(&[flag], &mut instance_guard);
                            exit_cleanly(
                                &cfg,
                                &main_window,
                                &mut app_tray,
                                &mut instance_guard,
                            );
                        }
                        SettingsCmd::OpenThemesDir => {
                            open_folder_in_explorer(&AppConfig::themes_dir());
                        }
                        SettingsCmd::OpenDataDir => {
                            open_folder_in_explorer(&webview_dir);
                        }
                        SettingsCmd::OpenParticlesDir => {
                            particles::ensure_default_textures();
                            open_folder_in_explorer(&particles::particles_dir());
                        }
                        SettingsCmd::ReloadParticles => {
                            let files = if cfg.show_red_button || particles_loaded {
                                let (urls_json, files) = particles::load_textures_json();
                                particle_urls_json = urls_json;
                                particles_loaded = true;
                                let script = format!(
                                    "if (window.__rustcordSetParticles) window.__rustcordSetParticles({});",
                                    particle_urls_json
                                );
                                let _ = main_webview.evaluate_script(&script);
                                files
                            } else {
                                particles::list_texture_names()
                            };
                            if settings_open {
                                let payload = json!({
                                    "type": "particles_reloaded",
                                    "particles_dir": particles::particles_dir().display().to_string(),
                                    "particle_files": files,
                                });
                                send_to_settings(&main_webview, &payload);
                            }
                        }
                        SettingsCmd::TestRedButton => {
                            if !particles_loaded {
                                let (urls_json, _) = particles::load_textures_json();
                                particle_urls_json = urls_json;
                                particles_loaded = true;
                                let load_script = format!(
                                    "if (window.__rustcordSetParticles) window.__rustcordSetParticles({});",
                                    particle_urls_json
                                );
                                let _ = main_webview.evaluate_script(&load_script);
                            }
                            let _ = main_webview.evaluate_script(
                                "if (window.__rustcordBurstSparks) window.__rustcordBurstSparks();",
                            );
                        }
                        SettingsCmd::TestProxy { proxy: proxy_cfg } => {
                            spawn_proxy_test(proxy_cfg, proxy.clone());
                        }
                        SettingsCmd::SavePinnedDms { pinned_dms } => {
                            cfg.pinned_dms = pinned_dms;
                            let _ = cfg.save();
                        }
                    }
                }
            },

            _ => {}
        }
    });
}

fn sync_lazy_particles<'a>(
    show_red_button: bool,
    particles_loaded: &mut bool,
    particle_urls_json: &'a mut String,
) -> Option<&'a str> {
    if show_red_button && !*particles_loaded {
        let (urls_json, _) = particles::load_textures_json();
        *particle_urls_json = urls_json;
        *particles_loaded = true;
        Some(particle_urls_json.as_str())
    } else if !show_red_button && *particles_loaded {
        *particle_urls_json = "[]".to_string();
        *particles_loaded = false;
        Some(particle_urls_json.as_str())
    } else {
        None
    }
}

fn run_turbo_trim(
    window: &Window,
    webview: &WebView,
    cfg: &AppConfig,
    tray: Option<&AppTray>,
    is_hidden: bool,
    last_meta: &mut String,
) {
    let (before, after) = memory::trim_webview_now(webview, cfg.ram_preset);
    let freed_mb = (before
        .total_working_set_bytes
        .saturating_sub(after.total_working_set_bytes) as f64)
        / (1024.0 * 1024.0);
    let now_mb = (after.total_working_set_bytes as f64) / (1024.0 * 1024.0);
    update_window_and_tray_ram(
        window,
        webview,
        tray,
        cfg,
        after.total_working_set_bytes,
        false,
        is_hidden,
        last_meta,
    );
    if !is_hidden {
        let msg = format!(
            "✡ Очищено {:.1} МБ ОЗУ • Сейчас {:.1} МБ",
            freed_mb, now_mb
        );
        let _ = webview.evaluate_script(&themes::build_toast_script(&msg));
    }
}

/// Unified, race-free hide-to-tray routine:
/// 1. Runs JS cleanup BEFORE hiding WebView2
/// 2. Synchronously hides the parent Win32 HWND (ShowWindow + SetWindowPos)
/// 3. Hides WebView2 and schedules background EcoQoS/trim (never blocking the Win32 message pump)
/// 4. Schedules a 60ms + 220ms visibility watchdog to guarantee zero stuck white rectangles.
#[allow(clippy::too_many_arguments)]
fn hide_main_window_to_tray(
    window: &Window,
    webview: &WebView,
    settings_open: &mut bool,
    cfg: &AppConfig,
    mode: config::TrayMemoryMode,
    eco_qos: bool,
    game_mode: bool,
    is_hidden: &Arc<AtomicBool>,
    is_focused: &Arc<AtomicBool>,
    in_game_mode: &Arc<AtomicBool>,
    hidden_since: &mut Option<Instant>,
    proxy: &EventLoopProxy<UserEvent>,
    tray: Option<&AppTray>,
) {
    close_settings_overlay(webview, settings_open);
    if mode != config::TrayMemoryMode::KeepActive {
        let _ = webview.evaluate_script(
            "if (window.__rustcordOptimizeRam) window.__rustcordOptimizeRam(true);",
        );
    }

    *hidden_since = Some(Instant::now());
    is_hidden.store(true, Ordering::Relaxed);
    is_focused.store(false, Ordering::Relaxed);
    in_game_mode.store(game_mode, Ordering::Relaxed);

    force_hide_window(window);
    memory::apply_hidden_state(webview, mode, eco_qos);

    if let Some(t) = tray {
        t.set_tooltip_with_ram(cfg.branch, None, game_mode);
    }

    // Watchdog: verify HWND actually stayed hidden after any queued click/focus messages drain
    let p = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        let _ = p.send_event(UserEvent::VerifyHidden);
        std::thread::sleep(Duration::from_millis(160));
        let _ = p.send_event(UserEvent::VerifyHidden);
    });
}

/// Returns `true` if the application should exit completely.
#[allow(clippy::too_many_arguments)]
fn handle_main_window_close(
    window: &Window,
    webview: &WebView,
    settings_open: &mut bool,
    cfg: &AppConfig,
    is_hidden: &Arc<AtomicBool>,
    is_focused: &Arc<AtomicBool>,
    in_game_mode: &Arc<AtomicBool>,
    hidden_since: &mut Option<Instant>,
    proxy: &EventLoopProxy<UserEvent>,
    tray: Option<&AppTray>,
) -> bool {
    if cfg.auto_game_mode_on_close && tray.is_some() {
        enter_game_mode(
            window,
            webview,
            settings_open,
            cfg,
            is_hidden,
            is_focused,
            in_game_mode,
            hidden_since,
            proxy,
            tray,
        );
        false
    } else if cfg.minimize_to_tray && tray.is_some() {
        hide_main_window_to_tray(
            window,
            webview,
            settings_open,
            cfg,
            cfg.tray_memory_mode,
            cfg.eco_qos_in_background,
            false,
            is_hidden,
            is_focused,
            in_game_mode,
            hidden_since,
            proxy,
            tray,
        );
        false
    } else {
        let _ = cfg.save();
        true
    }
}

#[allow(clippy::too_many_arguments)]
fn enter_game_mode(
    window: &Window,
    webview: &WebView,
    settings_open: &mut bool,
    cfg: &AppConfig,
    is_hidden: &Arc<AtomicBool>,
    is_focused: &Arc<AtomicBool>,
    in_game_mode: &Arc<AtomicBool>,
    hidden_since: &mut Option<Instant>,
    proxy: &EventLoopProxy<UserEvent>,
    tray: Option<&AppTray>,
) {
    hide_main_window_to_tray(
        window,
        webview,
        settings_open,
        cfg,
        config::TrayMemoryMode::LowMemory,
        true,
        true,
        is_hidden,
        is_focused,
        in_game_mode,
        hidden_since,
        proxy,
        tray,
    );
}

#[allow(clippy::too_many_arguments)]
fn toggle_main_window(
    window: &Window,
    webview: &WebView,
    settings_open: &mut bool,
    cfg: &AppConfig,
    is_hidden: &Arc<AtomicBool>,
    is_focused: &Arc<AtomicBool>,
    in_game_mode: &Arc<AtomicBool>,
    hidden_since: &mut Option<Instant>,
    proxy: &EventLoopProxy<UserEvent>,
    tray: Option<&AppTray>,
    last_meta: &mut String,
) {
    let currently_hidden = is_hidden.load(Ordering::Relaxed);
    let currently_focused = is_focused.load(Ordering::Relaxed);
    if currently_hidden || !currently_focused {
        *hidden_since = None;
        in_game_mode.store(false, Ordering::Relaxed);
        is_hidden.store(false, Ordering::Relaxed);
        is_focused.store(true, Ordering::Relaxed);
        memory::apply_visible_state(
            webview,
            cfg.tray_memory_mode,
            cfg.ram_preset,
            cfg.eco_qos_in_background,
        );
        force_show_window(window);
        last_meta.clear();
        spawn_ram_stats(proxy, false);
    } else if cfg.auto_game_mode_on_close {
        enter_game_mode(
            window,
            webview,
            settings_open,
            cfg,
            is_hidden,
            is_focused,
            in_game_mode,
            hidden_since,
            proxy,
            tray,
        );
    } else {
        hide_main_window_to_tray(
            window,
            webview,
            settings_open,
            cfg,
            cfg.tray_memory_mode,
            cfg.eco_qos_in_background,
            false,
            is_hidden,
            is_focused,
            in_game_mode,
            hidden_since,
            proxy,
            tray,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn switch_branch(
    branch: DiscordBranch,
    cfg: &mut AppConfig,
    window: &Window,
    webview: &WebView,
    tray: Option<&AppTray>,
    settings_open: &mut bool,
    is_hidden: bool,
    last_meta: &mut String,
) {
    cfg.branch = branch;
    let _ = cfg.save();
    *settings_open = false;
    last_meta.clear();
    if let Some(t) = tray {
        t.set_branch(branch);
    }
    let stats = memory::get_memory_stats();
    update_window_and_tray_ram(
        window,
        webview,
        tray,
        cfg,
        stats.total_working_set_bytes,
        false,
        is_hidden,
        last_meta,
    );
    let _ = webview.load_url(branch.url());
}

#[allow(clippy::too_many_arguments)]
fn open_or_toggle_settings(
    main_window: &Window,
    main_webview: &WebView,
    cfg: &AppConfig,
    startup_cfg: &AppConfig,
    webview_dir: &std::path::Path,
    effective_args: &str,
    last_ram: Option<&memory::MemoryStats>,
    proxy: &EventLoopProxy<UserEvent>,
    is_hidden: &Arc<AtomicBool>,
    is_focused: &Arc<AtomicBool>,
    in_game_mode: &Arc<AtomicBool>,
    hidden_since: &mut Option<Instant>,
    settings_open: &mut bool,
    allow_toggle_close: bool,
) {
    let was_hidden = is_hidden.load(Ordering::Relaxed);
    if was_hidden {
        *hidden_since = None;
        in_game_mode.store(false, Ordering::Relaxed);
        is_hidden.store(false, Ordering::Relaxed);
        is_focused.store(true, Ordering::Relaxed);
        memory::apply_visible_state(
            main_webview,
            cfg.tray_memory_mode,
            cfg.ram_preset,
            cfg.eco_qos_in_background,
        );
        force_show_window(main_window);
    } else {
        main_window.set_minimized(false);
        main_window.set_focus();
    }

    if *settings_open && allow_toggle_close && !was_hidden {
        close_settings_overlay(main_webview, settings_open);
        return;
    }

    let payload = build_settings_init_payload(cfg, startup_cfg, effective_args, last_ram);
    let script = settings_ui::build_open_settings_script(&payload);
    let _ = main_webview.evaluate_script(&script);
    *settings_open = true;

    // Fetch fresh RAM & disk cache stats asynchronously without delaying modal open
    spawn_ram_stats(proxy, true);
    spawn_cache_stats(proxy, webview_dir);
}
