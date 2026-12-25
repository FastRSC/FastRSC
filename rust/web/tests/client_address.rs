//! `ClientAddressTest`, translated.

use std::collections::HashMap;

use fastrsc_web::map::client_address::ClientAddress;

fn parse(headers: &str, proxies: &str) -> ClientAddress {
    ClientAddress::parse(headers, proxies, false).expect("the settings read")
}

fn of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let m: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    move |k| m.get(k).cloned()
}

#[test]
fn the_header_is_believed_only_from_a_trusted_proxy() {
    let a = parse("X-Forwarded-For", "127.0.0.1, ::1");
    assert_eq!("203.0.113.9", a.of(Some("127.0.0.1"), &of(&[("x-forwarded-for", "203.0.113.9")])));
    assert_eq!(
        "203.0.113.9",
        a.of(Some("127.0.0.1"), &of(&[("x-forwarded-for", "10.9.9.9, 203.0.113.9")])),
        "the address the proxy saw, last"
    );
    assert_eq!(
        "203.0.113.9",
        a.of(Some("127.0.0.1"), &of(&[("x-forwarded-for", "10.9.9.9, 203.0.113.9, 127.0.0.1")])),
        "past the trusted hops"
    );
    assert_eq!(
        "198.51.100.4",
        a.of(Some("198.51.100.4"), &of(&[("x-forwarded-for", "203.0.113.9")])),
        "a header from anyone else is ignored"
    );
    assert_eq!("127.0.0.1", a.of(Some("127.0.0.1"), &of(&[])));
    assert_eq!("?", a.of(Some("127.0.0.1"), &of(&[("x-forwarded-for", "not an address")])));
    assert_eq!(
        "2001:db8:1:2:0:0:0:0",
        a.of(Some("::1"), &of(&[("x-forwarded-for", "2001:db8:1:2:3:4:5:6")])),
        "IPv6 counts by its /64"
    );
    assert_eq!("?", a.of(Some("127.0.0.1"), &of(&[("x-forwarded-for", "127.0.0.1")])), "a header naming a proxy alone");
}

#[test]
fn the_headers_are_tried_in_order() {
    let a = parse("CF-Connecting-IP X-Forwarded-For", "127.0.0.0/8");
    assert_eq!(
        "198.51.100.7",
        a.of(Some("127.0.0.1"), &of(&[("cf-connecting-ip", "198.51.100.7"), ("x-forwarded-for", "203.0.113.9")]))
    );
    assert_eq!("203.0.113.9", a.of(Some("127.0.0.2"), &of(&[("x-forwarded-for", "203.0.113.9")])), "a block trusted");
}

#[test]
fn without_a_header_every_address_is_the_connections() {
    let a = parse("", "127.0.0.1");
    assert_eq!("127.0.0.1", a.of(Some("127.0.0.1"), &of(&[("x-forwarded-for", "203.0.113.9")])));
    assert_eq!("?", a.of(None, &of(&[])));
    assert!(ClientAddress::parse("X-Forwarded-For", "proxy.example", false).is_err());
}

#[test]
fn https_is_believed_only_from_a_trusted_proxy() {
    let a = parse("CF-Connecting-IP", "127.0.0.1, ::1");
    assert_eq!(Ok(true), a.forwarded_https(Some("127.0.0.1"), Some("https")));
    assert_eq!(Ok(true), a.forwarded_https(Some("::1"), Some("http, https")), "the protocol the proxy saw, last");
    assert_eq!(Ok(false), a.forwarded_https(Some("127.0.0.1"), Some("http")));
    assert_eq!(Ok(false), a.forwarded_https(Some("127.0.0.1"), None));
    assert_eq!(
        Ok(false),
        a.forwarded_https(Some("192.168.1.20"), Some("https")),
        "a header from anyone else is ignored"
    );
}

/// Under public_clients_only a request naming no public client is refused a user and a character, with its reason,
/// and recorded as 0.0.0.0, a deliberate deviation (design §2, D-public-clients).
#[test]
fn under_public_clients_only_no_client_but_a_public_one_is_recorded() {
    let a = ClientAddress::parse("CF-Connecting-IP", "127.0.0.1, ::1", true).expect("the settings read");
    assert!(a.public_only());
    let public = of(&[("cf-connecting-ip", "5.6.7.8")]);
    assert_eq!(None, a.refusal(Some("127.0.0.1"), &public));
    assert_eq!("5.6.7.8", a.recorded(Some("127.0.0.1"), &public));
    assert_eq!(
        "2a01:4f8:1:2:0:0:0:0",
        a.recorded(Some("::1"), &of(&[("cf-connecting-ip", "2a01:4f8:1:2:3:4:5:6")])),
        "a public IPv6 client by its /64"
    );
    assert_eq!(None, a.refusal(Some("5.6.7.9"), &of(&[])), "an untrusted public peer is its own client");
    assert_eq!("5.6.7.9", a.recorded(Some("5.6.7.9"), &of(&[])));
    let lan = of(&[("cf-connecting-ip", "10.0.0.5")]);
    assert_eq!(
        Some("its cf-connecting-ip header names 10.0.0.5, not a public address (public_clients_only)"),
        a.refusal(Some("127.0.0.1"), &lan).as_deref()
    );
    assert_eq!("0.0.0.0", a.recorded(Some("127.0.0.1"), &lan));
    assert_eq!(
        "10.0.0.5",
        a.of(Some("127.0.0.1"), &lan),
        "the log's and the rate limit's address is still the client's"
    );
    assert_eq!(
        Some("it names no client by cf-connecting-ip (public_clients_only)"),
        a.refusal(Some("127.0.0.1"), &of(&[])).as_deref()
    );
    assert_eq!("0.0.0.0", a.recorded(Some("127.0.0.1"), &of(&[])));
    assert_eq!("127.0.0.1", a.of(Some("127.0.0.1"), &of(&[])));
    assert_eq!(
        Some("192.168.1.20 is not a public address (public_clients_only)"),
        a.refusal(Some("192.168.1.20"), &public).as_deref(),
        "an untrusted private peer's header is ignored and it is its own client"
    );
    assert_eq!("0.0.0.0", a.recorded(Some("192.168.1.20"), &public));
    assert_eq!(
        Some("its connection's address does not read (public_clients_only)"),
        a.refusal(None, &public).as_deref()
    );
    assert_eq!("0.0.0.0", a.recorded(None, &public));
    assert_eq!("0.0.0.0", a.recorded(Some("127.0.0.1"), &of(&[("cf-connecting-ip", "garbage")])));
    let bare = ClientAddress::parse("", "127.0.0.1", true).expect("the settings read");
    assert_eq!(
        Some("a trusted proxy names no client: client_address_header is unset (public_clients_only)"),
        bare.refusal(Some("127.0.0.1"), &of(&[])).as_deref()
    );
}

#[test]
fn without_public_clients_only_every_request_is_recorded_with_its_address() {
    let a = parse("CF-Connecting-IP", "127.0.0.1, ::1");
    assert!(!a.public_only());
    assert_eq!(None, a.refusal(Some("127.0.0.1"), &of(&[])));
    assert_eq!("127.0.0.1", a.recorded(Some("127.0.0.1"), &of(&[])));
    assert_eq!("10.0.0.5", a.recorded(Some("127.0.0.1"), &of(&[("cf-connecting-ip", "10.0.0.5")])));
    assert_eq!("?", a.recorded(Some("127.0.0.1"), &of(&[("cf-connecting-ip", "garbage")])));
}
