//! The bot transport's switches, an OPEN's login packet and each family's channel framing.
//! A deliberate deviation (design §2, D-bot-transport).

use fastrsc_bot_transport::family::{self, Family};
use fastrsc_bot_transport::{BotSettings, BotTransport};
use fastrsc_prelogin::frame_reader::Framing;
use fastrsc_world::config::{ConfSettings, ConfigException};
use std::collections::BTreeMap;

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn read(pairs: &[(&str, &str)]) -> Result<BotSettings, ConfigException> {
    BotSettings::read(&ConfSettings::empty().r#override(&map(pairs)))
}

fn refused(pairs: &[(&str, &str)]) -> String {
    match read(pairs) {
        Ok(_) => panic!("{pairs:?} was read"),
        Err(e) => e.message,
    }
}

/// The packet's fields are held to the Java world's bytes by the vectors (`tests/vectors/bot-transport.tsv`).
#[test]
fn an_open_becomes_the_custom_login_packet_of_its_plain_mode() {
    let frame = BotTransport::login_frame(10010, "Some Bot", "Abcdefghij0123456789", 42, &[]);
    assert_eq!(frame.len() - 2, usize::from(frame[0]) << 8 | usize::from(frame[1]), "a u16 length counting the opcode");
    assert_eq!(0, frame[2], "LOGIN");
    assert_eq!("some bot", BotTransport::sanitize("Some_Bot"));
    assert_eq!("", BotTransport::sanitize("a\nb"));
}

/// A deliberate deviation (design §2, D-bot-transport): every family's channel framing, ISAAC's opcodes in the clear.
#[test]
fn every_family_has_a_channel_in_its_own_frames_without_isaac() {
    let expected = [
        (10010, Framing::Custom),
        (235, Framing::Clear),
        (233, Framing::Clear),
        (203, Framing::Clear),
        (196, Framing::Clear),
        (177, Framing::Clear),
        (115, Framing::Clear),
        (69, Framing::U16),
        (38, Framing::U16),
    ];
    for (version, framing) in expected {
        assert!(family::channel_framing(version) == Some(framing), "version {version}");
    }
    assert!(Family::of(204).is_none(), "204 is no family's, so it has no channel");
    for version in -1..=20001 {
        assert!(family::channel_framing(version) != Some(Framing::Isaac), "version {version}");
    }
    assert_eq!(0x40, BotTransport::code(10010, 0x40) & 0x40);
}

#[test]
fn the_switches_are_off_unless_set_and_refuse_values_out_of_range() {
    let off = read(&[]).unwrap();
    assert_eq!(BotSettings::off(), off);
    let on = read(&[
        ("fastrsc_websocket", "true"),
        ("bot_transport_port", "43700"),
        ("bot_transport_exempt_hosts", "203.0.113.7, 198.51.100.1"),
    ])
    .unwrap();
    assert!(on.enabled);
    assert_eq!(43700, on.port);
    assert!(on.exempt("203.0.113.7"));
    assert!(on.exempt("127.0.0.1"));
    assert!(!on.exempt("203.0.113.8"));
    refused(&[("bot_transport_port", "43700")]);
    refused(&[("fastrsc_websocket", "yes")]);
    refused(&[("bot_transport_max_channels", "0")]);
    refused(&[("bot_transport_exempt_hosts", "example.com")]);
    assert_eq!(64, off.queue_kib_per_player);
    assert_eq!(256, read(&[("bot_transport_queue_kib_per_player", "256")]).unwrap().queue_kib_per_player);
    let gone = refused(&[("bot_transport_max_queued_mib", "256")]);
    assert!(gone.contains("bot_transport_queue_kib_per_player"), "the removed key refuses the boot: {gone}");
    let held = refused(&[("bot_transport_hold_seconds", "15")]);
    assert!(held.contains("activity time-out"), "the hold is the world's activity time-out, not a switch: {held}");
    assert!(off.compression, "zstd required by default");
    assert_eq!(-1, off.zstd_level);
    assert!(off.compression_required("203.0.113.7"));
    assert!(off.compression_required("2001:db8:0:0:0:0:0:0"));
    assert!(!off.compression_required("127.0.0.1"), "loopback may go uncompressed");
    assert!(!off.compression_required("127.3.0.1"));
    assert!(!off.compression_required("0:0:0:0:0:0:0:1"));
    let uncompressed = read(&[("bot_transport_compression", "off"), ("bot_transport_zstd_level", "3")]).unwrap();
    assert!(!uncompressed.compression);
    assert!(!uncompressed.compression_required("203.0.113.7"), "off takes every host uncompressed");
    assert_eq!(3, uncompressed.zstd_level);
    refused(&[("bot_transport_compression", "zstd")]);
    refused(&[("bot_transport_zstd_level", "20")]);
}

/// A deliberate deviation (design §2, D-browser-link).
#[test]
fn the_browser_link_cap_is_the_connection_cap_unless_set() {
    assert_eq!(20, read(&[]).unwrap().max_browser_links_per_ip, "max_connections_per_ip's default");
    assert_eq!(50, read(&[("max_connections_per_ip", "50")]).unwrap().max_browser_links_per_ip);
    assert_eq!(1, read(&[("max_connections_per_ip", "0")]).unwrap().max_browser_links_per_ip, "at least one");
    let set = read(&[("max_connections_per_ip", "50"), ("bot_transport_max_browser_links_per_ip", "3")]).unwrap();
    assert_eq!(3, set.max_browser_links_per_ip);
    refused(&[("bot_transport_max_browser_links_per_ip", "0")]);
}

/// A deliberate deviation (design §2, D-browser-link).
#[test]
fn the_deflate_links_are_a_thousand_unless_set() {
    assert_eq!(1000, read(&[]).unwrap().max_deflate_links);
    assert_eq!(0, read(&[("bot_transport_max_deflate_links", "0")]).unwrap().max_deflate_links, "none deflated");
    refused(&[("bot_transport_max_deflate_links", "-1")]);
}

/// The JVM's WebSocket endpoint: a port and a public name together, the name a path segment, and neither without the
/// fastrsc link.
#[test]
fn the_jvms_endpoint_takes_a_port_and_a_name_together() {
    let none = read(&[("fastrsc_websocket", "true")]).unwrap();
    assert_eq!(0, none.endpoint_port, "no endpoint unless set");
    assert_eq!(None, none.endpoint_name);
    let on = read(&[
        ("fastrsc_websocket", "true"),
        ("fastrsc_websocket_port", "43490"),
        ("fastrsc_websocket_name", "radium-1"),
    ])
    .unwrap();
    assert_eq!(43490, on.endpoint_port);
    assert_eq!(Some("radium-1".to_string()), on.endpoint_name);
    assert_eq!("/ws/radium-1", BotSettings::endpoint_path("radium-1"));
    let e = refused(&[("fastrsc_websocket_port", "43490"), ("fastrsc_websocket_name", "radium-1")]);
    assert!(e.contains("fastrsc_websocket"), "{e}");
    let e = refused(&[("fastrsc_websocket", "true"), ("fastrsc_websocket_port", "43490")]);
    assert!(e.contains("fastrsc_websocket_name"), "{e}");
    let e = refused(&[("fastrsc_websocket", "true"), ("fastrsc_websocket_name", "radium-1")]);
    assert!(e.contains("fastrsc_websocket_port"), "{e}");
    let e = refused(&[
        ("fastrsc_websocket", "true"),
        ("fastrsc_websocket_port", "70000"),
        ("fastrsc_websocket_name", "radium-1"),
    ]);
    assert!(e.contains("fastrsc_websocket_port"), "{e}");
    let long = "a".repeat(33);
    for bad in ["Radium", "radium/1", "-radium", "radium-", &long, "1 2"] {
        let e = refused(&[
            ("fastrsc_websocket", "true"),
            ("fastrsc_websocket_port", "43490"),
            ("fastrsc_websocket_name", bad),
        ]);
        assert!(e.contains("fastrsc_websocket_name"), "{bad}: {e}");
    }
}

/// Under `upstream_websocket: false` a world opens no WebSocket port of its own, so a conf still naming one's port or
/// path refuses the boot rather than leave it unserved; the stock confs carry a `ws_server_port`, so only an override
/// of it is refused.
#[test]
fn a_worlds_own_websocket_named_under_upstream_websocket_off_refuses_the_boot() {
    let ours = [("fastrsc_websocket", "true"), ("upstream_websocket", "false")];
    let path = refused(&[ours[0], ours[1], ("ws_server_path", "/ws/1")]);
    assert!(path.starts_with("ws_server_path"), "{path}");
    let s = read(&ours).unwrap();
    let port = BotSettings::check_overrides(&map(&[ours[0], ours[1], ("ws_server_port", "43491")]), &s)
        .expect_err("an override of ws_server_port")
        .message;
    assert!(port.starts_with("ws_server_port") && port.contains("fastrsc_websocket_port"), "{port}");
    BotSettings::check_overrides(&map(&ours), &s).unwrap();
    let upstreams = read(&[("ws_server_path", "/ws/1")]).unwrap();
    BotSettings::check_overrides(&map(&[("ws_server_port", "43491")]), &upstreams).unwrap();
}

/// A deliberate deviation (design §2, D-ws-bot-links-only).
#[test]
fn upstream_websocket_off_needs_the_fastrsc_websocket() {
    assert!(read(&[]).unwrap().upstream_web_socket, "every upgrade taken unless set");
    assert!(!read(&[("fastrsc_websocket", "true"), ("upstream_websocket", "false")]).unwrap().upstream_web_socket);
    let alone = refused(&[("upstream_websocket", "false")]);
    assert!(alone.contains("fastrsc_websocket"), "{alone}");
    refused(&[("upstream_websocket", "no")]);
    for gone in ["bot_transport", "ws_bot_links_only"] {
        let e = refused(&[(gone, "true")]);
        assert!(e.starts_with(&format!("{gone} is gone")), "{e}");
    }
}
