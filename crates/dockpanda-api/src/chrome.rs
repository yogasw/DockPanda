//! The header Panda draws inside a panel's own webview (`chrome` on panel open): the script the host injects,
//! and the parser for the calls that script makes back to the host. Pure text in and out, so both are testable.

use super::PanelChrome;
use serde_json::Value;

const TEMPLATE: &str = include_str!("chrome.js");
/// Scheme of the URL the header hands to `window.open`; the host consumes it like a bridge call.
const SCHEME_PREFIX: &str = "dockpanda-chrome:";
const MAX_CALL_URL: usize = 4096;

/// What the header asks of the host.
#[derive(Debug, Clone, PartialEq)]
pub struct ChromeCall {
    pub nonce: String,
    pub op: String,
    pub args: Value,
}

/// Reads a header call. `None` when the URL is not one or is malformed.
pub fn parse_chrome_call(url: &str) -> Option<ChromeCall> {
    if url.len() > MAX_CALL_URL {
        return None;
    }
    let rest = url.strip_prefix(SCHEME_PREFIX)?;
    let parsed = url::Url::parse(&format!("http://chrome/{rest}")).ok()?;
    let (mut nonce, mut op, mut args) = (None, None, None);
    for (key, value) in parsed.query_pairs() {
        match key.as_ref() {
            "n" => nonce = Some(value.into_owned()),
            "op" => op = Some(value.into_owned()),
            "a" => args = serde_json::from_str::<Value>(&value).ok(),
            _ => {}
        }
    }
    Some(ChromeCall {
        nonce: nonce?,
        op: op.filter(|op| !op.is_empty() && op.len() <= 32)?,
        args: args.unwrap_or(Value::Null),
    })
}

fn script_safe_json(value: &Value) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "null".into())
        // Nothing in the data may end the script element or the string it sits in.
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// The initialization script that draws the header. `nonce` proves later calls come from this script.
pub fn chrome_script(nonce: &str, chrome: &PanelChrome) -> String {
    let config = serde_json::json!({
        "title": chrome.title,
        "buttons": chrome.buttons,
        "theme": chrome.theme,
        "script": chrome.script.as_deref().is_some_and(|script| !script.trim().is_empty()),
    });
    TEMPLATE
        .replace("__NONCE__", nonce)
        .replace("__CONFIG__", &script_safe_json(&config))
}

/// The opener's own script for the header, as a second initialization script. It receives `header` (the
/// header bar element) and `emit(id)`, which reports a `chrome.button` event. `None` when there is none.
pub fn chrome_custom_script(chrome: &PanelChrome) -> Option<String> {
    let script = chrome.script.as_deref().filter(|s| !s.trim().is_empty())?;
    Some(format!(
        "(function(){{var api=window.__dockpandaChromeApi;if(!api)return;try{{delete window.__dockpandaChromeApi;}}catch(e){{}}\
api.whenReady(function(header,emit){{\n{script}\n}});}})();"
    ))
}

/// Tells a header that its panel was frozen or thawed, so the menu shows the right item.
pub fn frozen_script(frozen: bool) -> String {
    format!("window.__dockpandaChromeState&&window.__dockpandaChromeState.setFrozen({frozen});")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChromeButton, ChromeTheme};

    fn chrome() -> PanelChrome {
        PanelChrome {
            title: Some("Notes </script>".into()),
            buttons: vec![ChromeButton {
                id: "add".into(),
                label: "Add".into(),
                icon: Some("plus".into()),
            }],
            theme: ChromeTheme::Dark,
            script: Some("header.style.opacity = '0.9';".into()),
        }
    }

    #[test]
    fn calls_are_parsed_and_malformed_ones_are_not() {
        let call =
            parse_chrome_call("dockpanda-chrome:?n=abc&op=button&a=%7B%22id%22%3A%22add%22%7D")
                .unwrap();
        assert_eq!(call.nonce, "abc");
        assert_eq!(call.op, "button");
        assert_eq!(call.args["id"], "add");
        let bare = parse_chrome_call("dockpanda-chrome:?n=abc&op=freeze").unwrap();
        assert!(bare.args.is_null());
        assert_eq!(parse_chrome_call("dockpanda-chrome:?op=freeze"), None);
        assert_eq!(parse_chrome_call("dockpanda-chrome:?n=abc"), None);
        assert_eq!(parse_chrome_call("dockpanda-bridge:?n=abc&op=freeze"), None);
        assert_eq!(parse_chrome_call("https://example.com/?n=a&op=b"), None);
        let long = format!("dockpanda-chrome:?n=a&op=b&a={}", "x".repeat(5000));
        assert_eq!(parse_chrome_call(&long), None);
        let long_op = format!("dockpanda-chrome:?n=a&op={}", "x".repeat(33));
        assert_eq!(parse_chrome_call(&long_op), None);
    }

    #[test]
    fn the_script_carries_the_nonce_and_a_safe_config() {
        let script = chrome_script("nonce123", &chrome());
        assert!(script.contains("var nonce = \"nonce123\";"));
        assert!(!script.contains("__NONCE__") && !script.contains("__CONFIG__"));
        // The title cannot close the script element, and the opener's script is not part of the config.
        assert!(script.contains("Notes \\u003c/script>"));
        assert!(!script.contains("header.style.opacity"));
        assert!(script.contains("\"theme\":\"dark\""));
        assert!(script.contains("\"script\":true"));
        assert!(script.contains("\"id\":\"add\""));
    }

    #[test]
    fn the_openers_script_runs_inside_a_handle_the_page_never_keeps() {
        let custom = chrome_custom_script(&chrome()).unwrap();
        assert!(custom.contains("header.style.opacity = '0.9';"));
        assert!(custom.contains("delete window.__dockpandaChromeApi"));
        let none = PanelChrome::default();
        assert_eq!(chrome_custom_script(&none), None);
        let blank = PanelChrome {
            script: Some("  \n".into()),
            ..PanelChrome::default()
        };
        assert_eq!(chrome_custom_script(&blank), None);
        assert!(chrome_script("n", &blank).contains("\"script\":false"));
    }

    #[test]
    fn frozen_state_reaches_the_header() {
        assert!(frozen_script(true).contains("setFrozen(true)"));
        assert!(frozen_script(false).contains("setFrozen(false)"));
    }
}
