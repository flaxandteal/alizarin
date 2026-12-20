//! Language configuration for type coercion.

use std::sync::RwLock;

/// Default language when none is set
pub const DEFAULT_LANGUAGE: &str = "en";

lazy_static::lazy_static! {
    /// Global current language setting
    static ref CURRENT_LANGUAGE: RwLock<Option<String>> = RwLock::new(None);
}

/// Get the current language, defaulting to "en" if not set.
pub fn get_current_language() -> String {
    CURRENT_LANGUAGE
        .read()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_else(|| DEFAULT_LANGUAGE.to_string())
}

/// Set the current language.
pub fn set_current_language(lang: &str) {
    if let Ok(mut guard) = CURRENT_LANGUAGE.write() {
        *guard = Some(lang.to_string());
    }
}

lazy_static::lazy_static! {
    /// The languages descriptors are computed in (Arches' `settings.LANGUAGES`)
    static ref DESCRIPTOR_LANGUAGES: RwLock<Vec<String>> =
        RwLock::new(vec![DEFAULT_LANGUAGE.to_string()]);
}

/// The languages descriptors are computed in, `["en"]` unless set. A resource
/// whose descriptors already hold others has those computed too, so none is
/// lost on a round trip.
pub fn get_descriptor_languages() -> Vec<String> {
    DESCRIPTOR_LANGUAGES
        .read()
        .map(|guard| guard.clone())
        .unwrap_or_else(|_| vec![DEFAULT_LANGUAGE.to_string()])
}

/// Set the languages descriptors are computed in. Refuses an empty list, a
/// blank code, and `slug` or `point`, which are descriptors' own keys.
pub fn set_descriptor_languages(languages: Vec<String>) -> Result<(), String> {
    if languages.is_empty() {
        return Err("Descriptors need at least one language".to_string());
    }
    if let Some(bad) = languages
        .iter()
        .find(|l| l.trim().is_empty() || l.as_str() == "slug" || l.as_str() == "point")
    {
        return Err(format!(
            "'{bad}' is not a language descriptors can be kept in"
        ));
    }
    let mut guard = DESCRIPTOR_LANGUAGES
        .write()
        .map_err(|_| "Descriptor languages are unavailable".to_string())?;
    *guard = languages;
    Ok(())
}
