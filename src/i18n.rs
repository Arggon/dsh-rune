//! Message catalogs for DSH Rune: a thin wrapper over the generated
//! rune-i18n catalog (locales/, built by build.rs). English is the source
//! locale; a missing message falls back to it inside rune-i18n.

include!(concat!(env!("OUT_DIR"), "/i18n.rs"));

pub use rune_i18n::Key;

/// The translator every view reads.
pub static I18N: rune_i18n::I18n = rune_i18n::I18n::new(&CATALOG);

/// A catalog key as a constant, for tables of keys.
#[macro_export]
macro_rules! key {
    ($key:literal) => {{
        const KEY: $crate::i18n::Key = $crate::i18n::Key::named($crate::i18n::KEYS, $key);
        KEY
    }};
}

/// The message for a key, checked at compile time: `t!("key")` is the
/// current locale's `&'static str`; `t!("key", name = value)` fills
/// `{{name}}` placeholders and returns a `String`.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::I18N.text($crate::key!($key))
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::I18N.format($crate::key!($key), &[$((stringify!($name), &$value as &dyn ::core::fmt::Display)),+])
    };
}

/// Make the locale with this catalog id (for example `zh`) current.
/// An empty or unknown id falls back to the source (English) locale.
pub fn set_locale(id: &str) -> bool {
    match I18N.find_locale(id) {
        Some(index) => I18N.set_locale(index),
        None => I18N.set_locale(0),
    }
}

/// The supported locale index best matching the system's preferred languages.
pub fn detect_locale() -> usize {
    let preferred = rune_i18n::system_languages();
    I18N.negotiate(preferred.iter().map(String::as_str))
}

/// Activate a saved language choice, or detect from the system when none
/// was saved. Returns whether the active locale is the saved one.
pub fn activate_saved(saved: Option<&str>) -> bool {
    match saved {
        Some(id) if I18N.find_locale(id).is_some() => set_locale(id),
        _ => I18N.set_locale(detect_locale()),
    }
}

/// The current locale's catalog id.
pub fn current_locale_id() -> &'static str {
    I18N.info().id()
}

/// Localized display label for a general-settings cycle value.
///
/// Known stored values map to `settings.values.*`; any other value
/// passes through unchanged so custom or future values stay visible.
pub fn setting_value_label(value: &str) -> String {
    match value {
        "compact" => crate::t!("settings.values.compact").to_string(),
        "standard" => crate::t!("settings.values.standard").to_string(),
        "detailed" => crate::t!("settings.values.detailed").to_string(),
        "verbose" => crate::t!("settings.values.verbose").to_string(),
        "sidebar" => crate::t!("settings.values.sidebar").to_string(),
        "new-tab" => crate::t!("settings.values.new-tab").to_string(),
        "queue" => crate::t!("settings.values.queue").to_string(),
        "steer" => crate::t!("settings.values.steer").to_string(),
        _ => value.to_string(),
    }
}

/// Localized display label for a permission preset id.
///
/// Known preset ids map to `composer.permission.*`; any other id
/// passes through unchanged so custom presets stay visible.
pub fn permission_preset_label(preset: &str) -> String {
    match preset {
        "read-only" => crate::t!("composer.permission.read_only").to_string(),
        "workspace-write" => crate::t!("composer.permission.workspace_write").to_string(),
        "danger-full-access" => crate::t!("composer.permission.full_access").to_string(),
        "ask" => crate::t!("composer.permission.ask").to_string(),
        _ => preset.to_string(),
    }
}

/// Serializes tests that switch the process-global active locale.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    // One sequential test: the active locale is process-global, so the
    // steps must not race each other.
    #[test]
    fn set_locale_switches_catalog_and_unknown_falls_back_to_english() {
        let _guard = TEST_LOCK.lock().expect("locale test lock");
        set_locale("en");
        assert_eq!(crate::t!("language.title"), "Language");
        assert_eq!(crate::t!("settings.general.appearance"), "Appearance");
        set_locale("zh");
        assert_eq!(current_locale_id(), "zh");
        assert_eq!(crate::t!("language.title"), "语言");
        assert_eq!(crate::t!("settings.general.appearance"), "外观");
        set_locale("xx");
        assert_eq!(current_locale_id(), "en");
        assert_eq!(crate::t!("language.title"), "Language");
        assert_eq!(crate::t!("settings.general.accent_index", index = 2), "Accent 2");
        set_locale("zh");
        assert_eq!(crate::t!("settings.general.accent_index", index = 2), "强调色 2");
        set_locale("");
        assert_eq!(current_locale_id(), "en");
        assert_eq!(crate::t!("settings.general.appearance"), "Appearance");
        set_locale("en");
    }

    #[test]
    fn setting_value_label_localizes_known_values_and_passes_unknown_through() {
        let _guard = TEST_LOCK.lock().expect("locale test lock");
        set_locale("en");
        assert_eq!(setting_value_label("compact"), "Compact");
        assert_eq!(setting_value_label("detailed"), "Detailed");
        assert_eq!(setting_value_label("new-tab"), "New tab");
        assert_eq!(setting_value_label("steer"), "Steer");
        assert_eq!(setting_value_label("custom-value"), "custom-value");
        set_locale("zh");
        assert_eq!(setting_value_label("compact"), "紧凑");
        assert_eq!(setting_value_label("detailed"), "详细");
        assert_eq!(setting_value_label("new-tab"), "新标签页");
        assert_eq!(setting_value_label("steer"), "引导");
        assert_eq!(setting_value_label("queue"), "排队");
        assert_eq!(setting_value_label("custom-value"), "custom-value");
        set_locale("en");
    }

    #[test]
    fn permission_preset_label_localizes_known_presets_and_passes_unknown_through() {
        let _guard = TEST_LOCK.lock().expect("locale test lock");
        set_locale("en");
        assert_eq!(permission_preset_label("read-only"), "Read Only");
        assert_eq!(permission_preset_label("workspace-write"), "Workspace Write");
        assert_eq!(permission_preset_label("danger-full-access"), "Full access");
        assert_eq!(permission_preset_label("ask"), "Ask");
        assert_eq!(permission_preset_label("ops-only"), "ops-only");
        set_locale("zh");
        assert_eq!(permission_preset_label("read-only"), "仅可查看");
        assert_eq!(permission_preset_label("workspace-write"), "工作区内修改");
        assert_eq!(permission_preset_label("danger-full-access"), "完全权限");
        assert_eq!(permission_preset_label("ask"), "询问");
        assert_eq!(permission_preset_label("ops-only"), "ops-only");
        set_locale("en");
    }

    #[test]
    fn catalogs_have_identical_nonempty_key_sets() {
        let en: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("../locales/app/en.json")).expect("en catalog");
        let zh: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("../locales/app/zh.json")).expect("zh catalog");
        let en_keys: std::collections::BTreeSet<&str> = en.keys().map(String::as_str).collect();
        let zh_keys: std::collections::BTreeSet<&str> = zh.keys().map(String::as_str).collect();
        assert_eq!(en_keys, zh_keys, "en/zh key sets must match");
        for (keys, catalog, name) in [(&en_keys, &en, "en"), (&zh_keys, &zh, "zh")] {
            for key in keys {
                let value = catalog.get(*key).and_then(serde_json::Value::as_str);
                assert!(value.is_some_and(|v| !v.is_empty()), "{name} key {key} must be a non-empty string");
            }
        }
    }
}
