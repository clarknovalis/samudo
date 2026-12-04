// SPDX-FileCopyrightText: 2026 Marc Seibert
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which addresses are public, and a resolver that hands out no others
//! (ADR 0097 §3): an address a user gives the server must not lead into
//! the network the server stands in. The check is made on what a name
//! resolves to, at the moment of connecting, so a name that changes its
//! answer between a check and the request gains nothing.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// What a refused request says; never the address.
pub(crate) const PRIVATE_NOT_ALLOWED: &str = "this server fetches nothing from private addresses; \
    its operator can name a host as an exception";

/// A name that resolves to private addresses only.
#[derive(Debug, thiserror::Error)]
#[error("{PRIVATE_NOT_ALLOWED}")]
pub(crate) struct Private;

/// Whether an error of reqwest comes from a refused private address.
pub(crate) fn is_private(error: &reqwest::Error) -> bool {
    let mut source = std::error::Error::source(error);
    while let Some(inner) = source {
        if inner.is::<Private>() {
            return true;
        }
        source = inner.source();
    }
    false
}

/// Whether an address is one of the public internet: not this computer,
/// not a private or shared network, not link-local (which is where cloud
/// metadata lives), not reserved.
pub(crate) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_documentation()
        || ip.is_broadcast()
        // "This network", 0.0.0.0/8.
        || a == 0
        // Shared address space of carriers and overlay networks (RFC 6598).
        || (a == 100 && (b & 0xc0) == 64)
        // Protocol assignments, 192.0.0.0/24.
        || (a == 192 && b == 0 && c == 0)
        // Benchmarking, 198.18.0.0/15.
        || (a == 198 && (b & 0xfe) == 18)
        // Reserved, 240.0.0.0/4.
        || a >= 240)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    // An IPv4 address inside: mapped (::ffff:a.b.c.d), the deprecated
    // compatible form (::a.b.c.d) and NAT64 (64:ff9b::/96) count as the
    // address they carry.
    let embedded = |high: u16, low: u16| {
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    };
    if ip.is_unspecified() || ip.is_loopback() {
        return false;
    }
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    if segments[..6] == [0, 0, 0, 0, 0, 0] || segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(embedded(segments[6], segments[7]));
    }
    !(ip.is_multicast()
        // Unique local, fc00::/7.
        || (segments[0] & 0xfe00) == 0xfc00
        // Link-local, fe80::/10, and the deprecated site-local, fec0::/10.
        || (segments[0] & 0xff80) == 0xfe80
        // Documentation, 2001:db8::/32.
        || (segments[0] == 0x2001 && segments[1] == 0x0db8))
}

/// The address a host of a URL is, when it is written as one. `host` is
/// as `Url::host_str` gives it, an IPv6 address in brackets.
pub(crate) fn literal(host: &str) -> Option<IpAddr> {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .ok()
}

/// Resolves names through the system and keeps the public addresses. A
/// name the operator named resolves to whatever it has.
#[derive(Debug, Clone, Default)]
pub(crate) struct PublicOnly {
    named: Option<Arc<[String]>>,
}

impl PublicOnly {
    pub(crate) const fn new(named: Option<Arc<[String]>>) -> Self {
        Self { named }
    }

    async fn addresses(&self, host: &str) -> Result<Vec<SocketAddr>, BoxError> {
        let found: Vec<SocketAddr> = tokio::net::lookup_host((host, 0)).await?.collect();
        if found.is_empty() {
            return Err(Box::new(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "the name has no address",
            )));
        }
        let vouched = self
            .named
            .as_deref()
            .is_some_and(|named| named.iter().any(|n| n.eq_ignore_ascii_case(host)));
        if vouched {
            return Ok(found);
        }
        let public: Vec<SocketAddr> = found.into_iter().filter(|a| is_public(a.ip())).collect();
        if public.is_empty() {
            return Err(Box::new(Private));
        }
        Ok(public)
    }
}

type BoxError = Box<dyn std::error::Error + Send + Sync>;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let resolver = self.clone();
        Box::pin(async move {
            let found = resolver.addresses(name.as_str()).await?;
            let addrs: Addrs = Box::new(found.into_iter());
            Ok(addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests may unwrap")]

    use super::*;

    fn public(text: &str) -> bool {
        is_public(text.parse().unwrap())
    }

    #[test]
    fn private_and_reserved_ranges_are_not_public() {
        for inside in [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "100.65.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "127.255.255.254",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.254",
            "192.0.0.8",
            "192.0.2.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.19.255.254",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
            "::127.0.0.1",
            "64:ff9b::a00:1",
            "64:ff9b::c0a8:101",
            "fc00::1",
            "fd12:3456:789a::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "2001:db8::1",
        ] {
            assert!(!public(inside), "{inside} is not public");
        }
        // The first address of the shared space (RFC 6598), by its numbers.
        assert!(!is_public(IpAddr::V4(Ipv4Addr::new(100, 64, 0, 0))));
    }

    #[test]
    fn the_addresses_next_to_a_private_range_are_public() {
        for outside in [
            "1.1.1.1",
            "9.255.255.255",
            "11.0.0.1",
            "100.63.255.255",
            "100.128.0.1",
            "126.255.255.255",
            "128.0.0.1",
            "169.253.255.255",
            "169.255.0.1",
            "172.15.255.255",
            "172.32.0.1",
            "192.0.1.1",
            "192.167.255.255",
            "192.169.0.1",
            "198.17.255.255",
            "198.20.0.1",
            "223.255.255.255",
            "::ffff:1.1.1.1",
            "64:ff9b::101:101",
            "2001:4860:4860::8888",
            "2a01:4f8::1",
            "fbff::1",
        ] {
            assert!(public(outside), "{outside} is public");
        }
    }

    #[test]
    fn a_host_written_as_an_address_is_read() {
        assert_eq!(literal("127.0.0.1"), Some("127.0.0.1".parse().unwrap()));
        assert_eq!(literal("[::1]"), Some("::1".parse().unwrap()));
        assert_eq!(literal("cal.example.org"), None);
    }

    #[tokio::test]
    async fn a_name_of_this_computer_resolves_only_when_named() {
        // The probe that must find something: the name does resolve.
        let named = PublicOnly::new(Some(vec!["LOCALHOST".to_string()].into()));
        let found = named.addresses("localhost").await.unwrap();
        assert!(found.iter().all(|a| a.ip().is_loopback()));
        assert!(!found.is_empty());

        let strict = PublicOnly::new(None);
        let refused = strict.addresses("localhost").await.unwrap_err();
        assert!(refused.is::<Private>(), "{refused}");

        let other = PublicOnly::new(Some(vec!["cal.example.org".to_string()].into()));
        assert!(other.addresses("localhost").await.is_err());
    }
}
