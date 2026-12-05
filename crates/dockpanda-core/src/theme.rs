//! The look a connected web app sets for the DockPanda shell: a color mode,
//! CSS custom property overrides and an optional stylesheet. The shell applies
//! it as data (inline variables and one `<style>` element), so everything that
//! is stored is validated here, once, before it can reach a page.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

/// Most tokens one theme may carry.
pub const MAX_THEME_TOKENS: usize = 128;
/// Longest token name after the leading `--`.
const MAX_TOKEN_NAME_BODY: usize = 48;
/// Longest token value, in characters.
pub const MAX_TOKEN_VALUE_CHARS: usize = 200;
/// Largest custom stylesheet, in bytes (32 KB).
pub const MAX_THEME_CSS_BYTES: usize = 32 * 1024;

/// Which color scheme the shell uses; `system` follows the OS preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

/// The stored theme. `PUT /v1/theme` replaces it as a whole.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    #[serde(default)]
    pub mode: ThemeMode,
    /// CSS custom properties of the shell, such as `--accent`, to their values.
    #[serde(default)]
    pub tokens: BTreeMap<String, String>,
    /// Extra stylesheet, applied through a single `<style>` element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ThemeError {
    #[error("a theme may have at most 128 tokens")]
    TooManyTokens,
    #[error("token names must match ^--[a-z0-9-]{{1,48}}$: {0:?}")]
    InvalidTokenName(String),
    #[error("the value of {0} must be 1 to 200 characters")]
    InvalidTokenLength(String),
    #[error("the value of {0} contains a forbidden construct")]
    ForbiddenTokenValue(String),
    #[error("css must be at most 32768 bytes")]
    CssTooLarge,
    #[error("css contains a forbidden construct: {0}")]
    ForbiddenCss(&'static str),
}

/// Constructs that can load or run something from a token value or a
/// stylesheet. Matched case-insensitively.
const FORBIDDEN_FRAGMENTS: [&str; 5] = ["@import", "expression(", "image-set(", "src(", "</style"];

fn valid_token_name(name: &str) -> bool {
    let Some(body) = name.strip_prefix("--") else {
        return false;
    };
    (1..=MAX_TOKEN_NAME_BODY).contains(&body.len())
        && body
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// What `url(` may point at: an inline image or a fragment of the document.
/// Anything else (a host, a scheme, a relative path) is a request the page
/// could make on the user's behalf.
fn url_targets_are_local(lower: &str) -> bool {
    lower.match_indices("url(").all(|(at, _)| {
        let target = lower[at + 4..].trim_start();
        let target = target.strip_prefix(['"', '\'']).unwrap_or(target);
        target.starts_with("data:image/") || target.starts_with('#')
    })
}

fn validate_token_value(name: &str, value: &str) -> Result<(), ThemeError> {
    if value.trim().is_empty() || value.chars().count() > MAX_TOKEN_VALUE_CHARS {
        return Err(ThemeError::InvalidTokenLength(name.to_owned()));
    }
    let lower = value.to_ascii_lowercase();
    let bad = value
        .chars()
        .any(|c| matches!(c, ';' | '{' | '}' | '\\') || c.is_control())
        || lower.contains("url(")
        || FORBIDDEN_FRAGMENTS.iter().any(|part| lower.contains(part));
    if bad {
        return Err(ThemeError::ForbiddenTokenValue(name.to_owned()));
    }
    Ok(())
}

fn validate_css(css: &str) -> Result<(), ThemeError> {
    if css.len() > MAX_THEME_CSS_BYTES {
        return Err(ThemeError::CssTooLarge);
    }
    // A backslash could spell a forbidden word through a CSS escape.
    if css.contains('\\') {
        return Err(ThemeError::ForbiddenCss("backslash escapes"));
    }
    let lower = css.to_ascii_lowercase();
    if let Some(part) = FORBIDDEN_FRAGMENTS
        .iter()
        .find(|part| lower.contains(*part))
    {
        return Err(ThemeError::ForbiddenCss(part));
    }
    if !url_targets_are_local(&lower) {
        return Err(ThemeError::ForbiddenCss(
            "url() to anything but an inline image",
        ));
    }
    Ok(())
}

impl Theme {
    pub fn validate(&self) -> Result<(), ThemeError> {
        if self.tokens.len() > MAX_THEME_TOKENS {
            return Err(ThemeError::TooManyTokens);
        }
        for (name, value) in &self.tokens {
            if !valid_token_name(name) {
                return Err(ThemeError::InvalidTokenName(name.clone()));
            }
            validate_token_value(name, value)?;
        }
        if let Some(css) = &self.css {
            validate_css(css)?;
        }
        Ok(())
    }

    /// Blank `css` is the same as none, so a stored theme has one spelling.
    pub fn normalized(mut self) -> Self {
        if self.css.as_deref().is_some_and(|css| css.trim().is_empty()) {
            self.css = None;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(tokens: &[(&str, &str)], css: Option<&str>) -> Theme {
        Theme {
            mode: ThemeMode::Dark,
            tokens: tokens
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            css: css.map(str::to_owned),
        }
    }

    #[test]
    fn a_plain_theme_is_valid_and_the_default_is_system_with_nothing_set() {
        let ok = theme(
            &[("--accent", "#ff6600"), ("--bg", "rgb(10 10 12 / 0.9)")],
            Some(".rail { border-radius: 12px; }"),
        );
        assert_eq!(ok.validate(), Ok(()));
        let default = Theme::default();
        assert_eq!(default.mode, ThemeMode::System);
        assert!(default.tokens.is_empty() && default.css.is_none());
        assert_eq!(default.validate(), Ok(()));
    }

    #[test]
    fn token_names_must_be_lowercase_custom_properties() {
        for name in [
            "accent", "-accent", "--", "--Accent", "--a_b", "--a b", "--ünï",
        ] {
            assert!(
                matches!(
                    theme(&[(name, "red")], None).validate(),
                    Err(ThemeError::InvalidTokenName(_))
                ),
                "{name}"
            );
        }
        let longest = format!("--{}", "a".repeat(48));
        assert_eq!(theme(&[(&longest, "red")], None).validate(), Ok(()));
        let too_long = format!("--{}", "a".repeat(49));
        assert!(theme(&[(&too_long, "red")], None).validate().is_err());
    }

    #[test]
    fn token_count_is_capped() {
        let mut full = Theme::default();
        for index in 0..MAX_THEME_TOKENS {
            full.tokens.insert(format!("--t{index}"), "1".into());
        }
        assert_eq!(full.validate(), Ok(()));
        full.tokens.insert("--one-more".into(), "1".into());
        assert_eq!(full.validate(), Err(ThemeError::TooManyTokens));
    }

    #[test]
    fn token_values_reject_dangerous_constructs_and_bad_lengths() {
        for value in [
            "red; color: blue",
            "red}",
            "{red",
            "url(https://evil.example.com/a.png)",
            "URL( data:image/png;base64,AAAA )",
            "@import 'x'",
            "@IMPORT url(x)",
            "expression(alert(1))",
            "ExPrEsSiOn(1)",
            "image-set('https://evil.example.com/a.png' 1x)",
            "u\\72l(x)",
            "line\nbreak",
            "   ",
            "",
        ] {
            assert!(
                theme(&[("--x", value)], None).validate().is_err(),
                "{value:?}"
            );
        }
        let exact = "a".repeat(MAX_TOKEN_VALUE_CHARS);
        assert_eq!(theme(&[("--x", &exact)], None).validate(), Ok(()));
        let over = "a".repeat(MAX_TOKEN_VALUE_CHARS + 1);
        assert!(matches!(
            theme(&[("--x", &over)], None).validate(),
            Err(ThemeError::InvalidTokenLength(_))
        ));
        // The limit counts characters, not bytes.
        let wide = "é".repeat(MAX_TOKEN_VALUE_CHARS);
        assert_eq!(theme(&[("--x", &wide)], None).validate(), Ok(()));
    }

    #[test]
    fn css_rejects_imports_external_urls_and_style_breakouts() {
        for css in [
            "@import url(https://evil.example.com/x.css);",
            "@Import 'x.css';",
            "body{background:url(https://evil.example.com/a.png)}",
            "body{background:url('//evil.example.com/a.png')}",
            "body{background:url( \"http://evil.example.com/a.png\" )}",
            "body{background:url(relative.png)}",
            "body{background:image-set('a.png' 1x)}",
            "@font-face{src:url(https://evil.example.com/f.woff2)}",
            "a{}</style><script>alert(1)</script>",
            "a{}</STYLE>",
            "a{width:expression(alert(1))}",
            "a{content:\"\\75rl(x)\"}",
        ] {
            assert!(
                matches!(
                    theme(&[], Some(css)).validate(),
                    Err(ThemeError::ForbiddenCss(_))
                ),
                "{css}"
            );
        }
    }

    #[test]
    fn css_allows_inline_images_fragments_and_is_capped_at_32_kb() {
        let ok = "a{background:url(data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=)}\
                  b{fill:url(#gradient)}c{background:url('data:image/png;base64,AAAA')}";
        assert_eq!(theme(&[], Some(ok)).validate(), Ok(()));
        let exact = format!("/*{}*/", "a".repeat(MAX_THEME_CSS_BYTES - 4));
        assert_eq!(exact.len(), MAX_THEME_CSS_BYTES);
        assert_eq!(theme(&[], Some(&exact)).validate(), Ok(()));
        let over = format!("{exact} ");
        assert_eq!(
            theme(&[], Some(&over)).validate(),
            Err(ThemeError::CssTooLarge)
        );
    }

    #[test]
    fn serde_round_trips_and_rejects_unknown_fields_and_modes() {
        let json = r##"{"mode":"light","tokens":{"--accent":"#123456"},"css":"a{}"}"##;
        let parsed: Theme = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.mode, ThemeMode::Light);
        assert_eq!(serde_json::to_string(&parsed).unwrap(), json);
        let bare: Theme = serde_json::from_str("{}").unwrap();
        assert_eq!(bare, Theme::default());
        assert_eq!(
            serde_json::to_string(&bare).unwrap(),
            r#"{"mode":"system","tokens":{}}"#
        );
        assert!(serde_json::from_str::<Theme>(r#"{"mode":"sepia"}"#).is_err());
        assert!(serde_json::from_str::<Theme>(r#"{"colors":{}}"#).is_err());
        assert!(serde_json::from_str::<Theme>(r#"{"tokens":{"--a":1}}"#).is_err());
    }

    #[test]
    fn blank_css_is_stored_as_none() {
        let normalized = theme(&[], Some("  \n")).normalized();
        assert_eq!(normalized.css, None);
        let kept = theme(&[], Some("a{}")).normalized();
        assert_eq!(kept.css.as_deref(), Some("a{}"));
    }

    #[test]
    fn a_stored_theme_survives_a_state_reload_and_old_files_still_load() {
        use crate::{PersistedState, Store};
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        let mut state = store.load().unwrap();
        assert!(state.theme.is_none());
        let raw = std::fs::read_to_string(store.path()).unwrap();
        assert!(!raw.contains("theme"), "an unset theme is not written");
        state.theme = Some(theme(&[("--accent", "#ff6600")], Some("a{}")));
        store.save(&state).unwrap();
        let reloaded = store.load().unwrap();
        assert_eq!(reloaded.theme, state.theme);
        let mut json = serde_json::to_value(&PersistedState::default()).unwrap();
        json.as_object_mut().unwrap().remove("theme");
        let old: PersistedState = serde_json::from_value(json).unwrap();
        assert!(old.theme.is_none());
    }
}
