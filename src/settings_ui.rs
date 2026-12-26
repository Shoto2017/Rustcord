use serde_json::Value;

const SETTINGS_CSS: &str = include_str!("ui/settings.css");
const SETTINGS_HTML: &str = include_str!("ui/settings.html");
const SETTINGS_JS: &str = include_str!("ui/settings.js");

/// Builds a self-contained script that lazy-mounts the Settings panel inside a Shadow DOM overlay
/// in the main WebView, pre-populated with `init_payload` in a single round-trip.
pub fn build_open_settings_script(init_payload: &Value) -> String {
    let css_json = serde_json::to_string(SETTINGS_CSS).unwrap_or_else(|_| "\"\"".to_string());
    let html_json = serde_json::to_string(SETTINGS_HTML).unwrap_or_else(|_| "\"\"".to_string());
    let payload_json = serde_json::to_string(init_payload).unwrap_or_else(|_| "null".to_string());
    let js = SETTINGS_JS.trim();
    format!("({js})({css_json}, {html_json}, {payload_json});")
}

/// Builds a lightweight script to close & destroy the Settings overlay DOM and timers.
pub fn build_close_settings_script(notify_rust: bool) -> String {
    let flag = if notify_rust { "true" } else { "false" };
    format!(
        "if (window.__rustcordSettingsCleanup) window.__rustcordSettingsCleanup({flag});"
    )
}

/// Delivers a JSON message from Rust to the currently mounted Settings overlay.
pub fn build_settings_message_script(payload: &Value) -> Option<String> {
    let json_str = serde_json::to_string(payload).ok()?;
    Some(format!(
        "if (window.__onRustSettingsMessage) window.__onRustSettingsMessage({json_str});"
    ))
}
