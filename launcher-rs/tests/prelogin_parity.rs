//! The protocol core held to the Java launcher's `:prelogin`, by the vectors it wrote.

mod common;
use common::*;
use fastrsc_cli::json::Value;
use fastrsc_cli::prelogin::channel_frames::{self, Outbound};
use fastrsc_cli::prelogin::frame_reader::{Client, Frame, FrameReader, Framing, Head};
use fastrsc_cli::prelogin::isaac::Isaac;
use fastrsc_cli::prelogin::{client_command, codes, families, login, usernames};

fn framing(s: &str) -> Framing {
    match s {
        "CUSTOM" => Framing::Custom,
        "ISAAC" => Framing::Isaac,
        "CLEAR" => Framing::Clear,
        "U16" => Framing::U16,
        other => panic!("framing {}", other),
    }
}

fn head(s: &str) -> Head {
    match s {
        "ONE" => Head::One,
        "TWO" => Head::Two,
        "U16" => Head::U16,
        other => panic!("head {}", other),
    }
}

#[test]
fn isaac_streams_are_javas() {
    let v = vectors("isaac");
    for c in maps(&v, "cases") {
        let k = keys(c, "keys").expect("keys");
        let mut i = Isaac::new(&k);
        let want = ints(c.get("next").expect("next"));
        for (n, w) in want.iter().enumerate() {
            assert_eq!(i.next() as i64, *w, "keys {:?}, value {}", k, n);
        }
    }
}

#[test]
fn frames_are_cut_as_java_cuts_them() {
    let v = vectors("frames");
    for (ci, c) in maps(&v, "cases").into_iter().enumerate() {
        let mut r = FrameReader::new();
        let mut got: Vec<Frame> = Vec::new();
        let install = match c.get("install") {
            Some(Value::Map(m)) => Some(m.clone()),
            _ => None,
        };
        let do_install = |r: &mut FrameReader, m: &fastrsc_cli::json::Map| {
            let version = n(m, "version") as i32;
            match framing(&s(m, "framing")) {
                Framing::Isaac => r.authentic(Isaac::new(&keys(m, "keys").expect("keys")), families::check(version)),
                f => r.plain(f),
            }
        };
        if let Some(m) = &install {
            if n(m, "after") == 0 {
                do_install(&mut r, m);
            }
        }
        for chunk in list(c, "chunks") {
            let Value::Str(h) = chunk else { panic!() };
            let bytes = unhex(h);
            r.feed(&bytes, &mut |r, f| {
                got.push(f);
                if let Some(m) = &install {
                    if n(m, "after") as usize == got.len() {
                        do_install(r, m);
                    }
                }
            });
        }
        let want = maps(c, "frames");
        assert_eq!(got.len(), want.len(), "case {}: frames", ci);
        for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
            assert_eq!(g.opcode as i64, n(w, "opcode"), "case {} frame {}", ci, i);
            assert_eq!(tohex(&g.payload), s(w, "payload"), "case {} frame {}", ci, i);
            assert_eq!(g.length as i64, n(w, "length"), "case {} frame {}", ci, i);
            assert_eq!(g.wire_bytes as i64, n(w, "wire"), "case {} frame {}", ci, i);
            assert_eq!(g.head, head(&s(w, "head")), "case {} frame {}", ci, i);
        }
        assert_eq!(r.broken(), b(c, "broken"), "case {}: broken", ci);
        assert_eq!(r.stalled(), b(c, "stalled"), "case {}: stalled", ci);
        let client = match r.client() {
            Client::Unknown => "UNKNOWN",
            Client::Custom => "CUSTOM",
            Client::Authentic => "AUTHENTIC",
        };
        assert_eq!(client, s(c, "client"), "case {}: client", ci);
    }
}

#[test]
fn the_worlds_frames_go_whole_as_java_cuts_them() {
    let v = vectors("outbound");
    let rsa = launcher_keys();
    for e in maps(&v, "encode") {
        assert_eq!(
            tohex(&channel_frames::encode(n(e, "opcode") as i32, &hex(e, "payload"), head(&s(e, "head")))),
            s(e, "out")
        );
    }
    for e in maps(&v, "withKey") {
        let got = channel_frames::with_key(&hex(e, "frame"), &rsa.exponent, &rsa.modulus).ok().map(|f| tohex(&f));
        assert_eq!(got, opt_s(e, "out"), "withKey {}", s(e, "frame"));
    }
    for (ci, c) in maps(&v, "cases").into_iter().enumerate() {
        let cipher = keys(c, "keys").map(|k| Isaac::new(&k));
        let key = if b(c, "key") { Some((rsa.exponent.clone(), rsa.modulus.clone())) } else { None };
        let mut o = Outbound::new(framing(&s(c, "framing")), cipher, key);
        let mut out: Vec<String> = Vec::new();
        let mut error = None;
        for op in maps(c, "ops") {
            if let Some(Value::Str(f)) = op.get("feed") {
                if let Err(e) = o.feed(&unhex(f), &mut |f| out.push(tohex(&f))) {
                    error = Some(e);
                    break;
                }
            } else if let Some(Value::Str(f)) = op.get("inject") {
                o.inject(&unhex(f), &mut |f| out.push(tohex(&f)));
            } else {
                o.discard_partial();
            }
        }
        let want: Vec<String> =
            list(c, "out").iter().map(|x| if let Value::Str(s) = x { s.clone() } else { panic!() }).collect();
        assert_eq!(out, want, "case {}", ci);
        assert_eq!(error, opt_s(c, "error"), "case {}: error", ci);
    }
}

#[test]
fn each_familys_login_reads_as_javas() {
    let v = vectors("logins");
    let rsa = launcher_keys();
    let decrypt = |b: &[u8]| rsa.decrypt(b);
    for (i, e) in maps(&v, "authentic").into_iter().enumerate() {
        let payload = hex(e, "payload");
        let length = n(e, "length") as i32;
        let session = n(e, "sessionId") as i32;
        let got = (|| -> Result<fastrsc_cli::json::Map, String> {
            use fastrsc_cli::json::Map;
            let keys_v = |k: &[i32; 4]| Value::List(k.iter().map(|x| Value::Long(*x as i64)).collect());
            if let Some(m) = login::rev235(&payload, length, &decrypt)? {
                return Ok(Map::new()
                    .with("kind", "235")
                    .with("version", m.version as i64)
                    .with("keys", keys_v(&m.keys))
                    .with("password", m.password)
                    .with("username", m.username));
            }
            if let Some(m) = login::rev203(&payload, length, &decrypt)? {
                return Ok(Map::new()
                    .with("kind", "203")
                    .with("version", m.version as i64)
                    .with("keys", keys_v(&m.keys))
                    .with("username", m.username)
                    .with("password", m.password));
            }
            if let Some(m) = login::rev177(&payload, length, &decrypt, session)? {
                return Ok(Map::new()
                    .with("kind", "177")
                    .with("version", m.version as i64)
                    .with("username", m.username)
                    .with("password", m.password)
                    .with("sessionId", m.session_id as i64)
                    .with("errored", m.errored));
            }
            if let Some(m) = login::rev69(&payload, length)? {
                return Ok(Map::new()
                    .with("kind", "69")
                    .with("version", m.version as i64)
                    .with("username", m.username)
                    .with("password", m.password));
            }
            Ok(Map::new().with("kind", "none"))
        })()
        .unwrap_or_else(|_| fastrsc_cli::json::Map::new().with("kind", "throw"));
        let want = e.map("result").expect("result");
        assert_eq!(&got, want, "authentic {}: {}", i, s(e, "payload"));
    }
    for (i, e) in maps(&v, "custom").into_iter().enumerate() {
        let got = login::custom(&hex(e, "payload"), &decrypt).map(|c| {
            fastrsc_cli::json::Map::new()
                .with("reconnecting", c.reconnecting)
                .with("version", c.version as i64)
                .with("username", c.username)
                .with("password", c.password)
                .with("uid", c.uid)
                .with("limits", tohex(&c.limits))
        });
        let want = match e.get("result") {
            Some(Value::Map(m)) => Some(m.clone()),
            _ => None,
        };
        assert_eq!(got, want, "custom {}", i);
    }
    for e in maps(&v, "preLogin") {
        let a = login::custom_pre_login(n(e, "opcode") as i32, &hex(e, "payload"), n(e, "length") as i32);
        assert_eq!(format!("{:?}", a).to_uppercase(), s(e, "answer"), "{:?}", e);
    }
}

#[test]
fn commands_codes_and_names_are_javas() {
    let v = vectors("text");
    for e in maps(&v, "command") {
        let got = client_command::command(n(e, "version") as i32, n(e, "opcode") as i32, &hex(e, "payload"));
        assert_eq!(got, opt_s(e, "line"), "{:?}", e);
    }
    for e in maps(&v, "serverMessage") {
        let got = client_command::server_message(n(e, "version") as i32, &s(e, "text")).map(|f| tohex(&f));
        assert_eq!(got.as_deref(), Some(s(e, "frame").as_str()), "{:?}", e);
    }
    for e in maps(&v, "isWorld") {
        assert_eq!(fastrsc_cli::tunnel::world_command::is(&s(e, "line")), b(e, "is"), "{:?}", e);
    }
    for e in maps(&v, "codes") {
        assert_eq!(codes::for_version(n(e, "version") as i32, n(e, "response") as i32) as i64, n(e, "code"), "{:?}", e);
    }
    for e in maps(&v, "sanitize") {
        assert_eq!(usernames::sanitize(&s(e, "in")), s(e, "out"), "{:?}", e);
    }
    for e in maps(&v, "hash") {
        assert_eq!(usernames::hash_to_username(n(e, "hash")), s(e, "name"), "{:?}", e);
    }
    for e in maps(&v, "framing") {
        let got = families::framing(n(e, "version") as i32).map(|f| format!("{:?}", f).to_uppercase());
        assert_eq!(got, opt_s(e, "framing"), "{:?}", e);
    }
    for e in maps(&v, "check") {
        let c = families::check(n(e, "version") as i32).expect("an ISAAC family's check");
        let mut bits = vec![0u8; 256 * 32 / 8];
        for op in 0..256 {
            for len in 0..32 {
                if c.possibly_valid(op, len) {
                    let i = (op * 32 + len) as usize;
                    bits[i / 8] |= 1 << (i % 8);
                }
            }
        }
        assert_eq!(tohex(&bits), s(e, "valid"), "version {}", n(e, "version"));
    }
}
