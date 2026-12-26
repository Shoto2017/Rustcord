use crate::config::{AppConfig, ThemeStyle};
use serde::Serialize;
use std::fs;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize)]
pub struct ThemeInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub accent: &'static str,
    pub preview_solid: &'static str,
    pub preview_soft: &'static str,
    pub preview_vivid: &'static str,
    pub supports_style: bool,
}

pub fn builtin_themes() -> Vec<ThemeInfo> {
    vec![
        ThemeInfo {
            id: "discord_dark",
            name: "Discord Dark (Обычная тёмная)",
            description: "Классическая тёмно-серая тема Discord + варианты с графитово-синим градиентом",
            accent: "#5865F2",
            preview_solid: "#313338",
            preview_soft: "linear-gradient(135deg, #3c436b, #232533, #171821)",
            preview_vivid: "linear-gradient(135deg, #5865f2, #2b3054, #14151f)",
            supports_style: true,
        },
        ThemeInfo {
            id: "rust_forged",
            name: "Rust Forged",
            description: "Кованый тёмно-медный металл и ржаво-огненный жар (#EA580C)",
            accent: "#EA580C",
            preview_solid: "#24130E",
            preview_soft: "linear-gradient(135deg, #69240b, #2b1009, #0d0706)",
            preview_vivid: "linear-gradient(135deg, #d9480f, #6e1d0b, #140807)",
            supports_style: true,
        },
        ThemeInfo {
            id: "sunset_synthwave",
            name: "Sunset Synthwave",
            description: "Неоновый закат: пурпур, малина и глубокий индиго с розовым акцентом",
            accent: "#FF2E93",
            preview_solid: "#211033",
            preview_soft: "linear-gradient(135deg, #6b1a7a, #2d145c, #0f0a1f)",
            preview_vivid: "linear-gradient(135deg, #d926a9, #5b21b6, #0f172a)",
            supports_style: true,
        },
        ThemeInfo {
            id: "aurora_borealis",
            name: "Aurora Borealis",
            description: "Северное сияние: бирюза, изумруд и глубокий ночной индиго",
            accent: "#2DD4BF",
            preview_solid: "#0F2230",
            preview_soft: "linear-gradient(135deg, #0d5c56, #16306e, #2d1452)",
            preview_vivid: "linear-gradient(135deg, #0d9488, #1d4ed8, #6b21a8)",
            supports_style: true,
        },
        ThemeInfo {
            id: "crimson_eclipse",
            name: "Crimson Eclipse",
            description: "Кровавое затмение: уголь и яркое багрово-рубиновое свечение",
            accent: "#EF4444",
            preview_solid: "#200B10",
            preview_soft: "linear-gradient(135deg, #6e1222, #2b0a12, #0b0406)",
            preview_vivid: "linear-gradient(135deg, #dc2626, #610f24, #0c0407)",
            supports_style: true,
        },
        ThemeInfo {
            id: "ocean_abyss",
            name: "Ocean Abyss",
            description: "Глубоководный океан: сине-бирюзовая глубина и электрический голубой",
            accent: "#38BDF8",
            preview_solid: "#0B2135",
            preview_soft: "linear-gradient(135deg, #0b4f7a, #0e2854, #050f1f)",
            preview_vivid: "linear-gradient(135deg, #0284c7, #1e40af, #061329)",
            supports_style: true,
        },
        ThemeInfo {
            id: "cyber_gold",
            name: "Cyber Gold",
            description: "Тёмный графит с тёплым золотисто-янтарным свечением",
            accent: "#F59E0B",
            preview_solid: "#1F180D",
            preview_soft: "linear-gradient(135deg, #69450b, #2b1d09, #0d0a06)",
            preview_vivid: "linear-gradient(135deg, #d97706, #693b0a, #120d06)",
            supports_style: true,
        },
        ThemeInfo {
            id: "lavender_dusk",
            name: "Lavender Dusk",
            description: "Фиалково-сливовые сумерки с лиловым акцентом",
            accent: "#A78BFA",
            preview_solid: "#211933",
            preview_soft: "linear-gradient(135deg, #532d8f, #261647, #0e0a1a)",
            preview_vivid: "linear-gradient(135deg, #9333ea, #431d87, #120b24)",
            supports_style: true,
        },
        ThemeInfo {
            id: "phoenix_ember",
            name: "Phoenix Ember",
            description: "Тёмный графит с огненно-рубиновым переливом Phoenix",
            accent: "#F97316",
            preview_solid: "#201526",
            preview_soft: "linear-gradient(135deg, #752b18, #3d1636, #120a17)",
            preview_vivid: "linear-gradient(135deg, #ea580c, #7e1d5c, #170b21)",
            supports_style: true,
        },
        ThemeInfo {
            id: "amoled",
            name: "Midnight AMOLED",
            description: "Абсолютно чёрный фон (#000000) + варианты с ночным индиго-отливом",
            accent: "#6366F1",
            preview_solid: "#000000",
            preview_soft: "linear-gradient(135deg, #1b1d45, #080814, #000000)",
            preview_vivid: "linear-gradient(135deg, #3730a3, #111129, #000000)",
            supports_style: true,
        },
        ThemeInfo {
            id: "nordic",
            name: "Nordic Frost",
            description: "Северная стальная палитра Nord с ледяным градиентом",
            accent: "#88C0D0",
            preview_solid: "#2E3440",
            preview_soft: "linear-gradient(135deg, #3c5d78, #2b3445, #1b202b)",
            preview_vivid: "linear-gradient(135deg, #4c86a8, #34445e, #1d2533)",
            supports_style: true,
        },
        ThemeInfo {
            id: "emerald_matrix",
            name: "Emerald Matrix",
            description: "Тёмный изумруд с неоново-зелёными акцентами",
            accent: "#10B981",
            preview_solid: "#0D2019",
            preview_soft: "linear-gradient(135deg, #0d593e, #0a291e, #040f0b)",
            preview_vivid: "linear-gradient(135deg, #059669, #0d4a35, #04120d)",
            supports_style: true,
        },
        ThemeInfo {
            id: "default",
            name: "Discord Original (как в настройках)",
            description: "Не переопределяет цвета — использует тему из настроек самого Discord",
            accent: "#949BA4",
            preview_solid: "#5865F2",
            preview_soft: "#5865F2",
            preview_vivid: "#5865F2",
            supports_style: false,
        },
    ]
}

struct ThemeSpec {
    bg_primary: &'static str,
    bg_secondary: &'static str,
    bg_tertiary: &'static str,
    bg_surface: &'static str,
    bg_input: &'static str,
    accent: &'static str,
    accent_hover: &'static str,
    link: &'static str,
    border: &'static str,
    sel_bg: &'static str,
    hover_bg: &'static str,
    grad_soft: &'static str,
    grad_vivid: &'static str,
}

fn render_theme_css(spec: &ThemeSpec, style: ThemeStyle) -> String {
    let bp = spec.bg_primary;
    let bs = spec.bg_secondary;
    let bt = spec.bg_tertiary;
    let bg_surface = spec.bg_surface;
    let bg_input = spec.bg_input;
    let accent = spec.accent;
    let accent_hover = spec.accent_hover;
    let link = spec.link;
    let border = spec.border;
    let sel_bg = spec.sel_bg;
    let hover_bg = spec.hover_bg;

    if style == ThemeStyle::Solid {
        return format!(
            r#"
:root,
html,
body,
#app-mount,
.visual-refresh,
.theme-dark,
.theme-darker,
.theme-ash,
.theme-onyx,
.theme-midnight,
.theme-light,
.visual-refresh .theme-dark,
.visual-refresh .theme-darker,
.visual-refresh .theme-ash,
.visual-refresh .theme-onyx,
.visual-refresh .theme-midnight {{
  --background-primary: {bp} !important;
  --background-secondary: {bs} !important;
  --background-secondary-alt: {bt} !important;
  --background-tertiary: {bt} !important;
  --background-floating: {bg_surface} !important;
  --bg-base-primary: {bp} !important;
  --bg-base-secondary: {bs} !important;
  --bg-base-tertiary: {bt} !important;
  --background-base-low: {bp} !important;
  --background-base-lower: {bs} !important;
  --background-base-lowest: {bt} !important;
  --background-surface-high: {bg_surface} !important;
  --background-surface-higher: {bg_input} !important;
  --background-surface-highest: {bg_input} !important;
  --chat-background-default: {bp} !important;
  --custom-channel-members-bg: {bs} !important;
  --bg-overlay-app-frame: {bt} !important;
  --bg-overlay-chat: {bp} !important;
  --channeltextarea-background: {bg_input} !important;
  --channel-textarea-background: {bg_input} !important;
  --background-modifier-selected: {sel_bg} !important;
  --background-modifier-hover: {hover_bg} !important;
  --bg-brand: {accent} !important;
  --brand-experiment: {accent} !important;
  --brand-500: {accent} !important;
  --brand-560: {accent_hover} !important;
  --brand-600: {accent_hover} !important;
  --control-brand-foreground: {link} !important;
  --text-link: {link} !important;
  --scrollbar-thin-thumb: {accent} !important;
  --scrollbar-auto-thumb: {accent} !important;
}}
#rustcord-bg-layer {{
  background: {bt} !important;
}}
#rustcord-titlebar {{
  background: {bt} !important;
  border-bottom: 1px solid {border} !important;
}}
html, body, #app-mount {{
  background: {bt} !important;
}}
nav[class*="guilds_"] {{
  background: {bt} !important;
}}
[class*="baseLayer_"] div[class*="sidebar_"],
[class*="baseLayer_"] div[class*="sidebarList_"],
[class*="baseLayer_"] nav[class*="privateChannels_"],
[class*="baseLayer_"] aside[class*="membersWrap_"],
[class*="baseLayer_"] div[class*="members_"] {{
  background: {bs} !important;
}}
div[class*="chat_"], main[class*="chatContent_"] {{
  background: {bp} !important;
}}
section[class*="title_"] {{
  background: {bs} !important;
}}
div[class*="channelTextArea_"] div[class*="scrollableContainer_"] {{
  background-color: {bg_input} !important;
  border: 1px solid {border} !important;
}}
"#
        );
    }

    // True seamless smooth gradient mode:
    // Single continuous #rustcord-bg-layer starting at top:0 (under both titlebar and Discord)
    // with soft vertical shading on sidebars so there are ZERO hard horizontal seams.
    let (grad_bg, titlebar_tint, sidebar_grad, guilds_grad, sidebar_var, guilds_var) = match style {
        ThemeStyle::GradientSoft => (
            spec.grad_soft,
            "rgba(0, 0, 0, 0.14)",
            "linear-gradient(180deg, rgba(0, 0, 0, 0.14) 0%, rgba(0, 0, 0, 0.34) 100%)",
            "linear-gradient(180deg, rgba(0, 0, 0, 0.18) 0%, rgba(0, 0, 0, 0.44) 100%)",
            "rgba(0, 0, 0, 0.26)",
            "rgba(0, 0, 0, 0.36)",
        ),
        ThemeStyle::GradientVivid | ThemeStyle::Solid => (
            spec.grad_vivid,
            "rgba(0, 0, 0, 0.10)",
            "linear-gradient(180deg, rgba(0, 0, 0, 0.10) 0%, rgba(0, 0, 0, 0.24) 100%)",
            "linear-gradient(180deg, rgba(0, 0, 0, 0.14) 0%, rgba(0, 0, 0, 0.32) 100%)",
            "rgba(0, 0, 0, 0.18)",
            "rgba(0, 0, 0, 0.26)",
        ),
    };

    format!(
        r#"
:root,
html,
body,
#app-mount,
.visual-refresh,
.theme-dark,
.theme-darker,
.theme-ash,
.theme-onyx,
.theme-midnight,
.theme-light,
.visual-refresh .theme-dark,
.visual-refresh .theme-darker,
.visual-refresh .theme-ash,
.visual-refresh .theme-onyx,
.visual-refresh .theme-midnight {{
  --background-primary: transparent !important;
  --background-secondary: {sidebar_var} !important;
  --background-secondary-alt: {guilds_var} !important;
  --background-tertiary: {guilds_var} !important;
  --background-floating: {bg_surface} !important;
  --bg-base-primary: transparent !important;
  --bg-base-secondary: {sidebar_var} !important;
  --bg-base-tertiary: {guilds_var} !important;
  --background-base-low: transparent !important;
  --background-base-lower: {sidebar_var} !important;
  --background-base-lowest: {guilds_var} !important;
  --background-surface-high: {bg_surface} !important;
  --background-surface-higher: {bg_input} !important;
  --background-surface-highest: {bg_input} !important;
  --chat-background-default: transparent !important;
  --custom-channel-members-bg: {sidebar_var} !important;
  --bg-overlay-app-frame: transparent !important;
  --bg-overlay-chat: transparent !important;
  --bg-overlay-1: transparent !important;
  --bg-overlay-2: {sidebar_var} !important;
  --bg-overlay-3: {bg_surface} !important;
  --bg-overlay-4: {bg_surface} !important;
  --channeltextarea-background: {bg_input} !important;
  --channel-textarea-background: {bg_input} !important;
  --background-modifier-selected: {sel_bg} !important;
  --background-modifier-hover: {hover_bg} !important;
  --bg-brand: {accent} !important;
  --brand-experiment: {accent} !important;
  --brand-500: {accent} !important;
  --brand-560: {accent_hover} !important;
  --brand-600: {accent_hover} !important;
  --control-brand-foreground: {link} !important;
  --text-link: {link} !important;
  --scrollbar-thin-thumb: {accent} !important;
  --scrollbar-auto-thumb: {accent} !important;
}}

html, body {{
  background: {bt} !important;
}}
#rustcord-bg-layer {{
  background: {grad_bg} !important;
}}
#rustcord-titlebar {{
  background: {titlebar_tint} !important;
  border-bottom: none !important;
}}

/* Strip opaque Discord wrappers & top bar seam ONLY on the base app layer (never settings/modals/popouts) */
#app-mount,
[class*="appAsidePanelWrapper_"],
[class*="notAppAsidePanel_"],
[class*="app_"],
[class*="bg_"],
[class*="layers_"],
[class*="baseLayer_"],
[class*="base_"],
[class*="bar_"],
[class*="baseLayer_"] [class*="content_"]:not([class*="panels_"] *),
[class*="baseLayer_"] [class*="page_"],
[class*="baseLayer_"] [class*="chat_"],
[class*="baseLayer_"] [class*="chatContent_"],
[class*="baseLayer_"] [class*="messagesWrapper_"],
[class*="baseLayer_"] [class*="tabBody_"],
[class*="baseLayer_"] [class*="peopleColumn_"],
[class*="baseLayer_"] [class*="nowPlayingColumn_"],
[class*="baseLayer_"] [class*="scroller_"],
[class*="baseLayer_"] [class*="scrollerContent_"],
[class*="baseLayer_"] [class*="scrollerInner_"] {{
  background-color: transparent !important;
  background-image: none !important;
}}

nav[class*="guilds_"] {{
  background: {guilds_grad} !important;
}}
[class*="baseLayer_"] div[class*="sidebar_"],
[class*="baseLayer_"] div[class*="sidebarList_"],
[class*="baseLayer_"] nav[class*="privateChannels_"],
[class*="baseLayer_"] aside[class*="membersWrap_"],
[class*="baseLayer_"] div[class*="members_"] {{
  background: {sidebar_grad} !important;
}}

/* Keep Discord Settings, user profile bar, profile popouts, modals & menus 100% opaque (never paint tooltip layers!) */
[class*="standardSidebarView_"],
[class*="sidebarRegion_"],
[class*="contentRegion_"],
section[class*="panels_"],
[class*="userPopout"],
[class*="userProfile"],
[role="dialog"],
[role="menu"] {{
  --background-primary: {bp} !important;
  --background-secondary: {bs} !important;
  --background-secondary-alt: {bt} !important;
  --background-tertiary: {bt} !important;
  --bg-base-primary: {bp} !important;
  --bg-base-secondary: {bs} !important;
  --bg-base-tertiary: {bt} !important;
  --background-base-low: {bp} !important;
  --background-base-lower: {bs} !important;
  --background-base-lowest: {bt} !important;
  --bg-overlay-app-frame: {bt} !important;
  --bg-overlay-chat: {bp} !important;
  --bg-overlay-1: {bs} !important;
  --bg-overlay-2: {bs} !important;
}}
[class*="standardSidebarView_"],
[class*="contentRegion_"],
[class*="contentRegionScroller_"] {{
  background-color: {bp} !important;
}}
[class*="sidebarRegion_"],
[class*="sidebarRegionScroller_"] {{
  background-color: {bs} !important;
}}
[role="dialog"]:not([class*="popout"]) [class*="root_"],
[role="dialog"]:not([class*="popout"])[class*="root_"],
[role="dialog"]:not([class*="popout"]) [class*="content_"],
[role="dialog"]:not([class*="popout"]) [class*="scroller_"] {{
  background-color: {bp} !important;
}}
[role="dialog"]:not([class*="popout"]) [class*="sidebar_"] {{
  background: {bs} !important;
}}
section[class*="panels_"] {{
  background-color: {bs};
}}
section[class*="title_"] {{
  background: transparent !important;
  box-shadow: none !important;
}}
div[class*="channelTextArea_"] div[class*="scrollableContainer_"] {{
  background-color: {bg_input} !important;
  border: 1px solid {border} !important;
}}
"#
    )
}

fn theme_spec(id: &str) -> Option<ThemeSpec> {
    Some(match id {
        "discord_dark" => ThemeSpec {
            bg_primary: "#313338",
            bg_secondary: "#2B2D31",
            bg_tertiary: "#1E1F22",
            bg_surface: "#232428",
            bg_input: "rgba(44, 46, 54, 0.90)",
            accent: "#5865F2",
            accent_hover: "#4752C4",
            link: "#00A8FC",
            border: "rgba(255, 255, 255, 0.08)",
            sel_bg: "rgba(88, 101, 242, 0.28)",
            hover_bg: "rgba(255, 255, 255, 0.08)",
            grad_soft: "linear-gradient(135deg, #3c436b 0%, #242636 50%, #15161e 100%)",
            grad_vivid: "linear-gradient(135deg, #5865f2 0%, #2c325e 48%, #13141f 100%)",
        },
        "rust_forged" => ThemeSpec {
            bg_primary: "#1B110E",
            bg_secondary: "#130B09",
            bg_tertiary: "#0A0504",
            bg_surface: "#241511",
            bg_input: "rgba(38, 20, 15, 0.90)",
            accent: "#EA580C",
            accent_hover: "#CE422B",
            link: "#FB923C",
            border: "rgba(234, 88, 12, 0.30)",
            sel_bg: "rgba(234, 88, 12, 0.28)",
            hover_bg: "rgba(249, 115, 22, 0.14)",
            grad_soft: "linear-gradient(135deg, #69240b 0%, #2b1009 48%, #0d0706 100%)",
            grad_vivid: "linear-gradient(135deg, #d9480f 0%, #6e1d0b 46%, #140807 100%)",
        },
        "sunset_synthwave" => ThemeSpec {
            bg_primary: "#190D29",
            bg_secondary: "#130920",
            bg_tertiary: "#0B0514",
            bg_surface: "#23123A",
            bg_input: "rgba(36, 18, 60, 0.88)",
            accent: "#FF2E93",
            accent_hover: "#DB2777",
            link: "#F472B6",
            border: "rgba(255, 46, 147, 0.30)",
            sel_bg: "rgba(255, 46, 147, 0.26)",
            hover_bg: "rgba(192, 38, 211, 0.18)",
            grad_soft: "linear-gradient(135deg, #6b1a7a 0%, #2d145c 48%, #0f0a1f 100%)",
            grad_vivid: "linear-gradient(135deg, #d926a9 0%, #5b21b6 48%, #0f172a 100%)",
        },
        "aurora_borealis" => ThemeSpec {
            bg_primary: "#0D1B2A",
            bg_secondary: "#091522",
            bg_tertiary: "#060F18",
            bg_surface: "#12263A",
            bg_input: "rgba(16, 36, 56, 0.88)",
            accent: "#2DD4BF",
            accent_hover: "#14B8A6",
            link: "#5EEAD4",
            border: "rgba(45, 212, 191, 0.28)",
            sel_bg: "rgba(45, 212, 191, 0.24)",
            hover_bg: "rgba(45, 212, 191, 0.14)",
            grad_soft: "linear-gradient(135deg, #0d5c56 0%, #16306e 50%, #2d1452 100%)",
            grad_vivid: "linear-gradient(135deg, #0d9488 0%, #1d4ed8 50%, #6b21a8 100%)",
        },
        "crimson_eclipse" => ThemeSpec {
            bg_primary: "#18090D",
            bg_secondary: "#12060A",
            bg_tertiary: "#090305",
            bg_surface: "#240D13",
            bg_input: "rgba(38, 13, 20, 0.90)",
            accent: "#EF4444",
            accent_hover: "#DC2626",
            link: "#F87171",
            border: "rgba(239, 68, 68, 0.30)",
            sel_bg: "rgba(239, 68, 68, 0.26)",
            hover_bg: "rgba(239, 68, 68, 0.14)",
            grad_soft: "linear-gradient(135deg, #6e1222 0%, #2b0a12 50%, #0b0406 100%)",
            grad_vivid: "linear-gradient(135deg, #dc2626 0%, #610f24 48%, #0c0407 100%)",
        },
        "ocean_abyss" => ThemeSpec {
            bg_primary: "#091D2E",
            bg_secondary: "#071624",
            bg_tertiary: "#040E18",
            bg_surface: "#0F2B42",
            bg_input: "rgba(14, 40, 62, 0.88)",
            accent: "#38BDF8",
            accent_hover: "#0284C7",
            link: "#7DD3FC",
            border: "rgba(56, 189, 248, 0.28)",
            sel_bg: "rgba(56, 189, 248, 0.24)",
            hover_bg: "rgba(56, 189, 248, 0.14)",
            grad_soft: "linear-gradient(135deg, #0b4f7a 0%, #0e2854 50%, #050f1f 100%)",
            grad_vivid: "linear-gradient(135deg, #0284c7 0%, #1e40af 50%, #061329 100%)",
        },
        "cyber_gold" => ThemeSpec {
            bg_primary: "#17130B",
            bg_secondary: "#110E08",
            bg_tertiary: "#0A0805",
            bg_surface: "#221B0F",
            bg_input: "rgba(38, 28, 14, 0.90)",
            accent: "#F59E0B",
            accent_hover: "#D97706",
            link: "#FCD34D",
            border: "rgba(245, 158, 11, 0.30)",
            sel_bg: "rgba(245, 158, 11, 0.24)",
            hover_bg: "rgba(245, 158, 11, 0.14)",
            grad_soft: "linear-gradient(135deg, #69450b 0%, #2b1d09 50%, #0d0a06 100%)",
            grad_vivid: "linear-gradient(135deg, #d97706 0%, #693b0a 48%, #120d06 100%)",
        },
        "lavender_dusk" => ThemeSpec {
            bg_primary: "#1A1426",
            bg_secondary: "#140F1E",
            bg_tertiary: "#0D0914",
            bg_surface: "#241C36",
            bg_input: "rgba(36, 26, 56, 0.88)",
            accent: "#A78BFA",
            accent_hover: "#8B5CF6",
            link: "#C4B5FD",
            border: "rgba(167, 139, 250, 0.28)",
            sel_bg: "rgba(167, 139, 250, 0.26)",
            hover_bg: "rgba(167, 139, 250, 0.16)",
            grad_soft: "linear-gradient(135deg, #532d8f 0%, #261647 50%, #0e0a1a 100%)",
            grad_vivid: "linear-gradient(135deg, #9333ea 0%, #431d87 48%, #120b24 100%)",
        },
        "phoenix_ember" => ThemeSpec {
            bg_primary: "#1B1220",
            bg_secondary: "#130C17",
            bg_tertiary: "#0B070E",
            bg_surface: "#25182C",
            bg_input: "rgba(40, 24, 48, 0.90)",
            accent: "#F97316",
            accent_hover: "#EA580C",
            link: "#FDBA74",
            border: "rgba(249, 115, 22, 0.28)",
            sel_bg: "rgba(249, 115, 22, 0.24)",
            hover_bg: "rgba(249, 115, 22, 0.14)",
            grad_soft: "linear-gradient(135deg, #752b18 0%, #3d1636 50%, #120a17 100%)",
            grad_vivid: "linear-gradient(135deg, #ea580c 0%, #7e1d5c 48%, #170b21 100%)",
        },
        "amoled" => ThemeSpec {
            bg_primary: "#000000",
            bg_secondary: "#040406",
            bg_tertiary: "#000000",
            bg_surface: "#0B0B11",
            bg_input: "rgba(14, 14, 22, 0.94)",
            accent: "#6366F1",
            accent_hover: "#4F46E5",
            link: "#818CF8",
            border: "rgba(99, 102, 241, 0.26)",
            sel_bg: "rgba(99, 102, 241, 0.24)",
            hover_bg: "rgba(99, 102, 241, 0.14)",
            grad_soft: "linear-gradient(135deg, #1b1d45 0%, #080814 52%, #000000 100%)",
            grad_vivid: "linear-gradient(135deg, #3730a3 0%, #111129 48%, #000000 100%)",
        },
        "nordic" => ThemeSpec {
            bg_primary: "#2E3440",
            bg_secondary: "#242933",
            bg_tertiary: "#1B1F27",
            bg_surface: "#3B4252",
            bg_input: "rgba(54, 62, 78, 0.90)",
            accent: "#5E81AC",
            accent_hover: "#81A1C1",
            link: "#88C0D0",
            border: "rgba(136, 192, 208, 0.26)",
            sel_bg: "rgba(136, 192, 208, 0.24)",
            hover_bg: "rgba(136, 192, 208, 0.14)",
            grad_soft: "linear-gradient(135deg, #3c5d78 0%, #2b3445 50%, #1b202b 100%)",
            grad_vivid: "linear-gradient(135deg, #4c86a8 0%, #34445e 48%, #1d2533 100%)",
        },
        "emerald_matrix" => ThemeSpec {
            bg_primary: "#0B1914",
            bg_secondary: "#07120E",
            bg_tertiary: "#040A08",
            bg_surface: "#10251D",
            bg_input: "rgba(16, 38, 30, 0.90)",
            accent: "#10B981",
            accent_hover: "#059669",
            link: "#34D399",
            border: "rgba(16, 185, 129, 0.28)",
            sel_bg: "rgba(16, 185, 129, 0.24)",
            hover_bg: "rgba(16, 185, 129, 0.14)",
            grad_soft: "linear-gradient(135deg, #0d593e 0%, #0a291e 50%, #040f0b 100%)",
            grad_vivid: "linear-gradient(135deg, #059669 0%, #0d4a35 48%, #04120d 100%)",
        },
        _ => return None,
    })
}

fn theme_css(id: &str, style: ThemeStyle) -> String {
    match theme_spec(id) {
        Some(spec) => render_theme_css(&spec, style),
        None => String::new(),
    }
}

/// Core layout CSS: 28px Discord-style custom titlebar, bg layer, Streamer Mode blur, and Reduce Motion.
const CORE_SHELL_CSS: &str = r#"
#rustcord-bg-layer {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 0;
  pointer-events: none;
}
#app-mount {
  position: fixed !important;
  top: 28px !important;
  left: 0 !important;
  right: 0 !important;
  bottom: 0 !important;
  height: calc(100vh - 28px) !important;
  width: 100vw !important;
  z-index: 1 !important;
}
#rustcord-titlebar {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  height: 28px;
  z-index: 2147483644;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 0 0 10px;
  background: var(--rc-titlebar-bg, var(--bg-base-tertiary, var(--background-tertiary, #121214)));
  border-bottom: 1px solid var(--rc-titlebar-border, rgba(255, 255, 255, 0.08));
  color: #b5bac1;
  font: 600 11.5px/1 "Segoe UI", system-ui, -apple-system, sans-serif;
  user-select: none;
  -webkit-user-select: none;
}
#rustcord-titlebar .rc-tb-left {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 100%;
  flex: 1;
  min-width: 0;
  cursor: default;
}
#rustcord-titlebar .rc-tb-brand {
  font-weight: 800;
  letter-spacing: 0.7px;
  color: #f2f3f5;
  font-size: 11px;
}
#rustcord-titlebar .rc-tb-meta {
  font-weight: 500;
  color: #b5bac1;
  font-size: 11px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
#rustcord-titlebar .rc-tb-controls {
  display: flex;
  align-items: center;
  height: 100%;
}
#rustcord-titlebar .rc-tb-aot {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 8px;
  cursor: pointer;
  color: #b5bac1;
  font-size: 11px;
}
#rustcord-titlebar .rc-tb-aot:hover {
  background: rgba(255, 255, 255, 0.07);
  color: #fff;
}
#rustcord-titlebar .rc-tb-switch {
  position: relative;
  width: 28px;
  height: 15px;
  border-radius: 99px;
  background: rgba(255, 255, 255, 0.18);
  display: inline-block;
  flex-shrink: 0;
}
#rustcord-titlebar .rc-tb-switch::after {
  content: "";
  position: absolute;
  top: 2px;
  left: 2px;
  width: 11px;
  height: 11px;
  border-radius: 50%;
  background: #e5e7eb;
  transition: transform 0.14s ease, background 0.14s ease;
}
#rustcord-titlebar .rc-tb-aot.active .rc-tb-switch {
  background: #f97316;
}
#rustcord-titlebar .rc-tb-aot.active .rc-tb-switch::after {
  transform: translateX(13px);
  background: #ffffff;
}
#rustcord-titlebar .rc-tb-btn {
  width: 36px;
  height: 28px;
  border: none;
  background: transparent;
  color: #b5bac1;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  padding: 0;
  font-size: 12px;
  outline: none;
}
#rustcord-titlebar .rc-tb-btn svg {
  pointer-events: none;
  display: block;
}
#rustcord-titlebar .rc-tb-btn:hover {
  background: rgba(255, 255, 255, 0.09);
  color: #ffffff;
}
#rustcord-titlebar .rc-tb-btn.rc-tb-close:hover {
  background: #da373c;
  color: #ffffff;
}
html.rc-maximized #rustcord-resize-handles {
  display: none !important;
}

/* Real working Reduce Motion & Disable Blur (targeted, never lags profiles) */
html.rc-reduce-motion {
  scroll-behavior: auto !important;
}
html.rc-reduce-motion button,
html.rc-reduce-motion a,
html.rc-reduce-motion [role="button"],
html.rc-reduce-motion [role="listitem"],
html.rc-reduce-motion [class*="layer_"],
html.rc-reduce-motion [class*="popout_"],
html.rc-reduce-motion [class*="modal_"],
html.rc-reduce-motion [class*="backdrop_"],
html.rc-reduce-motion [class*="menu_"],
html.rc-reduce-motion [class*="tooltip_"],
html.rc-reduce-motion [class*="channel_"],
html.rc-reduce-motion [class*="pill_"],
html.rc-reduce-motion [class*="wrapper_"] {
  animation-duration: 0.001ms !important;
  animation-iteration-count: 1 !important;
  transition-duration: 0.001ms !important;
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
}
"#;

const HIDE_NITRO_CSS: &str = r#"
a[href="/store"],
a[href="/shop"],
button[aria-label*="Gift"],
button[aria-label*="подар"],
button[aria-label*="Подар"],
[class*="upsell"],
[class*="premiumTrial"],
[class*="nitroBanner"] {
  display: none !important;
}
"#;

static EXT_THEMES_CACHE: OnceLock<Mutex<Option<String>>> = OnceLock::new();

pub fn invalidate_external_themes_cache() {
    if let Some(lock) = EXT_THEMES_CACHE.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
}

fn load_external_theme_files() -> String {
    let lock = EXT_THEMES_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(ref cached) = *guard {
            return cached.clone();
        }
    }

    let dir = AppConfig::themes_dir();
    let mut combined = String::new();
    if let Ok(entries) = fs::read_dir(dir) {
        let mut paths: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("css"))
                    .unwrap_or(false)
            })
            .collect();
        paths.sort();
        for p in paths {
            if let Ok(content) = fs::read_to_string(&p) {
                combined.push_str("\n/* ");
                combined.push_str(&p.display().to_string());
                combined.push_str(" */\n");
                combined.push_str(&content);
                combined.push('\n');
            }
        }
    }
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(combined.clone());
    }
    combined
}

pub fn build_combined_css(cfg: &AppConfig) -> String {
    let mut out = String::from(CORE_SHELL_CSS);
    out.push('\n');
    out.push_str(crate::features::FEATURES_CSS);
    out.push('\n');

    let preset = theme_css(&cfg.theme_id, cfg.theme_style);
    if !preset.is_empty() {
        out.push_str(&preset);
        out.push('\n');
    }
    if cfg.hide_nitro_upsells {
        out.push_str(HIDE_NITRO_CSS);
        out.push('\n');
    }
    let ext = load_external_theme_files();
    if !ext.is_empty() {
        out.push_str(&ext);
        out.push('\n');
    }
    if !cfg.custom_css.trim().is_empty() {
        out.push_str("\n/* Custom CSS */\n");
        out.push_str(&cfg.custom_css);
        out.push('\n');
    }
    out
}

/// Initialization script injected on every page load inside the Discord WebView.
#[allow(clippy::too_many_arguments)]
pub fn build_init_script(
    css: &str,
    aggressive_dom: bool,
    show_badge: bool,
    show_red_button: bool,
    reduce_motion: bool,
    always_on_top: bool,
    particle_urls_json: &str,
    pinned_dms_json: &str,
    features_json: &str,
    initial_meta: &str,
) -> String {
    let css_json = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    let meta_json = serde_json::to_string(initial_meta).unwrap_or_else(|_| "\"\"".to_string());
    let agg_js = if aggressive_dom { "true" } else { "false" };
    let badge_js = if show_badge { "true" } else { "false" };
    let red_js = if show_red_button { "true" } else { "false" };
    let rm_js = if reduce_motion { "true" } else { "false" };
    let aot_js = if always_on_top { "true" } else { "false" };
    let features_js = crate::features::build_features_init_script();

    format!(
        r##"
(function() {{
  if (window.__rustcordInit) return;
  window.__rustcordInit = true;
  const STYLE_ID = 'rustcord-theme-style';
  const BG_LAYER_ID = 'rustcord-bg-layer';
  const TITLEBAR_ID = 'rustcord-titlebar';
  const RESIZE_ID = 'rustcord-resize-handles';
  const BADGE_ID = 'rustcord-overlay-badge';
  const RED_BTN_ID = 'rustcord-red-button';
  const SPARK_CANVAS_ID = 'rustcord-spark-canvas';
  const TOAST_ID = 'rustcord-toast';

  window.__rustcordCss = {css_json};
  window.__rustcordMeta = {meta_json};
  window.__rustcordAggressive = {agg_js};
  window.__rustcordShowBadge = {badge_js};
  window.__rustcordShowRedButton = {red_js};
  window.__rustcordReduceMotion = {rm_js};
  window.__rustcordAlwaysOnTop = {aot_js};
  window.__rustcordParticleUrls = {particle_urls_json};
  window.__rustcordParticleImgs = [];
  window.__rustcordPinnedDms = {pinned_dms_json};
  window.__rustcordFeatures = {features_json};

  function preloadParticles(urls) {{
    const prev = window.__rustcordParticleImgs || [];
    for (let i = 0; i < prev.length; i++) {{
      try {{ prev[i].src = ''; }} catch (_) {{}}
    }}
    window.__rustcordParticleUrls = Array.isArray(urls) ? urls : [];
    window.__rustcordParticleImgs = [];
    for (let i = 0; i < window.__rustcordParticleUrls.length; i++) {{
      const img = new Image();
      img.decoding = 'async';
      img.src = window.__rustcordParticleUrls[i];
      window.__rustcordParticleImgs.push(img);
    }}
  }}
  window.__rustcordSetParticles = preloadParticles;
  if (window.__rustcordParticleUrls.length > 0) {{
    preloadParticles(window.__rustcordParticleUrls);
  }}

  function postIpc(msg) {{
    try {{
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(msg);
        return true;
      }}
      if (window.chrome && window.chrome.webview && typeof window.chrome.webview.postMessage === 'function') {{
        window.chrome.webview.postMessage(msg);
        return true;
      }}
    }} catch (_) {{}}
    return false;
  }}

  window.__rustcordApplyReduceMotion = function(enabled) {{
    window.__rustcordReduceMotion = !!enabled;
    const html = document.documentElement;
    if (!html) return;
    if (window.__rustcordReduceMotion) {{
      if (!html.classList.contains('rc-reduce-motion')) html.classList.add('rc-reduce-motion');
      if (!html.classList.contains('reduce-motion')) html.classList.add('reduce-motion');
      if (html.classList.contains('full-motion')) html.classList.remove('full-motion');
    }} else {{
      if (html.classList.contains('rc-reduce-motion')) html.classList.remove('rc-reduce-motion');
      if (html.classList.contains('reduce-motion')) html.classList.remove('reduce-motion');
      if (!html.classList.contains('full-motion')) html.classList.add('full-motion');
    }}
  }};

  window.__rustcordApplyAlwaysOnTop = function(enabled) {{
    window.__rustcordAlwaysOnTop = !!enabled;
    const el = document.getElementById('rc-tb-aot');
    if (el) el.classList.toggle('active', window.__rustcordAlwaysOnTop);
  }};

  window.__rustcordApplyFeatures = function(features) {{
    if (features && typeof features === 'object') {{
      window.__rustcordFeatures = features;
    }}
    const f = window.__rustcordFeatures || {{}};
    const relBtn = document.getElementById('rc-tb-rellog');
    if (relBtn) relBtn.style.display = f.relationship_notifier === false ? 'none' : '';
    const raBtn = document.getElementById('rc-tb-readall');
    if (raBtn) raBtn.style.display = f.read_all === false ? 'none' : '';
    if (typeof window.__rcSyncReadAll === 'function') window.__rcSyncReadAll();
    if (typeof window.__rcSyncPinDms === 'function') window.__rcSyncPinDms();
    if (typeof window.__rcSyncRelNotifier === 'function') window.__rcSyncRelNotifier();
    if (typeof window.__rcSyncProfileActions === 'function') window.__rcSyncProfileActions();
  }};

  window.__rustcordApplyCss = function(cssText) {{
    window.__rustcordCss = cssText;
    const parent = document.head || document.documentElement;
    if (!parent) return;
    let el = document.getElementById(STYLE_ID);
    if (!el) {{
      el = document.createElement('style');
      el.id = STYLE_ID;
      parent.appendChild(el);
    }} else if (parent.lastElementChild !== el) {{
      parent.appendChild(el);
    }}
    if (el.textContent !== cssText) {{
      el.textContent = cssText;
    }}
  }};

  window.__rustcordSetTitleMeta = function(text) {{
    window.__rustcordMeta = text || '';
    const el = document.getElementById('rc-tb-meta');
    if (el) el.textContent = window.__rustcordMeta;
  }};

  window.__rustcordToast = function(msg) {{
    const body = document.body || document.documentElement;
    if (!body) return;
    let t = document.getElementById(TOAST_ID);
    if (!t) {{
      t = document.createElement('div');
      t.id = TOAST_ID;
      t.style.cssText = 'position:fixed;bottom:18px;left:50%;transform:translateX(-50%);z-index:2147483647;background:linear-gradient(135deg,#181110,#251410);border:1px solid #ea580c;color:#fff5eb;padding:9px 16px;border-radius:10px;font:600 12.5px/1.3 "Segoe UI",system-ui,sans-serif;box-shadow:0 8px 28px rgba(0,0,0,0.65),0 0 18px rgba(206,66,43,0.35);pointer-events:none;opacity:0;transition:opacity .18s ease;';
      body.appendChild(t);
    }}
    t.textContent = msg;
    t.style.opacity = '1';
    clearTimeout(window.__rustcordToastTimer);
    window.__rustcordToastTimer = setTimeout(() => {{ t.style.opacity = '0'; }}, 2600);
  }};

  function createStarSvg(sizePx) {{
    const NS = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(NS, 'svg');
    svg.setAttribute('width', String(sizePx));
    svg.setAttribute('height', String(sizePx));
    svg.setAttribute('viewBox', '0 0 100 100');
    svg.setAttribute('fill', 'none');
    svg.style.pointerEvents = 'none';
    svg.style.flexShrink = '0';

    const p1 = document.createElementNS(NS, 'polygon');
    p1.setAttribute('points', '50,11 84,70 16,70');
    p1.setAttribute('stroke', '#f97316');
    p1.setAttribute('stroke-width', '8');
    p1.setAttribute('stroke-linejoin', 'round');

    const p2 = document.createElementNS(NS, 'polygon');
    p2.setAttribute('points', '50,89 84,30 16,30');
    p2.setAttribute('stroke', '#fdba74');
    p2.setAttribute('stroke-width', '8');
    p2.setAttribute('stroke-linejoin', 'round');

    svg.appendChild(p1);
    svg.appendChild(p2);
    return svg;
  }}

  window.__rustcordMaximized = false;

  function createWinIconSvg(kind) {{
    const NS = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(NS, 'svg');
    svg.setAttribute('width', '10');
    svg.setAttribute('height', '10');
    svg.setAttribute('viewBox', '0 0 10 10');
    svg.setAttribute('fill', 'none');
    svg.setAttribute('aria-hidden', 'true');

    if (kind === 'minimize') {{
      const line = document.createElementNS(NS, 'line');
      line.setAttribute('x1', '1');
      line.setAttribute('y1', '5');
      line.setAttribute('x2', '9');
      line.setAttribute('y2', '5');
      line.setAttribute('stroke', 'currentColor');
      line.setAttribute('stroke-width', '1.25');
      svg.appendChild(line);
    }} else if (kind === 'maximize') {{
      const rect = document.createElementNS(NS, 'rect');
      rect.setAttribute('x', '1.25');
      rect.setAttribute('y', '1.25');
      rect.setAttribute('width', '7.5');
      rect.setAttribute('height', '7.5');
      rect.setAttribute('stroke', 'currentColor');
      rect.setAttribute('stroke-width', '1.2');
      svg.appendChild(rect);
    }} else if (kind === 'restore') {{
      const front = document.createElementNS(NS, 'rect');
      front.setAttribute('x', '1.25');
      front.setAttribute('y', '3.0');
      front.setAttribute('width', '5.75');
      front.setAttribute('height', '5.75');
      front.setAttribute('stroke', 'currentColor');
      front.setAttribute('stroke-width', '1.15');
      const back = document.createElementNS(NS, 'path');
      back.setAttribute('d', 'M3.25 3V1.25H8.75V6.75H7');
      back.setAttribute('stroke', 'currentColor');
      back.setAttribute('stroke-width', '1.15');
      svg.appendChild(back);
      svg.appendChild(front);
    }} else {{
      const p = document.createElementNS(NS, 'path');
      p.setAttribute('d', 'M1.75 1.75L8.25 8.25M8.25 1.75L1.75 8.25');
      p.setAttribute('stroke', 'currentColor');
      p.setAttribute('stroke-width', '1.25');
      p.setAttribute('stroke-linecap', 'round');
      svg.appendChild(p);
    }}
    return svg;
  }}

  window.__rustcordSetMaximized = function(isMax) {{
    window.__rustcordMaximized = !!isMax;
    const html = document.documentElement;
    if (html) html.classList.toggle('rc-maximized', window.__rustcordMaximized);
    const maxBtn = document.getElementById('rc-tb-max');
    if (maxBtn) {{
      maxBtn.title = window.__rustcordMaximized
        ? 'Восстановить окно'
        : 'Развернуть на весь экран (F11 — полный экран)';
      maxBtn.textContent = '';
      maxBtn.appendChild(createWinIconSvg(window.__rustcordMaximized ? 'restore' : 'maximize'));
    }}
  }};

  function ensureShellElements() {{
    if (!document.body) return;

    // Dedicated background gradient layer sitting cleanly behind transparent #app-mount
    if (!document.getElementById(BG_LAYER_ID)) {{
      const bg = document.createElement('div');
      bg.id = BG_LAYER_ID;
      document.body.insertBefore(bg, document.body.firstChild);
    }}

    if (!document.getElementById(TITLEBAR_ID)) {{
      const bar = document.createElement('div');
      bar.id = TITLEBAR_ID;

      const left = document.createElement('div');
      left.className = 'rc-tb-left';
      left.appendChild(createStarSvg(15));

      const brand = document.createElement('span');
      brand.className = 'rc-tb-brand';
      brand.textContent = 'RUSTCORD';
      left.appendChild(brand);

      const meta = document.createElement('span');
      meta.id = 'rc-tb-meta';
      meta.className = 'rc-tb-meta';
      meta.textContent = window.__rustcordMeta || '';
      left.appendChild(meta);

      left.addEventListener('mousedown', (e) => {{
        if (e.button === 0 && e.detail === 1) {{
          tbDragState.pending = true;
          tbDragState.x = e.clientX;
          tbDragState.y = e.clientY;
        }} else {{
          tbDragState.pending = false;
        }}
      }});
      left.addEventListener('dblclick', (e) => {{
        tbDragState.pending = false;
        e.preventDefault();
        postIpc('win_maximize');
      }});

      const controls = document.createElement('div');
      controls.className = 'rc-tb-controls';

      // Always-on-top compact toggle slider directly in the titlebar
      const aotWrap = document.createElement('div');
      aotWrap.id = 'rc-tb-aot';
      aotWrap.className = 'rc-tb-aot' + (window.__rustcordAlwaysOnTop ? ' active' : '');
      aotWrap.title = 'Поверх всех окон (Always on Top)';
      const pinSpan = document.createElement('span');
      pinSpan.textContent = '📌';
      const swSpan = document.createElement('span');
      swSpan.className = 'rc-tb-switch';
      aotWrap.appendChild(pinSpan);
      aotWrap.appendChild(swSpan);
      aotWrap.addEventListener('mousedown', (e) => {{
        e.stopPropagation();
      }});
      aotWrap.addEventListener('click', (e) => {{
        e.preventDefault();
        e.stopPropagation();
        const next = !window.__rustcordAlwaysOnTop;
        window.__rustcordApplyAlwaysOnTop(next);
        postIpc(next ? 'win_aot:1' : 'win_aot:0');
        window.__rustcordToast(next ? '📌 Поверх всех окон: ВКЛ' : '📌 Поверх всех окон: ВЫКЛ');
      }});
      controls.appendChild(aotWrap);

      const makeBtn = (label, title, cls, cmd, id, iconKind) => {{
        const b = document.createElement('button');
        b.type = 'button';
        if (id) b.id = id;
        b.className = 'rc-tb-btn' + (cls ? ' ' + cls : '');
        b.title = title;
        if (iconKind) {{
          b.appendChild(createWinIconSvg(iconKind));
        }} else {{
          b.textContent = label;
        }}
        b.addEventListener('mousedown', (e) => {{
          tbDragState.pending = false;
          e.stopPropagation();
        }});
        b.addEventListener('click', (e) => {{
          e.preventDefault();
          e.stopPropagation();
          postIpc(cmd);
        }});
        return b;
      }};

      const relLogBtn = document.createElement('button');
      relLogBtn.type = 'button';
      relLogBtn.id = 'rc-tb-rellog';
      relLogBtn.className = 'rc-tb-btn';
      relLogBtn.title = 'Лог изменений в друзьях и серверах (RelationshipNotifier)';
      relLogBtn.textContent = '🔔';
      if (window.__rustcordFeatures && window.__rustcordFeatures.relationship_notifier === false) {{
        relLogBtn.style.display = 'none';
      }}
      relLogBtn.addEventListener('mousedown', (e) => {{ e.stopPropagation(); }});
      relLogBtn.addEventListener('click', (e) => {{
        e.preventDefault();
        e.stopPropagation();
        if (window.__rustcordToggleRelLog) window.__rustcordToggleRelLog();
      }});
      controls.appendChild(relLogBtn);

      const readAllBtn = document.createElement('button');
      readAllBtn.type = 'button';
      readAllBtn.id = 'rc-tb-readall';
      readAllBtn.className = 'rc-tb-btn';
      readAllBtn.title = 'Прочитать все уведомления (ReadAllNotifications)';
      readAllBtn.textContent = '✓';
      if (window.__rustcordFeatures && window.__rustcordFeatures.read_all === false) {{
        readAllBtn.style.display = 'none';
      }}
      readAllBtn.addEventListener('mousedown', (e) => {{ e.stopPropagation(); }});
      readAllBtn.addEventListener('click', (e) => {{
        e.preventDefault();
        e.stopPropagation();
        if (window.__rustcordReadAll) window.__rustcordReadAll();
      }});
      controls.appendChild(readAllBtn);

      controls.appendChild(makeBtn('⚙', 'Настройки Rustcord (F10)', '', 'open_settings'));
      controls.appendChild(makeBtn('⚡', 'Очистить ОЗУ', '', 'turbo_trim'));
      controls.appendChild(makeBtn('', 'Свернуть в панель задач', '', 'win_minimize', 'rc-tb-min', 'minimize'));
      controls.appendChild(makeBtn('', 'Развернуть на весь экран (F11 — полный экран)', '', 'win_maximize', 'rc-tb-max', window.__rustcordMaximized ? 'restore' : 'maximize'));
      controls.appendChild(makeBtn('', 'Закрыть (Игровой режим / Трей)', 'rc-tb-close', 'win_close', 'rc-tb-close', 'close'));

      bar.appendChild(left);
      bar.appendChild(controls);
      document.body.appendChild(bar);
      window.__rustcordSetMaximized(window.__rustcordMaximized);
    }}

    if (!document.getElementById(RESIZE_ID)) {{
      const wrap = document.createElement('div');
      wrap.id = RESIZE_ID;
      // Keep top/right edges clear of the three 36x28px window buttons so clicks never start resize
      const edges = [
        ['North', 'top:0;left:8px;right:112px;height:3px;cursor:ns-resize;'],
        ['South', 'bottom:0;left:6px;right:6px;height:5px;cursor:ns-resize;'],
        ['West', 'left:0;top:6px;bottom:6px;width:5px;cursor:ew-resize;'],
        ['East', 'right:0;top:28px;bottom:6px;width:5px;cursor:ew-resize;'],
        ['NorthWest', 'top:0;left:0;width:8px;height:8px;cursor:nwse-resize;'],
        ['SouthWest', 'bottom:0;left:0;width:8px;height:8px;cursor:nesw-resize;'],
        ['SouthEast', 'bottom:0;right:0;width:10px;height:10px;cursor:nwse-resize;'],
      ];
      for (const [dir, css] of edges) {{
        const h = document.createElement('div');
        h.style.cssText = 'position:fixed;z-index:2147483645;' + css;
        h.addEventListener('mousedown', (e) => {{
          if (e.button === 0) {{
            e.preventDefault();
            postIpc('win_resize:' + dir);
          }}
        }});
        wrap.appendChild(h);
      }}
      document.body.appendChild(wrap);
    }}
  }}

  // Procedural Web Audio API explosion sound effect (auto-closes AudioContext after idle -> 0 idle RAM)
  let sharedAudioCtx = null;
  let audioCloseTimer = null;
  function playExplosionSound() {{
    try {{
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      if (audioCloseTimer) {{
        clearTimeout(audioCloseTimer);
        audioCloseTimer = null;
      }}
      if (!sharedAudioCtx || sharedAudioCtx.state === 'closed') sharedAudioCtx = new AC();
      const ctx = sharedAudioCtx;
      if (ctx.state === 'suspended') ctx.resume();

      const now = ctx.currentTime;
      const master = ctx.createGain();
      master.gain.setValueAtTime(0.48, now);
      master.connect(ctx.destination);

      // 1. Sub-bass punchy boom (150 Hz -> 22 Hz)
      const osc = ctx.createOscillator();
      const oscGain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(150, now);
      osc.frequency.exponentialRampToValueAtTime(22, now + 0.72);
      oscGain.gain.setValueAtTime(0.95, now);
      oscGain.gain.exponentialRampToValueAtTime(0.001, now + 0.85);
      osc.connect(oscGain);
      oscGain.connect(master);
      osc.start(now);
      osc.stop(now + 0.88);

      // 2. Filtered explosion shockwave noise rumble
      const bufLen = Math.floor(ctx.sampleRate * 1.25);
      const noiseBuf = ctx.createBuffer(1, bufLen, ctx.sampleRate);
      const data = noiseBuf.getChannelData(0);
      for (let i = 0; i < bufLen; i++) {{
        data[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / bufLen, 0.7);
      }}
      const noise = ctx.createBufferSource();
      noise.buffer = noiseBuf;

      const lpf = ctx.createBiquadFilter();
      lpf.type = 'lowpass';
      lpf.frequency.setValueAtTime(2400, now);
      lpf.frequency.exponentialRampToValueAtTime(95, now + 1.15);

      const nGain = ctx.createGain();
      nGain.gain.setValueAtTime(0.85, now);
      nGain.gain.exponentialRampToValueAtTime(0.001, now + 1.2);

      noise.connect(lpf);
      lpf.connect(nGain);
      nGain.connect(master);
      noise.start(now);
      noise.stop(now + 1.22);

      // 3. Sharp spark crackle transient
      const crack = ctx.createBufferSource();
      crack.buffer = noiseBuf;
      const bpf = ctx.createBiquadFilter();
      bpf.type = 'bandpass';
      bpf.frequency.setValueAtTime(1800, now);
      bpf.Q.value = 1.6;
      const cGain = ctx.createGain();
      cGain.gain.setValueAtTime(0.55, now);
      cGain.gain.exponentialRampToValueAtTime(0.001, now + 0.14);
      crack.connect(bpf);
      bpf.connect(cGain);
      cGain.connect(master);
      crack.start(now);
      crack.stop(now + 0.15);

      audioCloseTimer = setTimeout(() => {{
        if (sharedAudioCtx) {{
          try {{ sharedAudioCtx.close(); }} catch (_) {{}}
          sharedAudioCtx = null;
        }}
        audioCloseTimer = null;
      }}, 2000);
    }} catch (_) {{}}
  }}

  // Full-screen massive explosion spark & texture burst engine
  let activeParticles = [];
  let shockwaves = [];
  let flashAlpha = 0;
  let flashX = 0;
  let flashY = 0;
  let animRunning = false;

  let shakeTimer = null;
  function triggerScreenShake() {{
    const root = document.getElementById('app-mount');
    if (!root) return;
    if (shakeTimer) {{
      clearInterval(shakeTimer);
      shakeTimer = null;
    }}
    let step = 0;
    shakeTimer = setInterval(() => {{
      step++;
      if (step > 10) {{
        clearInterval(shakeTimer);
        shakeTimer = null;
        root.style.transform = '';
        return;
      }}
      const mag = (11 - step) * 1.1;
      const sx = (Math.random() - 0.5) * mag * 2;
      const sy = (Math.random() - 0.5) * mag * 2;
      root.style.transform = 'translate(' + sx.toFixed(1) + 'px,' + sy.toFixed(1) + 'px)';
    }}, 22);
  }}

  window.__rustcordBurstSparks = function(originX, originY) {{
    playExplosionSound();
    const body = document.body || document.documentElement;
    if (!body) return;

    let canvas = document.getElementById(SPARK_CANVAS_ID);
    if (!canvas) {{
      canvas = document.createElement('canvas');
      canvas.id = SPARK_CANVAS_ID;
      canvas.style.cssText = 'position:fixed;inset:0;width:100vw;height:100vh;z-index:2147483647;pointer-events:none;';
      body.appendChild(canvas);
    }}
    const dpr = window.__rustcordReduceMotion ? 1 : Math.min(window.devicePixelRatio || 1, 1.5);
    const cw = Math.floor(window.innerWidth * dpr);
    const ch = Math.floor(window.innerHeight * dpr);
    if (canvas.width !== cw || canvas.height !== ch) {{
      canvas.width = cw;
      canvas.height = ch;
    }}

    const ox = typeof originX === 'number' ? originX : window.innerWidth * 0.5;
    const oy = typeof originY === 'number' ? originY : window.innerHeight * 0.55;
    const fullDiag = Math.hypot(window.innerWidth, window.innerHeight);

    flashX = ox;
    flashY = oy;
    flashAlpha = 0.88;
    triggerScreenShake();

    shockwaves.push({{ x: ox, y: oy, r: 24, maxR: fullDiag * 0.96, speed: 10, alpha: 0.98, width: 10, color: '255,237,213' }});
    shockwaves.push({{ x: ox, y: oy, r: 10, maxR: fullDiag * 0.82, speed: 7.5, alpha: 0.92, width: 7, color: '249,115,22' }});
    shockwaves.push({{ x: ox, y: oy, r: 4, maxR: fullDiag * 0.65, speed: 5.5, alpha: 0.85, width: 5, color: '239,68,68' }});

    const loadedImgs = window.__rustcordParticleImgs.filter(im => im.complete && im.naturalWidth > 0);
    const sparkColors = ['#ffffff', '#fef9c3', '#fde047', '#fdba74', '#fb923c', '#f97316', '#ea580c', '#ef4444'];

    for (let i = 0; i < 130; i++) {{
      const angle = Math.random() * Math.PI * 2;
      const speed = 3.2 + Math.random() * 8.5;
      activeParticles.push({{
        kind: 'spark',
        x: ox + (Math.random() - 0.5) * 24,
        y: oy + (Math.random() - 0.5) * 24,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed - 1.2,
        size: 3.0 + Math.random() * 6.0,
        color: sparkColors[Math.floor(Math.random() * sparkColors.length)],
        life: 1.0,
        decay: 0.0045 + Math.random() * 0.0055,
      }});
    }}

    if (loadedImgs.length > 0) {{
      for (let i = 0; i < 55; i++) {{
        const angle = Math.random() * Math.PI * 2;
        const speed = 2.6 + Math.random() * 7.0;
        activeParticles.push({{
          kind: 'img',
          img: loadedImgs[Math.floor(Math.random() * loadedImgs.length)],
          x: ox + (Math.random() - 0.5) * 32,
          y: oy + (Math.random() - 0.5) * 32,
          vx: Math.cos(angle) * speed,
          vy: Math.sin(angle) * speed - 1.5,
          size: 48 + Math.random() * 54,
          rot: Math.random() * Math.PI * 2,
          vrot: (Math.random() - 0.5) * 0.09,
          life: 1.0,
          decay: 0.0038 + Math.random() * 0.0042,
        }});
      }}
    }}

    if (animRunning) return;
    animRunning = true;

    const ctx = canvas.getContext('2d');
    function tick() {{
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, window.innerWidth, window.innerHeight);

      if (flashAlpha > 0.01) {{
        const grad = ctx.createRadialGradient(flashX, flashY, 10, flashX, flashY, fullDiag * 0.72);
        grad.addColorStop(0, 'rgba(255,250,235,' + flashAlpha.toFixed(3) + ')');
        grad.addColorStop(0.28, 'rgba(249,115,22,' + (flashAlpha * 0.68).toFixed(3) + ')');
        grad.addColorStop(0.65, 'rgba(220,38,38,' + (flashAlpha * 0.30).toFixed(3) + ')');
        grad.addColorStop(1, 'rgba(220,38,38,0)');
        ctx.fillStyle = grad;
        ctx.fillRect(0, 0, window.innerWidth, window.innerHeight);
        flashAlpha *= 0.92;
      }} else {{
        flashAlpha = 0;
      }}

      for (let i = shockwaves.length - 1; i >= 0; i--) {{
        const sw = shockwaves[i];
        sw.r += sw.speed;
        sw.alpha *= 0.955;
        ctx.save();
        ctx.beginPath();
        ctx.arc(sw.x, sw.y, sw.r, 0, Math.PI * 2);
        ctx.strokeStyle = 'rgba(' + sw.color + ',' + sw.alpha.toFixed(3) + ')';
        ctx.lineWidth = sw.width * Math.max(0.2, sw.alpha);
        ctx.stroke();
        ctx.restore();
        if (sw.alpha < 0.02 || sw.r > sw.maxR) shockwaves.splice(i, 1);
      }}

      for (let i = activeParticles.length - 1; i >= 0; i--) {{
        const p = activeParticles[i];
        p.x += p.vx;
        p.y += p.vy;
        p.vy += 0.075;
        p.vx *= 0.991;
        p.life -= p.decay;

        if (p.life <= 0) {{
          activeParticles.splice(i, 1);
          continue;
        }}

        ctx.save();
        ctx.globalAlpha = Math.max(0, Math.min(1, p.life));
        if (p.kind === 'spark') {{
          ctx.strokeStyle = p.color;
          ctx.lineWidth = p.size;
          ctx.lineCap = 'round';
          ctx.beginPath();
          ctx.moveTo(p.x, p.y);
          ctx.lineTo(p.x - p.vx * 5.0, p.y - p.vy * 5.0);
          ctx.stroke();
        }} else if (p.kind === 'img' && p.img) {{
          p.rot += p.vrot;
          ctx.translate(p.x, p.y);
          ctx.rotate(p.rot);
          ctx.drawImage(p.img, -p.size / 2, -p.size / 2, p.size, p.size);
        }}
        ctx.restore();
      }}

      if (activeParticles.length > 0 || shockwaves.length > 0 || flashAlpha > 0.01) {{
        requestAnimationFrame(tick);
      }} else {{
        animRunning = false;
        const c = document.getElementById(SPARK_CANVAS_ID);
        if (c) {{
          c.width = 0;
          c.height = 0;
          c.remove();
        }}
      }}
    }}
    requestAnimationFrame(tick);
  }};

  const tbDragState = {{ pending: false, x: 0, y: 0 }};
  let dragState = {{ active: false, moved: false, sx: 0, sy: 0, origR: 14, origB: 14, el: null, size: 34 }};
  function clampFloatingEl(el, size) {{
    if (!el) return;
    const curR = parseFloat(el.style.right);
    const curB = parseFloat(el.style.bottom);
    if (Number.isFinite(curR)) {{
      el.style.right = Math.max(6, Math.min(Math.max(6, window.innerWidth - size - 6), curR)) + 'px';
    }}
    if (Number.isFinite(curB)) {{
      el.style.bottom = Math.max(6, Math.min(Math.max(6, window.innerHeight - size - 34), curB)) + 'px';
    }}
  }}
  window.addEventListener('mousemove', (e) => {{
    if (tbDragState.pending) {{
      if (Math.abs(e.clientX - tbDragState.x) >= 3 || Math.abs(e.clientY - tbDragState.y) >= 3) {{
        tbDragState.pending = false;
        postIpc('win_drag');
      }}
    }}
    if (!dragState.active || !dragState.el) return;
    const dx = dragState.sx - e.clientX;
    const dy = dragState.sy - e.clientY;
    if (Math.abs(dx) > 8 || Math.abs(dy) > 8) dragState.moved = true;
    if (dragState.moved) {{
      dragState.el.style.right = Math.max(6, Math.min(Math.max(6, window.innerWidth - dragState.size - 6), dragState.origR + dx)) + 'px';
      dragState.el.style.bottom = Math.max(6, Math.min(Math.max(6, window.innerHeight - dragState.size - 34), dragState.origB + dy)) + 'px';
    }}
  }}, true);
  window.addEventListener('mouseup', () => {{
    tbDragState.pending = false;
    dragState.active = false;
  }}, true);
  window.addEventListener('blur', () => {{
    tbDragState.pending = false;
    dragState.active = false;
  }});
  window.addEventListener('resize', () => {{
    if (window.innerWidth < 100 || window.innerHeight < 100) return;
    clampFloatingEl(document.getElementById(BADGE_ID), 34);
    clampFloatingEl(document.getElementById(RED_BTN_ID), 108);
  }});

  window.__rustcordSetBadgeVisible = function(visible) {{
    window.__rustcordShowBadge = !!visible;
    const existing = document.getElementById(BADGE_ID);
    if (!visible) {{
      if (existing) existing.remove();
      if (dragState.el === existing) dragState.el = null;
      return;
    }}
    if (existing || !document.body) return;

    const btn = document.createElement('div');
    btn.id = BADGE_ID;
    btn.title = 'Rustcord • ЛКМ: Настройки (F10) | ПКМ: Очистка ОЗУ';
    btn.style.cssText = 'position:fixed;right:14px;bottom:14px;z-index:2147483643;width:34px;height:34px;border-radius:50%;background:radial-gradient(circle at 35% 30%,#2c1712,#100b0a);border:1.5px solid rgba(234,88,12,0.85);box-shadow:0 4px 16px rgba(0,0,0,0.65),0 0 12px rgba(206,66,43,0.4);cursor:pointer;display:flex;align-items:center;justify-content:center;opacity:0.85;user-select:none;';
    btn.appendChild(createStarSvg(20));

    btn.addEventListener('mouseenter', () => {{ btn.style.opacity = '1'; }});
    btn.addEventListener('mouseleave', () => {{ btn.style.opacity = '0.85'; }});

    btn.addEventListener('mousedown', (e) => {{
      if (e.button !== 0) return;
      dragState = {{ active: true, moved: false, sx: e.clientX, sy: e.clientY, origR: parseFloat(btn.style.right) || 14, origB: parseFloat(btn.style.bottom) || 14, el: btn, size: 34 }};
    }});

    btn.addEventListener('click', (e) => {{
      e.preventDefault();
      e.stopPropagation();
      if (dragState.moved) {{ dragState.moved = false; return; }}
      postIpc('open_settings');
    }}, true);

    btn.addEventListener('contextmenu', (e) => {{
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
      postIpc('turbo_trim');
    }}, true);

    document.body.appendChild(btn);
  }};

  window.__rustcordSetRedButtonVisible = function(visible) {{
    window.__rustcordShowRedButton = !!visible;
    const existing = document.getElementById(RED_BTN_ID);
    if (!visible) {{
      if (existing) existing.remove();
      if (dragState.el === existing) dragState.el = null;
      return;
    }}
    if (existing || !document.body) return;

    const wrap = document.createElement('div');
    wrap.id = RED_BTN_ID;
    wrap.title = 'Красная кнопка Rustcord • Жми для взрыва на весь экран со звуком (можно перетаскивать)';
    wrap.style.cssText = 'position:fixed;right:72px;bottom:24px;z-index:2147483642;width:108px;height:108px;border-radius:20px;background:repeating-linear-gradient(135deg,#181514 0,#181514 10px,#eab308 10px,#eab308 20px);padding:7px;box-shadow:0 12px 32px rgba(0,0,0,0.75),inset 0 1px 2px rgba(255,255,255,0.2);cursor:pointer;user-select:none;display:flex;align-items:center;justify-content:center;';

    const housing = document.createElement('div');
    housing.style.cssText = 'width:100%;height:100%;border-radius:14px;background:radial-gradient(circle at 50% 35%,#2b2524,#120e0e);border:2px solid #3f3532;display:flex;align-items:center;justify-content:center;box-shadow:inset 0 4px 10px rgba(0,0,0,0.8);';

    const dome = document.createElement('div');
    dome.style.cssText = 'width:76px;height:76px;border-radius:50%;background:radial-gradient(circle at 35% 28%,#ff6b6b 0%,#dc2626 42%,#991b1b 78%,#450a0a 100%);border:3px solid #7f1d1d;box-shadow:0 8px 0 #5c1010,0 12px 20px rgba(220,38,38,0.5),inset 0 4px 10px rgba(255,255,255,0.45);display:flex;align-items:center;justify-content:center;color:#fff;font:900 11px/1 "Segoe UI",sans-serif;letter-spacing:1.2px;text-shadow:0 1px 4px rgba(0,0,0,0.8);transform:translateY(-3px);';
    dome.textContent = 'LAUNCH';

    housing.appendChild(dome);
    wrap.appendChild(housing);

    wrap.addEventListener('mousedown', (e) => {{
      if (e.button !== 0) return;
      dome.style.transform = 'translateY(3px)';
      dome.style.boxShadow = '0 2px 0 #5c1010,0 4px 14px rgba(239,68,68,0.75),inset 0 4px 10px rgba(255,255,255,0.35)';
      dragState = {{ active: true, moved: false, sx: e.clientX, sy: e.clientY, origR: parseFloat(wrap.style.right) || 72, origB: parseFloat(wrap.style.bottom) || 24, el: wrap, size: 108 }};
    }});

    const releaseDome = () => {{
      dome.style.transform = 'translateY(-3px)';
      dome.style.boxShadow = '0 8px 0 #5c1010,0 12px 20px rgba(220,38,38,0.5),inset 0 4px 10px rgba(255,255,255,0.45)';
    }};
    wrap.addEventListener('mouseup', releaseDome);
    wrap.addEventListener('mouseleave', releaseDome);

    wrap.addEventListener('click', (e) => {{
      e.preventDefault();
      e.stopPropagation();
      if (dragState.moved) {{ dragState.moved = false; return; }}
      const rect = wrap.getBoundingClientRect();
      window.__rustcordBurstSparks(rect.left + rect.width / 2, rect.top + rect.height / 2);
    }}, true);

    document.body.appendChild(wrap);
  }};

  let videoObserver = null;
  function setupVideoObserver() {{
    if (videoObserver || !('IntersectionObserver' in window)) return;
    videoObserver = new IntersectionObserver((entries) => {{
      if (!window.__rustcordAggressive) return;
      for (const entry of entries) {{
        const v = entry.target;
        if (v.srcObject) continue;
        if (!entry.isIntersecting && !v.paused) {{
          try {{ v.pause(); }} catch (_) {{}}
        }}
      }}
    }}, {{ threshold: 0.01 }});
  }}

  window.__rustcordOptimizeRam = function(force) {{
    if (!window.__rustcordAggressive && !force) return;
    setupVideoObserver();
    try {{
      const imgs = document.querySelectorAll('img:not([data-rc-lazy])');
      for (let i = 0; i < imgs.length; i++) {{
        const img = imgs[i];
        img.loading = 'lazy';
        img.decoding = 'async';
        img.setAttribute('data-rc-lazy', '1');
      }}
      const vids = document.querySelectorAll('video');
      for (let i = 0; i < vids.length; i++) {{
        const v = vids[i];
        if (v.srcObject) continue;
        if (videoObserver && !v.getAttribute('data-rc-obs')) {{
          videoObserver.observe(v);
          v.setAttribute('data-rc-obs', '1');
        }}
        if (document.hidden || force) {{
          try {{ v.pause(); v.preload = 'none'; }} catch (_) {{}}
        }}
      }}
    }} catch (_) {{}}
  }};

  // Event-driven unread ping detector for system tray red dot (works even while hidden in tray)
  let lastUnreadState = null;
  function checkUnreadPings() {{
    try {{
      const titleHasPing = /^\(\d+\)/.test(document.title || '');
      const domHasPing = !document.hidden && !!document.querySelector('nav[class*="guilds_"] [class*="numberBadge_"]');
      const hasPing = titleHasPing || domHasPing;
      if (hasPing !== lastUnreadState) {{
        lastUnreadState = hasPing;
        postIpc(hasPing ? 'unread:1' : 'unread:0');
      }}
    }} catch (_) {{}}
  }}

  let observedTitleEl = null;
  let titleObserver = null;
  function attachTitleObserver() {{
    const titleEl = document.querySelector('title');
    if (!titleEl || titleEl === observedTitleEl) return;
    if (titleObserver) {{
      try {{ titleObserver.disconnect(); }} catch (_) {{}}
    }}
    observedTitleEl = titleEl;
    titleObserver = new MutationObserver(checkUnreadPings);
    titleObserver.observe(titleEl, {{ childList: true, characterData: true, subtree: true }});
    checkUnreadPings();
  }}

  function boot() {{
    window.__rustcordApplyCss(window.__rustcordCss);
    window.__rustcordApplyReduceMotion(window.__rustcordReduceMotion);
    ensureShellElements();
    window.__rustcordApplyAlwaysOnTop(window.__rustcordAlwaysOnTop);
    window.__rustcordApplyFeatures(window.__rustcordFeatures);
    window.__rustcordSetBadgeVisible(window.__rustcordShowBadge);
    window.__rustcordSetRedButtonVisible(window.__rustcordShowRedButton);
    window.__rustcordOptimizeRam(false);
    attachTitleObserver();
    checkUnreadPings();
  }}

  if (document.readyState === 'loading') {{
    document.addEventListener('DOMContentLoaded', boot, {{ once: true }});
  }} else {{
    boot();
  }}
  window.addEventListener('load', boot, {{ once: true }});

  setInterval(() => {{
    if (document.hidden) return;
    if (document.head && !document.getElementById(STYLE_ID)) {{
      window.__rustcordApplyCss(window.__rustcordCss);
    }}
    ensureShellElements();
    window.__rustcordApplyReduceMotion(window.__rustcordReduceMotion);
    if (window.__rustcordShowBadge && document.body && !document.getElementById(BADGE_ID)) {{
      window.__rustcordSetBadgeVisible(true);
    }}
    if (window.__rustcordShowRedButton && document.body && !document.getElementById(RED_BTN_ID)) {{
      window.__rustcordSetRedButtonVisible(true);
    }}
    attachTitleObserver();
    checkUnreadPings();
  }}, 5000);

  setInterval(() => {{
    if (window.__rustcordAggressive && !document.hidden) {{
      window.__rustcordOptimizeRam(false);
    }}
  }}, 30000);

  document.addEventListener('visibilitychange', () => {{
    if (document.hidden && window.__rustcordAggressive) {{
      window.__rustcordOptimizeRam(true);
    }}
  }});

  // Hotkeys: F10 toggles Rustcord Settings overlay, F11 toggles Fullscreen, Escape closes Settings or RelLog popup
  window.addEventListener('keydown', function(e) {{
    if (e.key === 'F10') {{
      e.preventDefault();
      e.stopPropagation();
      if (window.__rustcordSettingsOpen && window.__rustcordCloseSettings) {{
        window.__rustcordCloseSettings();
      }} else {{
        postIpc('open_settings');
      }}
    }} else if (e.key === 'F11') {{
      e.preventDefault();
      e.stopPropagation();
      postIpc('win_fullscreen');
    }} else if (e.key === 'Escape') {{
      if (window.__rustcordSettingsOpen && window.__rustcordCloseSettings) {{
        e.preventDefault();
        e.stopPropagation();
        window.__rustcordCloseSettings();
      }} else {{
        const relPop = document.getElementById('rc-rel-log-popup');
        if (relPop) {{
          e.preventDefault();
          e.stopPropagation();
          relPop.remove();
        }}
      }}
    }}
  }}, true);
}})();
{features_js}
"##
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_live_update_script(
    css: &str,
    aggressive_dom: bool,
    show_badge: bool,
    show_red_button: bool,
    reduce_motion: bool,
    always_on_top: bool,
    particle_urls_json: Option<&str>,
    features_json: &str,
) -> String {
    let css_json = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    let agg_js = if aggressive_dom { "true" } else { "false" };
    let badge_js = if show_badge { "true" } else { "false" };
    let red_js = if show_red_button { "true" } else { "false" };
    let rm_js = if reduce_motion { "true" } else { "false" };
    let aot_js = if always_on_top { "true" } else { "false" };
    let particles_call = match particle_urls_json {
        Some(urls) => format!(
            "if (window.__rustcordSetParticles) {{ window.__rustcordSetParticles({urls}); }}"
        ),
        None => String::new(),
    };
    format!(
        r##"(function(){{
  window.__rustcordAggressive = {agg_js};
  if (window.__rustcordApplyFeatures) {{
    window.__rustcordApplyFeatures({features_json});
  }} else {{
    window.__rustcordFeatures = {features_json};
  }}
  if (window.__rustcordApplyCss) {{
    window.__rustcordApplyCss({css_json});
  }} else {{
    var p = document.head || document.documentElement;
    if (p) {{
      var s = document.getElementById('rustcord-theme-style') || document.createElement('style');
      s.id = 'rustcord-theme-style';
      s.textContent = {css_json};
      p.appendChild(s);
    }}
  }}
  if (window.__rustcordApplyReduceMotion) {{ window.__rustcordApplyReduceMotion({rm_js}); }}
  if (window.__rustcordApplyAlwaysOnTop) {{ window.__rustcordApplyAlwaysOnTop({aot_js}); }}
  if (window.__rustcordSetBadgeVisible) {{ window.__rustcordSetBadgeVisible({badge_js}); }}
  {particles_call}
  if (window.__rustcordSetRedButtonVisible) {{ window.__rustcordSetRedButtonVisible({red_js}); }}
  if ({agg_js} && window.__rustcordOptimizeRam) {{ window.__rustcordOptimizeRam(false); }}
}})();"##
    )
}

pub fn build_title_meta_script(meta: &str) -> String {
    let meta_json = serde_json::to_string(meta).unwrap_or_else(|_| "\"\"".to_string());
    format!("if (window.__rustcordSetTitleMeta) window.__rustcordSetTitleMeta({meta_json});")
}

pub fn build_toast_script(msg: &str) -> String {
    let msg_json = serde_json::to_string(msg).unwrap_or_else(|_| "\"\"".to_string());
    format!("if (window.__rustcordToast) window.__rustcordToast({msg_json});")
}

pub fn build_maximized_script(maximized: bool) -> String {
    let flag = if maximized { "true" } else { "false" };
    format!("if (window.__rustcordSetMaximized) window.__rustcordSetMaximized({flag});")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_builtin_themes_render_cleanly() {
        for info in builtin_themes() {
            for style in [ThemeStyle::Solid, ThemeStyle::GradientSoft, ThemeStyle::GradientVivid] {
                let cfg = AppConfig {
                    theme_id: info.id.to_string(),
                    theme_style: style,
                    ..Default::default()
                };
                let css = build_combined_css(&cfg);
                assert!(css.contains("#rustcord-titlebar"));
                if info.supports_style {
                    assert!(css.contains("[class*=\"baseLayer_\"] div[class*=\"sidebar_\"]"));
                }
            }
        }
    }

    #[test]
    fn test_titlebar_window_controls_script() {
        let cfg = AppConfig::default();
        let css = build_combined_css(&cfg);
        assert!(css.contains("html.rc-maximized #rustcord-resize-handles"));

        let js = build_init_script(&css, true, true, false, true, false, "[]", "[]", "{}", "• Stable");
        assert!(js.contains("win_minimize"));
        assert!(js.contains("win_maximize"));
        assert!(js.contains("win_fullscreen"));
        assert!(js.contains("win_close"));
        assert!(js.contains("rc-tb-max"));
        assert!(js.contains("__rustcordSetMaximized"));
        assert_eq!(
            build_maximized_script(true),
            "if (window.__rustcordSetMaximized) window.__rustcordSetMaximized(true);"
        );
        assert_eq!(
            build_maximized_script(false),
            "if (window.__rustcordSetMaximized) window.__rustcordSetMaximized(false);"
        );
    }
}
