//! `WorldLinksTest`, translated: each world's link is its JVM endpoint's name at the origin or on its published port,
//! read again a second on, the last read kept on a failure.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use fastrsc_realm_http::world_links::{FRESH_NANOS, WorldLinks};

#[test]
fn a_worlds_link_is_its_jvms_endpoint_at_the_origin_read_again_a_second_on() {
    let now = Arc::new(AtomicI64::new(1_000));
    let reads = Arc::new(AtomicI32::new(0));
    let names =
        |pairs: &[(i32, &str)]| -> HashMap<i32, String> { pairs.iter().map(|&(n, s)| (n, s.to_string())).collect() };
    let published = Arc::new(Mutex::new(Some(names(&[(1, "radium-1"), (2, "radium-1")]))));
    let (r, p, n) = (reads.clone(), published.clone(), now.clone());
    let links = WorldLinks::new(
        "wss://fastrsc.example",
        Box::new(move || {
            r.fetch_add(1, Ordering::SeqCst);
            p.lock().expect("the published names").clone().ok_or_else(|| "the database out of reach".to_string())
        }),
        Box::new(move || n.load(Ordering::SeqCst)),
    );
    assert_eq!(Some("wss://fastrsc.example/ws/radium-1"), links.url(1).as_deref());
    assert_eq!(
        Some("wss://fastrsc.example/ws/radium-1"),
        links.url(2).as_deref(),
        "the worlds of one JVM share its link"
    );
    assert_eq!(None, links.url(3), "a world no endpoint serves has none");
    assert_eq!(1, reads.load(Ordering::SeqCst), "read once for them all");

    *published.lock().expect("the published names") = Some(names(&[(1, "radium-1"), (2, "radium-2")]));
    now.fetch_add(FRESH_NANOS - 1, Ordering::SeqCst);
    assert_eq!(Some("wss://fastrsc.example/ws/radium-1"), links.url(2).as_deref(), "within the second, the names read");
    now.fetch_add(1, Ordering::SeqCst);
    assert_eq!(Some("wss://fastrsc.example/ws/radium-2"), links.url(2).as_deref(), "past it, read again");

    *published.lock().expect("the published names") = None;
    now.fetch_add(FRESH_NANOS, Ordering::SeqCst);
    assert_eq!(
        Some("wss://fastrsc.example/ws/radium-2"),
        links.url(2).as_deref(),
        "a failed read keeps the names read before"
    );
    assert_eq!(3, reads.load(Ordering::SeqCst));
}

#[test]
fn an_endpoint_published_with_its_port_is_reached_through_the_proxy_or_on_that_port() {
    let published = || -> Result<HashMap<i32, String>, String> {
        Ok([(1, "radium-1:43490"), (1001, "kimchi-1:43500"), (2, "world-2:43492")]
            .into_iter()
            .map(|(n, s)| (n, s.to_string()))
            .collect())
    };
    let proxied = WorldLinks::new("wss://fastrsc.example", Box::new(published), Box::new(|| 0));
    assert_eq!(Some("wss://fastrsc.example/ws/radium-1"), proxied.url(1).as_deref());
    assert_eq!(Some("wss://fastrsc.example/ws/kimchi-1"), proxied.url(1001).as_deref());
    let direct = WorldLinks::with_ports("ws://127.0.0.1:9", true, Box::new(published), Box::new(|| 0));
    assert_eq!(Some("ws://127.0.0.1:43490/ws/radium-1"), direct.url(1).as_deref());
    assert_eq!(Some("ws://127.0.0.1:43500/ws/kimchi-1"), direct.url(1001).as_deref());
    assert_eq!(
        Some("ws://127.0.0.1:43492/ws/world-2"),
        direct.url(2).as_deref(),
        "a port a world as well as a port a realm"
    );
    let named = WorldLinks::with_ports(
        "ws://127.0.0.1:43490",
        true,
        Box::new(|| Ok([(1, "radium-1".to_string())].into_iter().collect())),
        Box::new(|| 0),
    );
    assert_eq!(Some("ws://127.0.0.1:43490/ws/radium-1"), named.url(1).as_deref(), "a name alone is at the origin");
}
