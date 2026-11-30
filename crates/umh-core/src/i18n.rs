//! Localization and Internationalization (i18n) Engine for Universal Media Hub.
//!
//! Provides thread-safe translation resolution, BCP 47 locale normalization,
//! variable interpolation, pluralization rules, and tiered fallback cascades.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::RwLock;

/// Represents a standardized BCP 47 language and region tag.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Locale {
    /// Two-letter or three-letter ISO 639 language code (e.g., "en", "es", "de").
    pub language: String,
    /// Optional ISO 3166-1 alpha-2 country/region subtag (e.g., "US", "ES", "DE").
    pub region: Option<String>,
}

impl Locale {
    /// Parses a locale string (e.g. "en-US", "en_US", "de", "es-ES").
    pub fn parse(input: &str) -> Self {
        let clean = input.trim().replace('_', "-");
        let parts: Vec<&str> = clean.split('-').collect();

        if parts.is_empty() || parts[0].is_empty() {
            return Self::en_us();
        }

        let language = parts[0].to_ascii_lowercase();
        let region = if parts.len() > 1 && !parts[1].is_empty() {
            Some(parts[1].to_ascii_uppercase())
        } else {
            None
        };

        Self { language, region }
    }

    /// Canonical English (United States) locale.
    #[must_use]
    pub fn en_us() -> Self {
        Self {
            language: "en".to_string(),
            region: Some("US".to_string()),
        }
    }

    /// Returns the full BCP 47 tag string (e.g. "en-US" or "de").
    #[must_use]
    pub fn tag(&self) -> String {
        match &self.region {
            Some(reg) => format!("{}-{}", self.language, reg),
            None => self.language.clone(),
        }
    }

    /// Returns the base language subtag.
    #[must_use]
    pub fn base_language(&self) -> &str {
        &self.language
    }
}

/// Plural variants for internationalized messages.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PluralForms {
    /// Form used when count is zero.
    pub zero: Option<String>,
    /// Form used when count is exactly one.
    pub one: String,
    /// Form used when count is plural / other.
    pub other: String,
}

/// A collection of translations for a specific locale.
#[derive(Debug, Clone, Default)]
pub struct TranslationCatalog {
    /// Exact key-value message strings.
    pub strings: HashMap<String, String>,
    /// Pluralized message strings.
    pub plurals: HashMap<String, PluralForms>,
}

impl TranslationCatalog {
    /// Creates an empty translation catalog.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a simple message string.
    pub fn insert(&mut self, key: impl Into<String>, template: impl Into<String>) {
        self.strings.insert(key.into(), template.into());
    }

    /// Inserts a pluralized message.
    pub fn insert_plural(
        &mut self,
        key: impl Into<String>,
        zero: Option<&str>,
        one: &str,
        other: &str,
    ) {
        self.plurals.insert(
            key.into(),
            PluralForms {
                zero: zero.map(ToString::to_string),
                one: one.to_string(),
                other: other.to_string(),
            },
        );
    }
}

/// Thread-safe Internationalization Engine managing catalogs and locale fallback cascades.
#[derive(Debug)]
pub struct I18nEngine {
    catalogs: RwLock<HashMap<String, TranslationCatalog>>,
    default_locale: Locale,
}

impl Default for I18nEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl I18nEngine {
    /// Initializes an i18n engine with bundled core catalogs (en-US, es-ES, de-DE, fr-FR, ja-JP).
    #[must_use]
    pub fn new() -> Self {
        let engine = Self {
            catalogs: RwLock::new(HashMap::new()),
            default_locale: Locale::en_us(),
        };

        engine.preload_core_catalogs();
        engine
    }

    /// Registers a translation catalog for a given locale tag.
    pub fn register_catalog(&self, locale_tag: &str, catalog: TranslationCatalog) {
        let normalized = Locale::parse(locale_tag).tag();
        if let Ok(mut lock) = self.catalogs.write() {
            lock.insert(normalized, catalog);
        }
    }

    /// Translates a key for a requested locale, interpolating parameters.
    ///
    /// # Fallback Cascade
    /// 1. Requested exact locale (e.g. "es-MX")
    /// 2. Base language (e.g. "es")
    /// 3. Default system locale ("en-US")
    /// 4. Raw key as final fallback
    pub fn translate(&self, locale_tag: &str, key: &str, params: &[(&str, &str)]) -> String {
        let requested = Locale::parse(locale_tag);

        if let Ok(lock) = self.catalogs.read() {
            // 1. Try exact requested tag (e.g. "es-ES")
            if let Some(template) = lock.get(&requested.tag()).and_then(|c| c.strings.get(key)) {
                return interpolate(template, params);
            }

            // 2. Try base language (e.g. "es")
            if let Some(template) = lock
                .get(requested.base_language())
                .and_then(|c| c.strings.get(key))
            {
                return interpolate(template, params);
            }

            // 3. Try default locale ("en-US")
            if let Some(template) = lock
                .get(&self.default_locale.tag())
                .and_then(|c| c.strings.get(key))
            {
                return interpolate(template, params);
            }
        }

        // 4. Return raw key if completely unresolved
        interpolate(key, params)
    }

    /// Translates a pluralized key based on item count.
    pub fn translate_plural(
        &self,
        locale_tag: &str,
        key: &str,
        count: usize,
        params: &[(&str, &str)],
    ) -> String {
        let requested = Locale::parse(locale_tag);
        let count_str = count.to_string();
        let mut full_params: Vec<(&str, &str)> = Vec::from(params);
        full_params.push(("count", &count_str));

        if let Ok(lock) = self.catalogs.read() {
            let resolve_plural = |cat: &TranslationCatalog| -> Option<String> {
                cat.plurals.get(key).map(|forms| {
                    if count == 0 && forms.zero.is_some() {
                        forms.zero.as_deref().unwrap_or(&forms.other)
                    } else if count == 1 {
                        &forms.one
                    } else {
                        &forms.other
                    }
                    .to_string()
                })
            };

            // 1. Exact locale
            if let Some(cat) = lock.get(&requested.tag()) {
                if let Some(template) = resolve_plural(cat) {
                    return interpolate(&template, &full_params);
                }
            }

            // 2. Base language
            if let Some(cat) = lock.get(requested.base_language()) {
                if let Some(template) = resolve_plural(cat) {
                    return interpolate(&template, &full_params);
                }
            }

            // 3. Default locale
            if let Some(cat) = lock.get(&self.default_locale.tag()) {
                if let Some(template) = resolve_plural(cat) {
                    return interpolate(&template, &full_params);
                }
            }
        }

        format!("{key} ({count})")
    }

    /// Lists all currently registered locale tags.
    #[must_use]
    pub fn supported_locales(&self) -> Vec<String> {
        if let Ok(lock) = self.catalogs.read() {
            let mut list: Vec<String> = lock.keys().cloned().collect();
            list.sort();
            list
        } else {
            vec![self.default_locale.tag()]
        }
    }

    /// Preloads standard system core messages across supported languages.
    fn preload_core_catalogs(&self) {
        // --- English (en-US) ---
        let mut en = TranslationCatalog::new();
        en.insert("system.ready", "Universal Media Hub is online and ready.");
        en.insert(
            "system.storage_root_online",
            "Storage root '{name}' is mounted and online.",
        );
        en.insert(
            "system.device_paired",
            "Device '{device}' was successfully paired.",
        );
        en.insert(
            "system.error_not_found",
            "The requested resource '{id}' was not found.",
        );
        en.insert_plural(
            "media.movies_count",
            Some("No movies in library"),
            "1 movie in library",
            "{count} movies in library",
        );
        en.insert_plural(
            "media.episodes_count",
            Some("No episodes available"),
            "1 episode available",
            "{count} episodes available",
        );

        // --- Spanish (es-ES) ---
        let mut es = TranslationCatalog::new();
        es.insert("system.ready", "Universal Media Hub está en línea y listo.");
        es.insert(
            "system.storage_root_online",
            "La raíz de almacenamiento '{name}' está montada y en línea.",
        );
        es.insert(
            "system.device_paired",
            "El dispositivo '{device}' se ha emparejado correctamente.",
        );
        es.insert(
            "system.error_not_found",
            "No se encontró el recurso solicitado '{id}'.",
        );
        es.insert_plural(
            "media.movies_count",
            Some("No hay películas en la biblioteca"),
            "1 película en la biblioteca",
            "{count} películas en la biblioteca",
        );

        // --- German (de-DE) ---
        let mut de = TranslationCatalog::new();
        de.insert("system.ready", "Universal Media Hub ist online und bereit.");
        de.insert(
            "system.storage_root_online",
            "Speicher-Root '{name}' ist eingebunden und online.",
        );
        de.insert(
            "system.device_paired",
            "Gerät '{device}' wurde erfolgreich gekoppelt.",
        );
        de.insert(
            "system.error_not_found",
            "Die angeforderte Ressource '{id}' wurde nicht gefunden.",
        );
        de.insert_plural(
            "media.movies_count",
            Some("Keine Filme in der Bibliothek"),
            "1 Film in der Bibliothek",
            "{count} Filme in der Bibliothek",
        );

        // --- French (fr-FR) ---
        let mut fr = TranslationCatalog::new();
        fr.insert("system.ready", "Universal Media Hub est en ligne et prêt.");
        fr.insert(
            "system.storage_root_online",
            "La racine de stockage '{name}' est montée et en ligne.",
        );
        fr.insert(
            "system.device_paired",
            "L'appareil '{device}' a été associé avec succès.",
        );
        fr.insert(
            "system.error_not_found",
            "La ressource demandée '{id}' est introuvable.",
        );

        // --- Japanese (ja-JP) ---
        let mut ja = TranslationCatalog::new();
        ja.insert(
            "system.ready",
            "Universal Media Hub はオンラインで準備完了です。",
        );
        ja.insert(
            "system.storage_root_online",
            "ストレージルート '{name}' がマウントされ、オンラインです。",
        );
        ja.insert(
            "system.device_paired",
            "デバイス '{device}' が正常にペアリングされました。",
        );

        if let Ok(mut lock) = self.catalogs.write() {
            lock.insert("en-US".to_string(), en);
            lock.insert("es-ES".to_string(), es);
            lock.insert("de-DE".to_string(), de);
            lock.insert("fr-FR".to_string(), fr);
            lock.insert("ja-JP".to_string(), ja);
        }
    }
}

/// Helper function to interpolate parameters formatted as `{param_name}` in templates.
fn interpolate(template: &str, params: &[(&str, &str)]) -> String {
    let mut result = template.to_string();
    for (k, v) in params {
        let needle = format!("{{{k}}}");
        result = result.replace(&needle, v);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locale_parsing() {
        let loc1 = Locale::parse("en-US");
        assert_eq!(loc1.language, "en");
        assert_eq!(loc1.region, Some("US".to_string()));
        assert_eq!(loc1.tag(), "en-US");

        let loc2 = Locale::parse("es_ES");
        assert_eq!(loc2.language, "es");
        assert_eq!(loc2.region, Some("ES".to_string()));
        assert_eq!(loc2.tag(), "es-ES");

        let loc3 = Locale::parse("de");
        assert_eq!(loc3.language, "de");
        assert_eq!(loc3.region, None);
        assert_eq!(loc3.tag(), "de");
    }

    #[test]
    fn test_translation_and_interpolation() {
        let engine = I18nEngine::new();

        // English default
        let msg_en = engine.translate(
            "en-US",
            "system.storage_root_online",
            &[("name", "MediaDrive1")],
        );
        assert_eq!(msg_en, "Storage root 'MediaDrive1' is mounted and online.");

        // Spanish translation
        let msg_es = engine.translate(
            "es-ES",
            "system.storage_root_online",
            &[("name", "DiscoMedia1")],
        );
        assert_eq!(
            msg_es,
            "La raíz de almacenamiento 'DiscoMedia1' está montada y en línea."
        );

        // German translation
        let msg_de = engine.translate(
            "de-DE",
            "system.device_paired",
            &[("device", "Wohnzimmer TV")],
        );
        assert_eq!(msg_de, "Gerät 'Wohnzimmer TV' wurde erfolgreich gekoppelt.");
    }

    #[test]
    fn test_fallback_cascade() {
        let engine = I18nEngine::new();

        // es-MX does not exist directly, should fall back to en-US or base language
        let msg_fallback = engine.translate("es-MX", "system.ready", &[]);
        // Since es-ES is registered but not es-MX, fallback to en-US gives English ready
        assert!(msg_fallback.contains("Universal Media Hub"));

        // Unresolved key falls back to raw key with interpolation
        let raw = engine.translate("en-US", "custom.greeting.{user}", &[("user", "Alice")]);
        assert_eq!(raw, "custom.greeting.Alice");
    }

    #[test]
    fn test_pluralization() {
        let engine = I18nEngine::new();

        let zero = engine.translate_plural("en-US", "media.movies_count", 0, &[]);
        assert_eq!(zero, "No movies in library");

        let one = engine.translate_plural("en-US", "media.movies_count", 1, &[]);
        assert_eq!(one, "1 movie in library");

        let many = engine.translate_plural("en-US", "media.movies_count", 42, &[]);
        assert_eq!(many, "42 movies in library");
    }
}
