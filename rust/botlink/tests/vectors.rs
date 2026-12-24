//! The wire held to the Java world's, by the vectors its `BotVectorsTest` writes (`tests/vectors/bot-wire.tsv`): each
//! line a step made from fixed inputs, its fields tab-separated, bytes and text in hex.

use fastrsc_botlink::wire::{self, In, Out, ReadError};

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A buffer written by `ops`: `u8:N`, `uv:N`, `i64:N`, `raw:HEX`, `bytes:HEX`, `str:HEX`.
fn write(ops: &str) -> Out {
    ops.split(' ').filter(|op| !op.is_empty()).fold(Out::with_capacity(4), |o, op| {
        let (kind, arg) = op.split_once(':').unwrap();
        match kind {
            "u8" => o.u8(arg.parse().unwrap()),
            "uv" => o.uv(arg.parse::<i64>().unwrap() as u64),
            "i64" => o.i64(arg.parse().unwrap()),
            "raw" => o.raw(&unhex(arg)),
            "bytes" => o.bytes(&unhex(arg)),
            "str" => o.str(&String::from_utf8(unhex(arg)).unwrap()),
            _ => panic!("{op}"),
        }
    })
}

/// What `ops` read of `payload`; a refusal ends it, as `!code:message`.
fn read(payload: &[u8], ops: &str) -> String {
    let mut input = In::new(payload);
    let mut out = Vec::new();
    for op in ops.split(' ') {
        let (kind, max) = match op.split_once(':') {
            Some((kind, max)) => (kind, max.parse().unwrap()),
            None => (op, 0),
        };
        let token = match kind {
            "u8" => input.u8().map(|v| v.to_string()),
            "uv" => input.uv().map(|v| (v as i64).to_string()),
            "uvInt" => input.uv_int(max).map(|v| v.to_string()),
            "i64" => input.i64().map(|v| v.to_string()),
            "bytes" => input.bytes(max).map(|b| format!("x{}", hex(&b))),
            "str" => input.str(max).map(|s| format!("s{}", hex(s.as_bytes()))),
            "more" => Ok(input.more().to_string()),
            "rest" => Ok(format!("x{}", hex(&input.rest()))),
            _ => panic!("{op}"),
        };
        match token {
            Ok(token) => out.push(token),
            Err(e) => {
                out.push(format!("!{}:{}", e.code, hex(e.message.as_bytes())));
                break;
            }
        }
    }
    out.join(" ")
}

/// Every frame of `stream` until its end or a refusal.
fn frames(stream: &[u8], max: usize) -> String {
    let mut input = stream;
    let mut out = Vec::new();
    loop {
        match wire::read(&mut input, max) {
            Ok(Some(f)) => out.push(format!(
                "f:{}:{}:{}:{}:{}",
                f.head as i64,
                hex(&f.payload),
                u8::from(f.data()),
                f.channel(),
                f.kind_int()
            )),
            Ok(None) => {
                out.push("end".into());
                break;
            }
            Err(ReadError::Protocol(e)) => {
                out.push(format!("!p:{}:{}", e.code, hex(e.message.as_bytes())));
                break;
            }
            Err(e @ ReadError::Eof) => {
                // Its words are the exception's as a log line shows it, the class first.
                let shown = e.to_string();
                let message = shown.strip_prefix("java.io.EOFException: ").expect("the exception's class first");
                out.push(format!("!eof:{}", hex(message.as_bytes())));
                break;
            }
            Err(ReadError::Length) => {
                out.push("!other:IllegalArgumentException".into());
                break;
            }
            Err(ReadError::Io(e)) => panic!("{e}"),
        }
    }
    out.join(" ")
}

/// Frames by `spec`: `d:CHANNEL:HEX` a DATA frame, `c:TYPE:HEX` a control frame.
fn build(spec: &str) -> Out {
    let mut o = Out::with_capacity(4);
    for f in spec.split(' ') {
        let p: Vec<&str> = f.split(':').collect();
        let b = unhex(p[2]);
        if p[0] == "d" {
            o.data(p[1].parse().unwrap(), &b);
        } else {
            o.frame(wire::control(p[1].parse().unwrap()), &Out::with_capacity(4).raw(&b));
        }
    }
    o
}

fn constant(name: &str) -> String {
    let n = match name {
        "PREAMBLE" => return hex(&wire::PREAMBLE),
        "SUBPROTOCOL" => return hex(wire::SUBPROTOCOL.as_bytes()),
        "PROTOCOL" => u64::from(wire::PROTOCOL),
        "MAX_FRAME" => wire::MAX_FRAME as u64,
        "ZSTD" => wire::ZSTD,
        "MIN_WINDOW_LOG" => u64::from(wire::MIN_WINDOW_LOG),
        "MAX_WINDOW_LOG" => u64::from(wire::MAX_WINDOW_LOG),
        "HELLO" => wire::HELLO,
        "WELCOME" => wire::WELCOME,
        "OPEN" => wire::OPEN,
        "OPENED" => wire::OPENED,
        "CLOSE" => wire::CLOSE,
        "CLOSED" => wire::CLOSED,
        "BATCH" => wire::BATCH,
        "PING" => wire::PING,
        "PONG" => wire::PONG,
        "ERROR" => wire::ERROR,
        "ACK" => wire::ACK,
        "ACK_WANTED" => wire::ACK_WANTED,
        "REATTACH_ONLY" => wire::REATTACH_ONLY,
        "OK" => u64::from(wire::OK),
        "REFUSED" => u64::from(wire::REFUSED),
        "NOT_YOURS" => u64::from(wire::NOT_YOURS),
        "BOT_LIMIT" => u64::from(wire::BOT_LIMIT),
        "THROTTLED" => u64::from(wire::THROTTLED),
        "NOT_TAKEN" => u64::from(wire::NOT_TAKEN),
        "NO_WORLD" => u64::from(wire::NO_WORLD),
        "BY_SERVER" => u64::from(wire::BY_SERVER),
        "ANSWER" => u64::from(wire::ANSWER),
        "LINK_RULES" => u64::from(wire::LINK_RULES),
        "TAKEN_OVER" => u64::from(wire::TAKEN_OVER),
        "BAD_PREAMBLE" => wire::BAD_PREAMBLE,
        "UNSUPPORTED" => wire::UNSUPPORTED,
        "PROTOCOL_ERROR" => wire::PROTOCOL_ERROR,
        "TOO_LONG" => wire::TOO_LONG,
        "QUEUE_BOUND" => wire::QUEUE_BOUND,
        "TOO_MANY" => wire::TOO_MANY,
        "STOPPING" => wire::STOPPING,
        "BANNED" => wire::BANNED,
        "TLS_REQUIRED" => wire::TLS_REQUIRED,
        "COMPRESSION_REQUIRED" => wire::COMPRESSION_REQUIRED,
        "SESSION_REJECTED" => wire::SESSION_REJECTED,
        _ => panic!("{name}"),
    };
    n.to_string()
}

#[test]
fn the_wire_is_the_java_worlds() {
    let frozen = include_str!("vectors/bot-wire.tsv");
    let mut kinds = std::collections::BTreeMap::new();
    for (n, line) in frozen.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        *kinds.entry(f[0]).or_insert(0) += 1;
        let at = format!("line {}: {line}", n + 1);
        match f[0] {
            "const" => assert_eq!(f[2], constant(f[1]), "{at}"),
            "out" => assert_eq!(f[2], hex(write(f[1]).array()), "{at}"),
            "control" => assert_eq!(f[2], wire::control(f[1].parse().unwrap()).to_string(), "{at}"),
            "frame" => {
                let head = f[1].parse::<i64>().unwrap() as u64;
                let body = Out::with_capacity(1).raw(&unhex(f[2]));
                let mut o = Out::with_capacity(1);
                o.frame(head, &body);
                assert_eq!(f[3], hex(o.array()), "{at}");
                assert_eq!(f[3], hex(&wire::frame(head, body.array())), "{at}");
            }
            "data" => {
                let channel: i32 = f[1].parse().unwrap();
                let mut o = Out::with_capacity(1);
                o.data(channel, &unhex(f[2]));
                assert_eq!(f[3], hex(o.array()), "{at}");
                assert_eq!(f[3], hex(&wire::frame(wire::data_head(channel), &unhex(f[2]))), "{at}");
            }
            "drop" => {
                let mut o = build(f[1]);
                assert_eq!(f[3], hex(o.array()), "{at}");
                let dropped = o.drop_data(f[2].parse().unwrap());
                assert_eq!(f[4], hex(o.array()), "{at}");
                assert_eq!(f[5], dropped.to_string(), "{at}");
            }
            "in" => assert_eq!(f[3], read(&unhex(f[1]), f[2]), "{at}"),
            "read" => assert_eq!(f[3], frames(&unhex(f[2]), f[1].parse().unwrap()), "{at}"),
            other => panic!("{other}: {at}"),
        }
    }
    for kind in ["const", "out", "control", "frame", "data", "drop", "in", "read"] {
        assert!(kinds.get(kind).is_some_and(|n| *n > 0), "no {kind} line");
    }
}
