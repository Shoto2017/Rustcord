pub const FEATURES_CSS: &str = include_str!("ui/features.css");
const CORE_JS: &str = include_str!("ui/features/core.js");
const PIN_DMS_JS: &str = include_str!("ui/features/pin_dms.js");
const REL_NOTIFIER_JS: &str = include_str!("ui/features/relationship_notifier.js");
const PROFILE_ACTIONS_JS: &str = include_str!("ui/features/profile_actions.js");

pub fn build_features_init_script() -> String {
    let mut out = String::with_capacity(
        CORE_JS.len()
            + PIN_DMS_JS.len()
            + REL_NOTIFIER_JS.len()
            + PROFILE_ACTIONS_JS.len()
            + 128,
    );
    out.push_str(CORE_JS);
    out.push('\n');
    out.push_str(PIN_DMS_JS);
    out.push('\n');
    out.push_str(REL_NOTIFIER_JS);
    out.push('\n');
    out.push_str(PROFILE_ACTIONS_JS);
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_features_init_script_contains_core_and_features() {
        let js = build_features_init_script();
        assert!(js.contains("window.__rcCore"));
        assert!(js.contains("tryHarvestAllFluxStores"));
        assert!(js.contains("window.__rcSyncPinDms"));
        assert!(js.contains("window.__rcSyncRelNotifier"));
        assert!(js.contains("window.__rcSyncProfileActions"));
        assert!(!js.contains("__rustcordReadAll"));
    }
}
