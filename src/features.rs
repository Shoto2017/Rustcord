pub const FEATURES_CSS: &str = include_str!("ui/features.css");
const CORE_JS: &str = include_str!("ui/features/core.js");
const READ_ALL_JS: &str = include_str!("ui/features/read_all.js");
const PIN_DMS_JS: &str = include_str!("ui/features/pin_dms.js");
const REL_NOTIFIER_JS: &str = include_str!("ui/features/relationship_notifier.js");
const PROFILE_ACTIONS_JS: &str = include_str!("ui/features/profile_actions.js");

pub fn build_features_init_script() -> String {
    let mut out = String::with_capacity(
        CORE_JS.len()
            + READ_ALL_JS.len()
            + PIN_DMS_JS.len()
            + REL_NOTIFIER_JS.len()
            + PROFILE_ACTIONS_JS.len()
            + 128,
    );
    out.push_str(CORE_JS);
    out.push('\n');
    out.push_str(READ_ALL_JS);
    out.push('\n');
    out.push_str(PIN_DMS_JS);
    out.push('\n');
    out.push_str(REL_NOTIFIER_JS);
    out.push('\n');
    out.push_str(PROFILE_ACTIONS_JS);
    out.push('\n');
    out
}
