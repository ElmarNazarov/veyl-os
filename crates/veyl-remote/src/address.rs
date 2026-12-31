//! Which addresses are allowed: https everywhere, plain http only nearby.

use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::net::{IpAddr, SocketAddr};
use veyl_proto::ErrorCode;

use crate::{Result, problem};

/// The checked address of a server, without a slash at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(Url);

impl Address {
    /// `path` is used when the user gave none.
    pub fn parse(text: &str, path: &str) -> Result<Self> {
        let invalid = || {
            problem(
                ErrorCode::InvalidArgument,
                "address",
                "address_invalid",
                "the address is not valid",
            )
        };
        let text = text.trim();
        let mut url = if text.contains("://") {
            Url::parse(text)
        } else {
            Url::parse(&format!("http://{text}"))
        }
        .map_err(|_| invalid())?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid());
        }
        let host = url.host_str().ok_or_else(invalid)?.to_owned();
        if !text.contains("://") && !looks_near(&host) {
            url.set_scheme("https").map_err(|()| invalid())?;
        }
        let kept = url.path().trim_end_matches('/').to_owned();
        url.set_path(if kept.is_empty() { path } else { &kept });
        // A name is checked when it is resolved, at every connection.
        if url.scheme() == "http" && literal(&host).is_some_and(|ip| !is_near(ip)) {
            return Err(plain());
        }
        Ok(Self(url))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str().trim_end_matches('/')
    }

    pub fn is_plain(&self) -> bool {
        self.0.scheme() == "http"
    }

    pub(crate) fn url(&self) -> Url {
        self.0.clone()
    }

    /// Each part is one path segment, whatever it contains.
    pub(crate) fn join(&self, parts: &[&str]) -> Url {
        let mut url = self.0.clone();
        if let Ok(mut path) = url.path_segments_mut() {
            path.pop_if_empty().extend(parts);
        }
        url
    }
}

pub(crate) fn plain() -> veyl_proto::ErrorBody {
    problem(
        ErrorCode::InvalidArgument,
        "address",
        "address_plain",
        "an address on the internet must start with https://",
    )
}

fn literal(host: &str) -> Option<IpAddr> {
    host.trim_matches(['[', ']']).parse().ok()
}

/// Only decides what an address without `http://` or `https://` means.
fn looks_near(host: &str) -> bool {
    match literal(host) {
        Some(ip) => is_near(ip),
        None => !host.contains('.') || host.ends_with(".local") || host.ends_with(".ts.net"),
    }
}

/// This computer, the home network, or Tailscale, which encrypts by itself.
fn is_near(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || (a == 100 && (64..128).contains(&b))
        }
        // Tailscale's own addresses are unique local ones.
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

/// Finds the addresses of a host, for plain connections only the near ones.
pub(crate) async fn resolve(
    host: &str,
    port: u16,
    near_only: bool,
) -> std::io::Result<Vec<SocketAddr>> {
    let found = tokio::net::lookup_host((host.trim_matches(['[', ']']), port)).await?;
    let found: Vec<_> = found.collect();
    let usable: Vec<_> = found
        .iter()
        .copied()
        .filter(|address| !near_only || is_near(address.ip()))
        .collect();
    if usable.is_empty() && !found.is_empty() {
        return Err(std::io::Error::other(NotNear));
    }
    Ok(usable)
}

/// The host is on the internet, but the address is a plain one.
#[derive(Debug)]
pub(crate) struct NotNear;

impl std::fmt::Display for NotNear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a near address")
    }
}

impl std::error::Error for NotNear {}

pub(crate) struct NearOnly;

impl Resolve for NearOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = resolve(name.as_str(), 0, true).await?;
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_only_goes_to_near_addresses() {
        for (given, expected) in [
            ("192.168.7.7:8765", Some("http://192.168.7.7:8765")),
            (" http://localhost:8765/ ", Some("http://localhost:8765")),
            ("100.64.1.2", Some("http://100.64.1.2")),
            ("[::1]:80", Some("http://[::1]")),
            ("box.example.ts.net", Some("http://box.example.ts.net")),
            ("alex.example.com", Some("https://alex.example.com")),
            ("https://203.0.113.5/a/", Some("https://203.0.113.5/a")),
            ("http://203.0.113.5", None),
            ("http://100.128.0.1", None),
            ("http://[::ffff:203.0.113.5]", None),
            ("https://user:pass@example.com", None),
            ("https://example.com/?token=x", None),
            ("ftp://example.com", None),
            ("", None),
        ] {
            let parsed = Address::parse(given, "").ok();
            assert_eq!(parsed.as_ref().map(Address::as_str), expected, "{given}");
        }
        let models = Address::parse("localhost:11434", "/v1").unwrap();
        assert_eq!(
            models.join(&["chat", "a/b"]).as_str(),
            "http://localhost:11434/v1/chat/a%2Fb"
        );
    }
}
