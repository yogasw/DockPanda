//! The page side of the bridge: the script every DockPanda page gets, the
//! call a page makes, and the script that answers it. Pure functions, so the
//! host stays thin.
//!
//! A page asks by opening `dockpanda-bridge:?n=<nonce>&i=<id>&op=<op>&a=<json>`
//! (the same private-scheme channel the notification shim uses; the host denies
//! the navigation and answers by evaluating a script in the page). The nonce is
//! a per-webview secret that only the top frame's script knows, so an embedded
//! frame cannot speak for the page. The origin is never part of the call: the
//! host reads it from the webview.

use super::BridgeError;
use serde_json::Value;

const SCRIPT: &str = include_str!("page.js");
const SCHEME_PREFIX: &str = "dockpanda-bridge:";
/// A call is a URL, so it is bounded (a shortcut icon is the largest argument).
const MAX_CALL_URL: usize = 1024 * 1024;

/// What a page asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeCall {
    pub nonce: String,
    pub id: u64,
    pub op: String,
    pub args: Value,
}

/// The initialization script for one page's top frame. `nonce` is the secret
/// the host remembers for that webview.
pub fn bridge_script(nonce: &str, version: &str) -> String {
    let literal = |value: &str| serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into());
    SCRIPT
        .replace("\"__NONCE__\"", &literal(nonce))
        .replace("\"__VERSION__\"", &literal(version))
}

/// Reads a page's call. `None` when the URL is not a bridge call or is malformed.
pub fn parse_bridge_call(url: &str) -> Option<BridgeCall> {
    if url.len() > MAX_CALL_URL {
        return None;
    }
    let rest = url.strip_prefix(SCHEME_PREFIX)?;
    let parsed = url::Url::parse(&format!("http://bridge/{rest}")).ok()?;
    let (mut nonce, mut id, mut op, mut args) = (None, None, None, None);
    for (key, value) in parsed.query_pairs() {
        match key.as_ref() {
            "n" => nonce = Some(value.into_owned()),
            "i" => id = value.parse::<u64>().ok(),
            "op" => op = Some(value.into_owned()),
            "a" => args = serde_json::from_str::<Value>(&value).ok(),
            _ => {}
        }
    }
    Some(BridgeCall {
        nonce: nonce?,
        id: id?,
        op: op.filter(|op| !op.is_empty() && op.len() <= 64)?,
        args: args.unwrap_or(Value::Null),
    })
}

/// The script that settles the page's promise for call `id`.
pub fn reply_script(id: u64, result: &Result<Value, BridgeError>) -> String {
    let (ok, payload) = match result {
        Ok(value) => (true, value.clone()),
        Err(error) => (false, serde_json::to_value(error).unwrap_or(Value::Null)),
    };
    let json = serde_json::to_string(&payload)
        .unwrap_or_else(|_| "null".into())
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    format!("window.__dockpandaReply({id},{ok},{json});")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_script_embeds_the_nonce_as_a_json_literal() {
        let script = bridge_script("n\"</script>", "1.2.3");
        assert!(script.contains(r#"var nonce = "n\"</script>";"#));
        assert!(script.contains(r#"var version = "1.2.3";"#));
        assert!(!script.contains("__NONCE__") && !script.contains("__VERSION__"));
    }

    #[test]
    fn a_call_is_read_back_from_its_url() {
        let url = format!(
            "dockpanda-bridge:?n=abc&i=7&op=shortcuts.update&a={}",
            "%7B%22path%22%3A%7B%22id%22%3A%22x%22%7D%2C%22body%22%3A%7B%22name%22%3A%22A%20%26%20B%22%7D%7D"
        );
        let call = parse_bridge_call(&url).unwrap();
        assert_eq!(call.nonce, "abc");
        assert_eq!(call.id, 7);
        assert_eq!(call.op, "shortcuts.update");
        assert_eq!(call.args["body"]["name"], "A & B");
    }

    #[test]
    fn other_urls_and_broken_calls_are_not_calls() {
        for url in [
            "https://example.com/?n=a&i=1&op=x",
            "dockpanda-notification:?title=a&body=b",
            "dockpanda-bridge:?i=1&op=x",
            "dockpanda-bridge:?n=a&op=x",
            "dockpanda-bridge:?n=a&i=nope&op=x",
            "dockpanda-bridge:?n=a&i=1&op=",
        ] {
            assert_eq!(parse_bridge_call(url), None, "{url}");
        }
        let huge = format!(
            "dockpanda-bridge:?n=a&i=1&op=x&a={}",
            "1".repeat(MAX_CALL_URL)
        );
        assert_eq!(parse_bridge_call(&huge), None);
        // Bad JSON arguments read as no arguments; the operation then rejects them.
        assert_eq!(
            parse_bridge_call("dockpanda-bridge:?n=a&i=1&op=x&a=%7B")
                .unwrap()
                .args,
            Value::Null
        );
    }

    #[test]
    fn replies_carry_the_result_or_the_error_code() {
        assert_eq!(
            reply_script(3, &Ok(json!({"a": "x\u{2028}y"}))),
            "window.__dockpandaReply(3,true,{\"a\":\"x\\u2028y\"});"
        );
        let failed = reply_script(
            4,
            &Err(BridgeError {
                status: 403,
                code: "origin_blocked".into(),
                message: "no".into(),
                details: None,
            }),
        );
        assert_eq!(
            failed,
            "window.__dockpandaReply(4,false,{\"code\":\"origin_blocked\",\"message\":\"no\",\"status\":403});"
        );
    }
}
