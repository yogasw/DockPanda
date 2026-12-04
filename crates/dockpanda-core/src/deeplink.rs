//! `dockpanda://open?url=…&profile=…` links. A web page (wick, a docs site,
//! any app) can hand a URL to the launcher without the API token: the OS
//! starts or focuses DockPanda, which validates the link here before opening.
//! Only absolute HTTP(S) targets are accepted, exactly like the API.

use crate::{validate_web_url, DomainError};
use url::Url;

pub const LINK_SCHEME: &str = "dockpanda";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenLink {
    pub url: Url,
    pub profile: Option<String>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("not a dockpanda:// link")]
    NotALink,
    #[error("unknown link action; only dockpanda://open is supported")]
    UnknownAction,
    #[error("the link needs a url parameter")]
    MissingUrl,
    #[error(transparent)]
    Invalid(#[from] DomainError),
}

/// Parses `dockpanda://open?url=<absolute http(s) url>[&profile=<name>]`.
/// `dockpanda:open?…` and `dockpanda:///open?…` are accepted too, since OSes
/// differ in how they pass custom-scheme URLs.
pub fn parse_open_link(raw: &str) -> Result<OpenLink, LinkError> {
    let link = Url::parse(raw.trim()).map_err(|_| LinkError::NotALink)?;
    if !link.scheme().eq_ignore_ascii_case(LINK_SCHEME) {
        return Err(LinkError::NotALink);
    }
    let action = link
        .host_str()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| link.path().trim_matches('/'));
    if !action.eq_ignore_ascii_case("open") {
        return Err(LinkError::UnknownAction);
    }
    let mut url = None;
    let mut profile = None;
    for (k, v) in link.query_pairs() {
        match k.as_ref() {
            "url" => url = Some(v.into_owned()),
            "profile" if !v.trim().is_empty() => profile = Some(v.trim().to_owned()),
            _ => {}
        }
    }
    let url = validate_web_url(&url.ok_or(LinkError::MissingUrl)?)?;
    Ok(OpenLink { url, profile })
}

/// Finds the first open link among process arguments (Windows and Linux pass
/// the link as an argument to a new or second instance).
pub fn link_from_args<I, S>(args: I) -> Option<Result<OpenLink, LinkError>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .map(|a| a.as_ref().to_owned())
        .find(|a| {
            a.get(..LINK_SCHEME.len() + 1)
                .is_some_and(|p| p.eq_ignore_ascii_case("dockpanda:"))
        })
        .map(|a| parse_open_link(&a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_links_in_every_os_shape() {
        for raw in [
            "dockpanda://open?url=https%3A%2F%2Fwick.example.com%2Fchat&profile=work",
            "dockpanda:open?url=https://wick.example.com/chat&profile=work",
            "dockpanda:///open?url=https://wick.example.com/chat&profile=work",
            "DOCKPANDA://OPEN?url=https://wick.example.com/chat&profile=work",
        ] {
            let link = parse_open_link(raw).unwrap();
            assert_eq!(link.url.as_str(), "https://wick.example.com/chat", "{raw}");
            assert_eq!(link.profile.as_deref(), Some("work"));
        }
        let plain = parse_open_link("dockpanda://open?url=https://example.com").unwrap();
        assert_eq!(plain.profile, None);
    }

    #[test]
    fn refuses_unsafe_or_unknown_links() {
        assert_eq!(
            parse_open_link("https://example.com"),
            Err(LinkError::NotALink)
        );
        assert_eq!(
            parse_open_link("dockpanda://delete?url=https://example.com"),
            Err(LinkError::UnknownAction)
        );
        assert_eq!(
            parse_open_link("dockpanda://open?profile=work"),
            Err(LinkError::MissingUrl)
        );
        for bad in ["javascript:alert(1)", "file:///etc/passwd", "example.com"] {
            let raw = format!("dockpanda://open?url={bad}");
            assert_eq!(
                parse_open_link(&raw),
                Err(LinkError::Invalid(DomainError::InvalidUrl)),
                "{bad}"
            );
        }
    }

    #[test]
    fn finds_the_link_among_arguments() {
        let args = [
            "dockpanda.exe",
            "--flag",
            "dockpanda://open?url=https://example.com",
        ];
        let link = link_from_args(args).unwrap().unwrap();
        assert_eq!(link.url.as_str(), "https://example.com/");
        assert!(link_from_args(["dockpanda.exe"]).is_none());
    }
}
