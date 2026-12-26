use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscordBranch {
    Stable,
    Ptb,
    Canary,
}

impl Default for DiscordBranch {
    fn default() -> Self {
        Self::Stable
    }
}

impl DiscordBranch {
    pub fn url(self) -> &'static str {
        match self {
            Self::Stable => "https://discord.com/app",
            Self::Ptb => "https://ptb.discord.com/app",
            Self::Canary => "https://canary.discord.com/app",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stable => "Stable",
            Self::Ptb => "PTB",
            Self::Canary => "Canary",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RamPreset {
    Extreme,
    UltraLow,
    Balanced,
    Standard,
}

impl Default for RamPreset {
    fn default() -> Self {
        Self::Extreme
    }
}

impl RamPreset {
    pub fn browser_args(self) -> Vec<&'static str> {
        match self {
            Self::Extreme => vec![
                "--renderer-process-limit=1",
                "--process-per-site",
                "--js-flags=--max-old-space-size=384",
                "--disable-background-networking",
                "--disable-component-update",
                "--disable-default-apps",
                "--disable-extensions",
                "--disable-sync",
                "--disable-domain-reliability",
                "--disable-client-side-phishing-detection",
                "--disable-print-preview",
                "--disable-speech-api",
                "--disable-breakpad",
                "--disable-crash-reporter",
                "--disable-metrics",
                "--disable-metrics-reporting",
                "--disable-3d-apis",
                "--disable-webgl",
                "--disable-webgl2",
                "--disable-features=Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,InterestFeedContentSuggestions,BackForwardCache,PaintHolding,SpareRendererForSitePerProcess,HeavyAdIntervention,UseChromeOSDirectVideoDecoder",
                "--disk-cache-size=125829120",
                "--media-cache-size=33554432",
            ],
            Self::UltraLow => vec![
                "--renderer-process-limit=1",
                "--process-per-site",
                "--js-flags=--max-old-space-size=512",
                "--disable-background-networking",
                "--disable-component-update",
                "--disable-default-apps",
                "--disable-extensions",
                "--disable-sync",
                "--disable-features=Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,InterestFeedContentSuggestions,BackForwardCache,SpareRendererForSitePerProcess",
                "--disk-cache-size=125829120",
                "--media-cache-size=33554432",
            ],
            Self::Balanced => vec![
                "--js-flags=--max-old-space-size=640",
                "--disable-background-networking",
                "--disable-component-update",
                "--disable-default-apps",
                "--disable-extensions",
                "--disable-sync",
                "--disable-features=Translate,OptimizationHints,MediaRouter,SpareRendererForSitePerProcess",
                "--disk-cache-size=104857600",
            ],
            Self::Standard => vec![
                "--disable-component-update",
                "--disable-default-apps",
            ],
        }
    }

    pub fn prefers_low_memory_always(self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayMemoryMode {
    LowMemory,
    Hibernate,
    KeepActive,
}

impl Default for TrayMemoryMode {
    fn default() -> Self {
        Self::LowMemory
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyType {
    Socks5,
    Http,
    Https,
    Custom,
}

impl Default for ProxyType {
    fn default() -> Self {
        Self::Socks5
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxyConfig {
    pub enabled: bool,
    pub proxy_type: ProxyType,
    pub host: String,
    pub port: u16,
    pub bypass_list: String,
    pub custom_rule: String,
    pub resolve_dns_via_proxy: bool,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            proxy_type: ProxyType::Socks5,
            host: "127.0.0.1".to_string(),
            port: 1080,
            bypass_list: "localhost;127.0.0.1;<local>".to_string(),
            custom_rule: String::new(),
            resolve_dns_via_proxy: true,
        }
    }
}

impl ProxyConfig {
    /// Cleans accidental scheme prefixes or trailing slashes / host:port pasted into `host`.
    pub fn normalized_host_port(&self) -> Option<(String, u16)> {
        let mut raw = self.host.trim().to_string();
        for prefix in ["socks5://", "socks4://", "http://", "https://"] {
            if let Some(stripped) = raw
                .to_ascii_lowercase()
                .strip_prefix(prefix)
                .map(|_| raw[prefix.len()..].to_string())
            {
                raw = stripped;
                break;
            }
        }
        if let Some((before_slash, _)) = raw.split_once('/') {
            raw = before_slash.to_string();
        }
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        // Handle pasted "host:port" (ignore IPv6 brackets)
        if !raw.starts_with('[') {
            if let Some((h, p_str)) = raw.rsplit_once(':') {
                if let Ok(parsed_port) = p_str.trim().parse::<u16>() {
                    let h = h.trim();
                    if !h.is_empty() {
                        return Some((h.to_string(), parsed_port));
                    }
                }
            }
        }
        Some((raw.to_string(), self.port))
    }

    pub fn to_browser_args(&self) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        let (server, is_socks5, exclude_host) = match self.proxy_type {
            ProxyType::Custom => {
                let rule = self.custom_rule.trim().to_string();
                let is_s5 = rule.to_ascii_lowercase().starts_with("socks5://");
                (rule, is_s5, "127.0.0.1".to_string())
            }
            ProxyType::Socks5 => {
                let Some((host, port)) = self.normalized_host_port() else {
                    return Vec::new();
                };
                (format!("socks5://{}:{}", host, port), true, host)
            }
            ProxyType::Http => {
                let Some((host, port)) = self.normalized_host_port() else {
                    return Vec::new();
                };
                (format!("http://{}:{}", host, port), false, host)
            }
            ProxyType::Https => {
                let Some((host, port)) = self.normalized_host_port() else {
                    return Vec::new();
                };
                (format!("https://{}:{}", host, port), false, host)
            }
        };

        if server.is_empty() {
            return Vec::new();
        }

        let mut args = vec![
            format!("--proxy-server={}", server),
            // Prevent QUIC/UDP bypass leaks that cause infinite loading behind proxies
            "--disable-quic".to_string(),
        ];

        // Force Chromium to resolve DNS remotely via SOCKS5 so ISP DNS blocks don't break Discord
        if is_socks5 && self.resolve_dns_via_proxy {
            args.push(format!(
                "--host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE {}\"",
                exclude_host
            ));
        }

        let bypass = self.bypass_list.trim();
        if !bypass.is_empty() {
            args.push(format!("--proxy-bypass-list={}", bypass));
        }
        args
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeStyle {
    Solid,
    GradientSoft,
    GradientVivid,
}

impl Default for ThemeStyle {
    fn default() -> Self {
        Self::GradientSoft
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinnedDm {
    pub id: String,
    pub name: String,
    pub avatar: String,
}

impl Default for PinnedDm {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            avatar: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FeatureFlags {
    pub read_all: bool,
    pub pin_dms: bool,
    pub relationship_notifier: bool,
    pub profile_actions: bool,
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            read_all: true,
            pin_dms: true,
            relationship_notifier: true,
            profile_actions: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub branch: DiscordBranch,
    pub ram_preset: RamPreset,
    pub tray_memory_mode: TrayMemoryMode,
    pub auto_trim_interval_sec: u64,
    pub trim_on_blur: bool,
    pub eco_qos_in_background: bool,
    pub aggressive_dom_cleaner: bool,
    pub show_ram_in_title: bool,
    pub show_overlay_badge: bool,
    pub show_red_button: bool,
    pub always_on_top: bool,
    pub disable_gpu: bool,
    pub custom_flags: String,
    pub minimize_to_tray: bool,
    pub auto_game_mode_on_close: bool,
    pub start_minimized: bool,
    pub autostart: bool,
    pub proxy: ProxyConfig,
    pub theme_id: String,
    pub theme_style: ThemeStyle,
    pub hide_nitro_upsells: bool,
    pub reduce_motion: bool,
    pub custom_css: String,
    pub pinned_dms: Vec<PinnedDm>,
    pub features: FeatureFlags,
    pub window_width: u32,
    pub window_height: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            branch: DiscordBranch::Stable,
            ram_preset: RamPreset::Extreme,
            tray_memory_mode: TrayMemoryMode::LowMemory,
            auto_trim_interval_sec: 45,
            trim_on_blur: true,
            eco_qos_in_background: true,
            aggressive_dom_cleaner: true,
            show_ram_in_title: true,
            show_overlay_badge: true,
            show_red_button: false,
            always_on_top: false,
            disable_gpu: false,
            custom_flags: String::new(),
            minimize_to_tray: true,
            auto_game_mode_on_close: true,
            start_minimized: false,
            autostart: false,
            proxy: ProxyConfig::default(),
            theme_id: "rust_forged".to_string(),
            theme_style: ThemeStyle::GradientSoft,
            hide_nitro_upsells: true,
            reduce_motion: true,
            custom_css: String::new(),
            pinned_dms: Vec::new(),
            features: FeatureFlags::default(),
            window_width: 1240,
            window_height: 800,
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Rustcord");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn themes_dir() -> PathBuf {
        let dir = Self::config_dir().join("themes");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn particles_dir() -> PathBuf {
        let dir = Self::config_dir().join("particles");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn webview_data_dir() -> PathBuf {
        let dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Rustcord")
            .join("webview2");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
            }
        }
        let cfg = AppConfig::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("Failed to write config: {e}"))
    }

    pub fn build_browser_args(&self) -> String {
        let mut args: Vec<String> = Vec::new();

        args.extend(
            self.ram_preset
                .browser_args()
                .into_iter()
                .map(String::from),
        );

        if self.disable_gpu {
            args.push("--disable-gpu".to_string());
            args.push("--disable-gpu-compositing".to_string());
        }

        args.extend(self.proxy.to_browser_args());

        let custom = self.custom_flags.trim();
        if !custom.is_empty() {
            args.push(custom.to_string());
        }

        args.join(" ")
    }

    pub fn requires_restart(&self, other: &AppConfig) -> bool {
        self.ram_preset != other.ram_preset
            || self.disable_gpu != other.disable_gpu
            || self.custom_flags.trim() != other.custom_flags.trim()
            || self.proxy != other.proxy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_browser_args_and_proxy() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.ram_preset, RamPreset::Extreme);
        let base_args = cfg.build_browser_args();
        assert!(base_args.contains("--renderer-process-limit=1"));
        assert!(base_args.contains("--max-old-space-size=384"));
        assert!(base_args.contains("--disk-cache-size=125829120"));
        assert!(base_args.contains("--disable-webgl"));
        assert!(base_args.contains("SpareRendererForSitePerProcess"));
        assert!(!base_args.contains("--proxy-server="));

        cfg.proxy.enabled = true;
        cfg.proxy.proxy_type = ProxyType::Socks5;
        cfg.proxy.host = "socks5://127.0.0.1:10808/".to_string();
        cfg.proxy.port = 1080;
        let proxy_args = cfg.build_browser_args();
        assert!(proxy_args.contains("--proxy-server=socks5://127.0.0.1:10808"));
        assert!(proxy_args.contains("--disable-quic"));
        assert!(proxy_args.contains("--host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE 127.0.0.1\""));
        assert!(proxy_args.contains("--proxy-bypass-list=localhost;127.0.0.1;<local>"));
    }

    #[test]
    fn test_requires_restart_detection() {
        let a = AppConfig::default();
        let mut b = a.clone();
        b.theme_id = "amoled".to_string();
        b.branch = DiscordBranch::Canary;
        b.show_overlay_badge = false;
        assert!(!a.requires_restart(&b));

        b.proxy.enabled = true;
        assert!(a.requires_restart(&b));
    }
}
