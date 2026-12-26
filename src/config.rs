use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscordBranch {
    #[default]
    Stable,
    Ptb,
    Canary,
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

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RamPreset {
    #[default]
    Extreme,
    UltraLow,
    Balanced,
    Standard,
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
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayMemoryMode {
    #[default]
    LowMemory,
    Hibernate,
    KeepActive,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyType {
    #[default]
    Socks5,
    Http,
    Https,
    Custom,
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
    /// Parses a host[:port] / scheme://host[:port] / [ipv6]:port string into `(host, port)`.
    /// If `default_port` is `None`, an explicit port is required.
    fn parse_host_port_str(input: &str, default_port: Option<u16>) -> Option<(String, u16)> {
        let mut raw = input.trim();
        if raw.is_empty() || raw.chars().any(|c| c.is_control() || c == '"' || c == '\'') {
            return None;
        }
        // Handle Chromium per-scheme rules such as "http=127.0.0.1:8080;https=..."
        if let Some((first, _)) = raw.split_once(';') {
            raw = first.trim();
        }
        if let Some((scheme_lhs, rhs)) = raw.split_once('=') {
            if !scheme_lhs.contains(':') && !scheme_lhs.contains('/') {
                raw = rhs.trim();
            }
        }
        for prefix in ["socks5://", "socks4://", "http://", "https://"] {
            if raw.len() >= prefix.len() && raw[..prefix.len()].eq_ignore_ascii_case(prefix) {
                raw = &raw[prefix.len()..];
                break;
            }
        }
        if let Some((before_slash, _)) = raw.split_once('/') {
            raw = before_slash;
        }
        // Strip optional credentials (user:pass@host:port) when extracting host/port
        if let Some((_, after_at)) = raw.rsplit_once('@') {
            raw = after_at;
        }
        let raw = raw.trim();
        if raw.is_empty() || raw.chars().any(|c| c.is_whitespace() || c == '"' || c == '\'') {
            return None;
        }

        // Bracketed IPv6: "[::1]:1080" or "[::1]"
        if let Some(after_open) = raw.strip_prefix('[') {
            let (addr, rest) = after_open.split_once(']')?;
            let addr = addr.trim();
            if addr.is_empty() {
                return None;
            }
            let host = format!("[{addr}]");
            if rest.is_empty() {
                let port = default_port.filter(|&p| p > 0)?;
                return Some((host, port));
            }
            let port_str = rest.strip_prefix(':')?;
            let port = port_str.trim().parse::<u16>().ok().filter(|&p| p > 0)?;
            return Some((host, port));
        }

        // Unbracketed IPv6 literal (contains >= 2 colons, e.g. "::1")
        if raw.matches(':').count() >= 2 {
            let port = default_port.filter(|&p| p > 0)?;
            return Some((format!("[{raw}]"), port));
        }

        // Standard "host:port"
        if let Some((h, p_str)) = raw.rsplit_once(':') {
            let h = h.trim();
            let port = p_str.trim().parse::<u16>().ok().filter(|&p| p > 0)?;
            if h.is_empty() {
                return None;
            }
            return Some((h.to_string(), port));
        }

        let port = default_port.filter(|&p| p > 0)?;
        Some((raw.to_string(), port))
    }

    /// Cleans accidental scheme prefixes or trailing slashes / host:port pasted into `host`.
    pub fn normalized_host_port(&self) -> Option<(String, u16)> {
        Self::parse_host_port_str(&self.host, Some(self.port))
    }

    /// Extracts `(host, port)` for connectivity testing and SOCKS5 DNS `EXCLUDE` rules,
    /// supporting both structured proxy types and `ProxyType::Custom`.
    pub fn target_host_port(&self) -> Option<(String, u16)> {
        match self.proxy_type {
            ProxyType::Custom => Self::parse_host_port_str(&self.custom_rule, None),
            _ => self.normalized_host_port(),
        }
    }

    fn sanitize_bypass_list(raw: &str) -> String {
        raw.split(';')
            .map(|part| {
                part.chars()
                    .filter(|c| !c.is_control() && *c != '"' && *c != '\'')
                    .collect::<String>()
            })
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(";")
    }

    fn format_cli_arg(flag: &str, value: &str) -> String {
        if value.chars().any(char::is_whitespace) {
            format!("{flag}=\"{value}\"")
        } else {
            format!("{flag}={value}")
        }
    }

    pub fn to_browser_args(&self) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        let (server, is_socks5, exclude_host) = match self.proxy_type {
            ProxyType::Custom => {
                let rule: String = self
                    .custom_rule
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control() && *c != '"')
                    .collect();
                let lower = rule.to_ascii_lowercase();
                let is_s5 = lower.starts_with("socks5://")
                    || lower.contains("socks5://")
                    || lower.starts_with("socks5=");
                let host = Self::parse_host_port_str(&rule, None)
                    .map(|(h, _)| h.trim_matches(|c| c == '[' || c == ']').to_string())
                    .unwrap_or_else(|| "127.0.0.1".to_string());
                (rule, is_s5, host)
            }
            ProxyType::Socks5 => {
                let Some((host, port)) = self.normalized_host_port() else {
                    return Vec::new();
                };
                let excl = host.trim_matches(|c| c == '[' || c == ']').to_string();
                (format!("socks5://{}:{}", host, port), true, excl)
            }
            ProxyType::Http => {
                let Some((host, port)) = self.normalized_host_port() else {
                    return Vec::new();
                };
                let excl = host.trim_matches(|c| c == '[' || c == ']').to_string();
                (format!("http://{}:{}", host, port), false, excl)
            }
            ProxyType::Https => {
                let Some((host, port)) = self.normalized_host_port() else {
                    return Vec::new();
                };
                let excl = host.trim_matches(|c| c == '[' || c == ']').to_string();
                (format!("https://{}:{}", host, port), false, excl)
            }
        };

        if server.is_empty() {
            return Vec::new();
        }

        let mut args = vec![
            Self::format_cli_arg("--proxy-server", &server),
            // Prevent QUIC/UDP bypass leaks that cause infinite loading behind proxies
            "--disable-quic".to_string(),
        ];

        // Force Chromium to resolve DNS remotely via SOCKS5 so ISP DNS blocks don't break Discord
        if is_socks5 && self.resolve_dns_via_proxy {
            let safe_exclude: String = exclude_host
                .chars()
                .filter(|c| !c.is_whitespace() && !c.is_control() && *c != '"' && *c != '\'')
                .collect();
            if !safe_exclude.is_empty() {
                args.push(format!(
                    "--host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE {}\"",
                    safe_exclude
                ));
            }
        }

        let bypass = Self::sanitize_bypass_list(&self.bypass_list);
        if !bypass.is_empty() {
            args.push(Self::format_cli_arg("--proxy-bypass-list", &bypass));
        }
        args
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeStyle {
    Solid,
    #[default]
    GradientSoft,
    GradientVivid,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinnedDm {
    pub id: String,
    pub name: String,
    pub avatar: String,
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
        static DIR: OnceLock<PathBuf> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir = dirs::config_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Rustcord");
            let _ = fs::create_dir_all(&dir);
            dir
        })
        .clone()
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn themes_dir() -> PathBuf {
        static DIR: OnceLock<PathBuf> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir = Self::config_dir().join("themes");
            let _ = fs::create_dir_all(&dir);
            dir
        })
        .clone()
    }

    pub fn particles_dir() -> PathBuf {
        static DIR: OnceLock<PathBuf> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir = Self::config_dir().join("particles");
            let _ = fs::create_dir_all(&dir);
            dir
        })
        .clone()
    }

    pub fn webview_data_dir() -> PathBuf {
        static DIR: OnceLock<PathBuf> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir = dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Rustcord")
                .join("webview2");
            let _ = fs::create_dir_all(&dir);
            dir
        })
        .clone()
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
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, &json).map_err(|e| format!("Failed to write temp config: {e}"))?;
        fs::rename(&tmp_path, &path).or_else(|_| {
            // Fallback in case another process briefly holds a handle on config.json
            let _ = fs::remove_file(&tmp_path);
            fs::write(&path, &json).map_err(|e| format!("Failed to write config: {e}"))
        })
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
        let proxy_changed =
            (self.proxy.enabled || other.proxy.enabled) && self.proxy != other.proxy;
        self.ram_preset != other.ram_preset
            || self.disable_gpu != other.disable_gpu
            || self.custom_flags.trim() != other.custom_flags.trim()
            || proxy_changed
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

        // Editing host/port while proxy stays disabled must NOT require a restart
        b.proxy.host = "192.168.1.10".to_string();
        b.proxy.port = 9999;
        assert!(!a.requires_restart(&b));

        b.proxy.enabled = true;
        assert!(a.requires_restart(&b));
    }

    #[test]
    fn test_proxy_ipv6_custom_and_bypass_sanitization() {
        // Bracketed IPv6 with explicit port
        let mut p = ProxyConfig {
            enabled: true,
            proxy_type: ProxyType::Socks5,
            host: "[::1]:10808".to_string(),
            port: 1080,
            bypass_list: "localhost; 127.0.0.1; <local>".to_string(),
            custom_rule: String::new(),
            resolve_dns_via_proxy: true,
        };
        assert_eq!(p.normalized_host_port(), Some(("[::1]".to_string(), 10808)));
        let args = p.to_browser_args().join(" ");
        assert!(args.contains("--proxy-server=socks5://[::1]:10808"));
        assert!(args.contains("EXCLUDE ::1"));
        assert!(args.contains("--proxy-bypass-list=localhost;127.0.0.1;<local>"));

        // Bare IPv6 literal falls back to configured port
        p.host = "::1".to_string();
        assert_eq!(p.normalized_host_port(), Some(("[::1]".to_string(), 1080)));

        // Custom remote SOCKS5 excludes the actual proxy host, not hardcoded 127.0.0.1
        p.proxy_type = ProxyType::Custom;
        p.custom_rule = "socks5://proxy.example.org:1080".to_string();
        let custom_args = p.to_browser_args().join(" ");
        assert!(custom_args.contains("--proxy-server=socks5://proxy.example.org:1080"));
        assert!(custom_args.contains("EXCLUDE proxy.example.org"));
        assert!(!custom_args.contains("EXCLUDE 127.0.0.1"));
        assert_eq!(
            p.target_host_port(),
            Some(("proxy.example.org".to_string(), 1080))
        );

        // Chromium per-scheme custom rule
        p.custom_rule = "http=10.0.0.2:8080;https=10.0.0.2:8443".to_string();
        assert_eq!(p.target_host_port(), Some(("10.0.0.2".to_string(), 8080)));
    }
}
