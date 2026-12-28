//! Project Fluent (`.ftl`) localization loader for `ItsJustADock`
//! (`en-US` & `id-ID` strict parity, zero hardcoded UI strings).

use std::collections::BTreeSet;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

/// Bundled English (US) Fluent sources.
pub const EN_US_FTL_SOURCES: &[(&str, &str)] = &[
    (
        "common.ftl",
        include_str!("../../../../locales/en-US/common.ftl"),
    ),
    (
        "tray.ftl",
        include_str!("../../../../locales/en-US/tray.ftl"),
    ),
    (
        "debug_overlay.ftl",
        include_str!("../../../../locales/en-US/debug_overlay.ftl"),
    ),
];

/// Bundled Bahasa Indonesia Fluent sources.
pub const ID_ID_FTL_SOURCES: &[(&str, &str)] = &[
    (
        "common.ftl",
        include_str!("../../../../locales/id-ID/common.ftl"),
    ),
    (
        "tray.ftl",
        include_str!("../../../../locales/id-ID/tray.ftl"),
    ),
    (
        "debug_overlay.ftl",
        include_str!("../../../../locales/id-ID/debug_overlay.ftl"),
    ),
];

/// Officially shipped `ItsJustADock` `v1.0` UI locales (`PRD.md` Section 6.4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SupportedLocale {
    /// English (United States) — default fallback locale.
    #[default]
    EnUs,
    /// Bahasa Indonesia.
    IdId,
}

impl SupportedLocale {
    /// Returns the canonical BCP-47 locale tag (`"en-US"` or `"id-ID"`).
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::EnUs => "en-US",
            Self::IdId => "id-ID",
        }
    }

    /// Parses a BCP-47 locale tag into a [`SupportedLocale`], matching primary
    /// language prefixes (`en*` -> `EnUs`, `id*` / legacy `in*` -> `IdId`).
    #[must_use]
    pub fn from_tag(raw: &str) -> Option<Self> {
        let normalized = raw.trim().replace('_', "-").to_ascii_lowercase();
        let primary = normalized.split('-').next().unwrap_or("");
        match primary {
            "en" => Some(Self::EnUs),
            "id" | "in" => Some(Self::IdId),
            _ => None,
        }
    }

    /// Resolves a configured `app.toml` `locale` setting (`"auto"`, `"en-US"`,
    /// `"id-ID"`) against an optional OS locale tag, falling back safely to
    /// [`SupportedLocale::EnUs`].
    #[must_use]
    pub fn resolve(configured: &str, os_locale: Option<&str>) -> Self {
        let trimmed = configured.trim();
        if !trimmed.eq_ignore_ascii_case("auto")
            && let Some(explicit) = Self::from_tag(trimmed)
        {
            return explicit;
        }
        os_locale.and_then(Self::from_tag).unwrap_or(Self::EnUs)
    }

    /// Returns the embedded `(filename, ftl_source)` table for this locale.
    #[must_use]
    pub const fn embedded_sources(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::EnUs => EN_US_FTL_SOURCES,
            Self::IdId => ID_ID_FTL_SOURCES,
        }
    }
}

/// Runtime Project Fluent localizer holding the active locale bundle plus the
/// guaranteed `en-US` fallback bundle.
pub struct Localizer {
    locale: SupportedLocale,
    active: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

impl core::fmt::Debug for Localizer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Localizer")
            .field("locale", &self.locale)
            .finish_non_exhaustive()
    }
}

impl Localizer {
    /// Creates a [`Localizer`] for `locale` with `en-US` fallback.
    #[must_use]
    pub fn new(locale: SupportedLocale) -> Self {
        let active = build_bundle(locale);
        let fallback = build_bundle(SupportedLocale::EnUs);
        Self {
            locale,
            active,
            fallback,
        }
    }

    /// Creates a [`Localizer`] resolved from `app.toml` `locale` and optional OS locale.
    #[must_use]
    pub fn from_config(configured: &str, os_locale: Option<&str>) -> Self {
        Self::new(SupportedLocale::resolve(configured, os_locale))
    }

    /// Returns the currently active [`SupportedLocale`].
    #[must_use]
    pub const fn locale(&self) -> SupportedLocale {
        self.locale
    }

    /// Switches the active locale if different from the current one.
    pub fn set_locale(&mut self, locale: SupportedLocale) {
        if self.locale != locale {
            self.locale = locale;
            self.active = build_bundle(locale);
        }
    }

    /// Formats a simple parameterless message key, falling back to `en-US` and
    /// finally to the key name itself (never panics).
    #[must_use]
    pub fn text(&self, key: &str) -> String {
        self.format_with_args(key, None)
    }

    /// Formats a parameterized message key with `(name, value)` pairs.
    #[must_use]
    pub fn format<'a>(&self, key: &str, pairs: &[(&'a str, FluentValue<'a>)]) -> String {
        let mut args = FluentArgs::with_capacity(pairs.len());
        for (name, value) in pairs {
            args.set(*name, value.clone());
        }
        self.format_with_args(key, Some(&args))
    }

    /// Returns `true` if `key` is defined in the active locale bundle.
    #[must_use]
    pub fn has_key(&self, key: &str) -> bool {
        self.active.has_message(key)
    }

    fn format_with_args(&self, key: &str, args: Option<&FluentArgs<'_>>) -> String {
        if let Some(rendered) = format_in_bundle(&self.active, key, args) {
            return rendered;
        }
        if let Some(rendered) = format_in_bundle(&self.fallback, key, args) {
            return rendered;
        }
        key.to_owned()
    }
}

/// Extracts all top-level Fluent message keys from an `.ftl` document and
/// returns `(keys, syntax_errors)` for strict CI parity verification.
#[must_use]
pub fn parse_ftl_keys(source: &str) -> (BTreeSet<String>, Vec<String>) {
    let mut keys = BTreeSet::new();
    let mut syntax_errors = Vec::new();

    let resource = match FluentResource::try_new(source.to_owned()) {
        Ok(res) => res,
        Err((res, errs)) => {
            for err in errs {
                syntax_errors.push(err.to_string());
            }
            res
        }
    };

    for entry in resource.entries() {
        if let fluent_syntax::ast::Entry::Message(msg) = entry {
            keys.insert(msg.id.name.to_owned());
        }
    }

    (keys, syntax_errors)
}

fn build_bundle(locale: SupportedLocale) -> FluentBundle<FluentResource> {
    let langid = locale
        .tag()
        .parse::<LanguageIdentifier>()
        .unwrap_or_default();
    let mut bundle = FluentBundle::new(vec![langid]);
    // Disable Unicode bidi isolation characters around interpolated variables so
    // native Win32 menu strings and DirectWrite HUD telemetry render cleanly.
    bundle.set_use_isolating(false);

    for (_name, source) in locale.embedded_sources() {
        let resource = match FluentResource::try_new((*source).to_owned()) {
            Ok(res) => res,
            Err((res, _errs)) => res,
        };
        let _ = bundle.add_resource(resource);
    }

    bundle
}

fn format_in_bundle(
    bundle: &FluentBundle<FluentResource>,
    key: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let msg = bundle.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = Vec::new();
    let value = bundle.format_pattern(pattern, args, &mut errors);
    Some(value.into_owned())
}
