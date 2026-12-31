//! Presentation-only localization. Persisted resource values and identifiers stay unchanged.
use crate::{AppWindow, storage::Repository};
use slint::ComponentHandle;
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::OnceLock};

thread_local! {
    static LANGUAGE: Cell<u8> = const { Cell::new(0) };
}

fn translations() -> &'static HashMap<String, String> {
    static VALUES: OnceLock<HashMap<String, String>> = OnceLock::new();
    static FRENCH: OnceLock<HashMap<String, String>> = OnceLock::new();
    if LANGUAGE.with(Cell::get) == 2 {
        FRENCH.get_or_init(|| {
            serde_json::from_str(include_str!("../locales/desktop-fr.json")).unwrap_or_default()
        })
    } else {
        VALUES.get_or_init(|| {
            serde_json::from_str(include_str!("../locales/desktop-de.json")).unwrap_or_default()
        })
    }
}

/// Translate an application-owned message. Untranslated technical details are preserved.
pub(crate) fn text(message: &str) -> String {
    if LANGUAGE.with(Cell::get) != 0 {
        translations()
            .get(message)
            .cloned()
            .unwrap_or_else(|| message.to_owned())
    } else {
        message.to_owned()
    }
}

/// Format application-owned labels without translating the supplied data values.
pub(crate) fn format(message: &str, values: &[String]) -> String {
    let translated = text(message);
    let template = if translated.matches("{}").count() == values.len() {
        translated.as_str()
    } else {
        message
    };
    let mut parts = template.split("{}");
    let mut output = parts.next().unwrap_or_default().to_owned();
    for (part, value) in parts.zip(values) {
        output.push_str(value);
        output.push_str(part);
    }
    output
}

fn apply(language: &str) -> Result<(), slint::SelectBundledTranslationError> {
    slint::select_bundled_translation(language)?;
    LANGUAGE.with(|active| {
        active.set(match language {
            "de" => 1,
            "fr" => 2,
            _ => 0,
        })
    });
    Ok(())
}

/// Bind a saved English/German/French choice after the first Slint component exists.
pub(crate) fn setup(
    window: &AppWindow,
    repository: Rc<std::cell::RefCell<Repository>>,
    real_repository: Rc<std::cell::RefCell<Option<Repository>>>,
) {
    // Slint already selects the system language when initializing the translation bundle.
    // A dedicated translated marker exposes that choice without OS-specific locale calls.
    let marker = window.get_language_marker();
    let system_language = match marker.as_str() {
        "de" => "de",
        "fr" => "fr",
        _ => "en",
    };
    let language = repository
        .borrow()
        .setting("interface_language")
        .filter(|value| matches!(value.as_str(), "en" | "de" | "fr"))
        .unwrap_or_else(|| system_language.into());
    if let Err(error) = apply(&language) {
        crate::show_error(window, &error);
    }
    window.set_language_index(match language.as_str() {
        "de" => 1,
        "fr" => 2,
        _ => 0,
    });
    let weak = window.as_weak();
    window.on_language_changed(move |index| {
        let Some(window) = weak.upgrade() else { return };
        if !matches!(index, 0..=2) {
            return;
        }
        let language = match index {
            1 => "de",
            2 => "fr",
            _ => "en",
        };
        let setting_result = {
            let mut real = real_repository.borrow_mut();
            match real.as_mut() {
                Some(repository) => repository.set_setting("interface_language", language),
                None => repository
                    .borrow()
                    .set_setting("interface_language", language),
            }
        };
        if let Err(error) = setting_result {
            crate::show_error(&window, &error);
            return;
        }
        if let Err(error) = apply(language) {
            crate::show_error(&window, &error);
            return;
        }
        window.set_language_index(index);
        if let Err(error) = crate::workspace::refresh(&window, &repository.borrow()) {
            crate::show_error(&window, &error);
            return;
        }
        crate::show_status(&window, "Language changes are saved immediately.");
    });
}

#[cfg(test)]
mod tests {
    use slint::ComponentHandle;

    #[test]
    fn bundled_language_switches_without_changing_drafts_and_survives_reopen()
    -> Result<(), Box<dyn std::error::Error>> {
        i_slint_backend_testing::init_no_event_loop();
        let path = std::env::temp_dir().join(format!(
            "itgla-language-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        {
            let repository = std::rc::Rc::new(std::cell::RefCell::new(
                crate::storage::Repository::open(path.clone())?,
            ));
            let window = crate::AppWindow::new()?;
            super::setup(
                &window,
                repository.clone(),
                std::rc::Rc::new(std::cell::RefCell::new(None)),
            );
            window.set_editing_name("Settings".into());
            window.set_editing_ip_address("192.0.2.10".into());
            window.invoke_language_changed(1);
            assert_eq!(window.get_language_marker(), "de");
            assert_eq!(window.get_language_index(), 1);
            assert_eq!(window.get_editing_name(), "Settings");
            assert_eq!(window.get_editing_ip_address(), "192.0.2.10");
            assert_eq!(
                repository.borrow().setting("interface_language").as_deref(),
                Some("de")
            );
            window.invoke_language_changed(2);
            assert_eq!(window.get_language_marker(), "fr");
            assert_eq!(window.get_language_index(), 2);
            assert_eq!(
                repository.borrow().setting("interface_language").as_deref(),
                Some("fr")
            );
            window.invoke_language_changed(1);
            window.invoke_language_changed(99);
            assert_eq!(window.get_language_index(), 1);
            window.hide()?;
        }
        {
            let repository = std::rc::Rc::new(std::cell::RefCell::new(
                crate::storage::Repository::open(path.clone())?,
            ));
            let window = crate::AppWindow::new()?;
            super::setup(
                &window,
                repository.clone(),
                std::rc::Rc::new(std::cell::RefCell::new(None)),
            );
            assert_eq!(window.get_language_marker(), "de");
            assert_eq!(window.get_language_index(), 1);
            window.invoke_language_changed(0);
            assert_eq!(window.get_language_marker(), "en");
            assert_eq!(super::text("Settings"), "Settings");
            assert_eq!(
                repository.borrow().setting("interface_language").as_deref(),
                Some("en")
            );
        }
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn translates_only_presentation_and_preserves_unknown_values() {
        super::LANGUAGE.with(|value| value.set(1));
        assert_eq!(super::text("Settings"), "Einstellungen");
        super::LANGUAGE.with(|value| value.set(2));
        assert_eq!(super::text("Settings"), "Paramètres");
        assert_eq!(super::text("customer-db-01"), "customer-db-01");
        super::LANGUAGE.with(|value| value.set(1));
        assert_eq!(
            super::format(
                "Due {} · Contact: {} · {}{}",
                &[
                    "2026-12-31".into(),
                    "Settings {}".into(),
                    "Offen".into(),
                    String::new()
                ]
            ),
            "Fällig 2026-12-31 · Kontakt: Settings {} · Offen"
        );
        super::LANGUAGE.with(|value| value.set(0));
        assert_eq!(super::text("Settings"), "Settings");
    }

    #[test]
    fn preference_does_not_alter_resource_settings() -> Result<(), crate::storage::StorageError> {
        let repository = crate::storage::Repository::in_memory()?;
        repository.set_setting("interface_language", "de")?;
        repository.set_setting("server_default_tags", "production")?;
        assert_eq!(
            repository.setting("interface_language").as_deref(),
            Some("de")
        );
        assert_eq!(
            repository.setting("server_default_tags").as_deref(),
            Some("production")
        );
        repository.set_setting("interface_language", "en")?;
        assert_eq!(
            repository.setting("interface_language").as_deref(),
            Some("en")
        );
        Ok(())
    }
}
