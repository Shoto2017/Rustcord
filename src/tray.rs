use crate::config::DiscordBranch;
use crate::icon;
use muda::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const ID_TOGGLE: &str = "toggle_window";
pub const ID_GAME_MODE: &str = "game_mode";
pub const ID_SETTINGS: &str = "open_settings";
pub const ID_BRANCH_STABLE: &str = "branch_stable";
pub const ID_BRANCH_PTB: &str = "branch_ptb";
pub const ID_BRANCH_CANARY: &str = "branch_canary";
pub const ID_TRIM_RAM: &str = "trim_ram";
pub const ID_RELOAD: &str = "reload_discord";
pub const ID_CLEAR_CACHE: &str = "clear_cache";
pub const ID_QUIT: &str = "quit";

pub struct AppTray {
    pub tray: TrayIcon,
    branch_stable: CheckMenuItem,
    branch_ptb: CheckMenuItem,
    branch_canary: CheckMenuItem,
    icon_normal: Icon,
    icon_unread: Icon,
    has_unread: bool,
}

impl AppTray {
    pub fn new(initial_branch: DiscordBranch, icon64_rgba: &[u8]) -> Result<Self, String> {
        let menu = Menu::new();

        let toggle_item = MenuItem::with_id(ID_TOGGLE, "Показать / Скрыть Discord", true, None);
        let game_mode_item = MenuItem::with_id(
            ID_GAME_MODE,
            "Игровой режим (Трей + EcoQoS + Trim)",
            true,
            None,
        );
        let settings_item = MenuItem::with_id(ID_SETTINGS, "Настройки Rustcord (F10)", true, None);

        let branch_stable = CheckMenuItem::with_id(
            ID_BRANCH_STABLE,
            "Stable (discord.com)",
            true,
            initial_branch == DiscordBranch::Stable,
            None,
        );
        let branch_ptb = CheckMenuItem::with_id(
            ID_BRANCH_PTB,
            "PTB (ptb.discord.com)",
            true,
            initial_branch == DiscordBranch::Ptb,
            None,
        );
        let branch_canary = CheckMenuItem::with_id(
            ID_BRANCH_CANARY,
            "Canary (canary.discord.com)",
            true,
            initial_branch == DiscordBranch::Canary,
            None,
        );

        let branch_submenu = Submenu::new("Ветка Discord", true);
        let _ = branch_submenu.append(&branch_stable);
        let _ = branch_submenu.append(&branch_ptb);
        let _ = branch_submenu.append(&branch_canary);

        let trim_item = MenuItem::with_id(ID_TRIM_RAM, "Очистить ОЗУ сейчас", true, None);
        let reload_item = MenuItem::with_id(ID_RELOAD, "Перезагрузить Discord", true, None);
        let clear_cache_item =
            MenuItem::with_id(ID_CLEAR_CACHE, "Очистить кэш и перезапустить", true, None);
        let quit_item = MenuItem::with_id(ID_QUIT, "Выход из Rustcord", true, None);

        let _ = menu.append(&toggle_item);
        let _ = menu.append(&game_mode_item);
        let _ = menu.append(&settings_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&branch_submenu);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&trim_item);
        let _ = menu.append(&reload_item);
        let _ = menu.append(&clear_cache_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let (rgba, width, height) = icon::downsample_half_rgba(icon64_rgba, 64);
        let mut rgba_unread = rgba.clone();
        icon::overlay_unread_dot(&mut rgba_unread, width);
        let icon_normal = Icon::from_rgba(rgba, width, height)
            .map_err(|e| format!("Failed to create tray icon: {e}"))?;
        let icon_unread = Icon::from_rgba(rgba_unread, width, height)
            .map_err(|e| format!("Failed to create unread tray icon: {e}"))?;

        let tooltip = format!("Rustcord • {} • Ultra-Low RAM", initial_branch.label());
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(tooltip)
            .with_icon(icon_normal.clone())
            .build()
            .map_err(|e| format!("Failed to build tray icon: {e}"))?;

        Ok(Self {
            tray,
            branch_stable,
            branch_ptb,
            branch_canary,
            icon_normal,
            icon_unread,
            has_unread: false,
        })
    }

    pub fn set_unread_pings(&mut self, unread: bool) {
        if self.has_unread == unread {
            return;
        }
        self.has_unread = unread;
        let icon = if unread {
            self.icon_unread.clone()
        } else {
            self.icon_normal.clone()
        };
        let _ = self.tray.set_icon(Some(icon));
    }

    pub fn set_branch(&self, branch: DiscordBranch) {
        self.branch_stable
            .set_checked(branch == DiscordBranch::Stable);
        self.branch_ptb.set_checked(branch == DiscordBranch::Ptb);
        self.branch_canary
            .set_checked(branch == DiscordBranch::Canary);
        self.set_tooltip_with_ram(branch, None, false);
    }

    pub fn set_tooltip_with_ram(
        &self,
        branch: DiscordBranch,
        ram_mb: Option<f64>,
        game_mode: bool,
    ) {
        let mode_tag = if game_mode { " • 🎮 Игровой режим" } else { "" };
        let text = match ram_mb {
            Some(mb) => format!("Rustcord{} • {} • {:.0} МБ ОЗУ", mode_tag, branch.label(), mb),
            None => format!("Rustcord{} • {} • Ultra-Low RAM", mode_tag, branch.label()),
        };
        let _ = self.tray.set_tooltip(Some(text));
    }
}
