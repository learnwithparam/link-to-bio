//! One click on a profile link: the request, checked and reduced to what is stored.

use axum::http::{Uri, uri::Authority};
use serde::Deserialize;

const MAX_UTM_CHARS: usize = 100;
/// The longest DNS name.
const MAX_HOST_BYTES: usize = 253;

#[derive(Deserialize)]
pub struct ClickRequest {
    pub link_id: String,
    referrer: Option<String>,
    utm_source: Option<String>,
    utm_medium: Option<String>,
    utm_campaign: Option<String>,
    utm_term: Option<String>,
    utm_content: Option<String>,
}

/// Where a click came from.
#[derive(Debug)]
pub struct Origin {
    pub referrer_host: Option<String>,
    pub utm_source: Option<String>,
    pub utm_medium: Option<String>,
    pub utm_campaign: Option<String>,
    pub utm_term: Option<String>,
    pub utm_content: Option<String>,
}

#[derive(Debug)]
pub struct UtmTooLong;

impl ClickRequest {
    pub fn origin(self) -> Result<Origin, UtmTooLong> {
        Ok(Origin {
            referrer_host: self.referrer.as_deref().and_then(http_host),
            utm_source: utm(self.utm_source)?,
            utm_medium: utm(self.utm_medium)?,
            utm_campaign: utm(self.utm_campaign)?,
            utm_term: utm(self.utm_term)?,
            utm_content: utm(self.utm_content)?,
        })
    }
}

/// An empty value means the same as a missing one.
fn utm(value: Option<String>) -> Result<Option<String>, UtmTooLong> {
    match value {
        Some(value) if value.chars().count() > MAX_UTM_CHARS => Err(UtmTooLong),
        value => Ok(value.filter(|value| !value.is_empty())),
    }
}

/// The host of an `http` or `https` URL, without its port, path, query or credentials.
fn http_host(referrer: &str) -> Option<String> {
    let uri: Uri = referrer.parse().ok()?;
    if !matches!(uri.scheme_str()?, "http" | "https") {
        return None;
    }
    let host = uri.host()?;
    let valid =
        !host.is_empty() && host.len() <= MAX_HOST_BYTES && has_valid_port(uri.authority()?);
    valid.then(|| host.to_ascii_lowercase())
}

/// `Uri` accepts `user:secret` as a host and port when the rest of the URL is malformed.
/// Storing that host would store part of the credentials.
fn has_valid_port(authority: &Authority) -> bool {
    let address = authority.as_str().rsplit('@').next().unwrap_or_default();
    address
        .strip_prefix(authority.host())
        .is_some_and(|port| port.is_empty() || authority.port_u16().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c4_only_http_hosts_survive() {
        for (referrer, host) in [
            ("https://www.linkedin.com/feed/", Some("www.linkedin.com")),
            ("http://Example.COM:8080", Some("example.com")),
            (
                "https://user:secret@example.com/a?b=c#d",
                Some("example.com"),
            ),
            ("https://[2001:db8::1]:443/", Some("[2001:db8::1]")),
            ("https://user:sec/ret@example.com/", None),
            ("https://user:sec#ret@example.com/", None),
            ("android-app://com.example/", None),
            ("javascript:alert(1)", None),
            ("ftp://example.com/", None),
            ("www.example.com", None),
            ("/private/path", None),
            ("https://", None),
            ("null", None),
            ("", None),
        ] {
            assert_eq!(http_host(referrer).as_deref(), host, "{referrer}");
        }
        assert_eq!(http_host(&format!("https://{}.com", "a".repeat(300))), None);
    }
}
