//! What a game client sends once its connection is framed: each family's packets through its decoder (and a hosted
//! engine's commands through the hosted decoder), and the login and registration packets the server reads itself.

use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::Fault;
use fastrsc_server::fault::Kind;
use fastrsc_server::login::authentic_recovery::AuthenticRecovery;
use fastrsc_server::login::authentic_register_request::AuthenticRegisterRequest;
use fastrsc_server::login::login_request::LoginRequest;
use fastrsc_server::login::register_request::RegisterRequest;
use fastrsc_server::net::Frame;
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_server::protocol::codecs;
use fastrsc_server::protocol::decoder::Decoder;
use fastrsc_server::protocol::hosted_decoder;
use fastrsc_server::protocol::jag_words::JagWords;
use fastrsc_server::protocol::malformed_packet::MALFORMED_PACKET;
use fastrsc_server::protocol::parse_context::ParseContext;
use fastrsc_server::protocol::text::ToValue;
use num_bigint::BigUint;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The protocol vectors' RSA pair (`rust/server/tests/protocol.rs`), a test key of no world's.
const MODULUS: &str = "9168194219098302613412844309714508738805568511577371250174752900375117113939305420514216227605359626664964699572177036027722395435560292042753500052436129";
const PRIVATE_EXPONENT: &str = "4712868990756408086169115338663229700804443254749684301190735774611857736110819698706628137081258189357260826731164309706134434926062636382976310995252645";
const SESSION: i32 = 0x2468_ace0;

pub fn keys() -> &'static RsaKeys {
    static K: OnceLock<RsaKeys> = OnceLock::new();
    K.get_or_init(|| {
        RsaKeys::new(
            BigUint::from(65537u32),
            MODULUS.parse().expect("a number"),
            PRIVATE_EXPONENT.parse().expect("a number"),
        )
    })
}

fn words() -> &'static JagWords {
    static W: OnceLock<JagWords> = OnceLock::new();
    W.get_or_init(|| JagWords::of(Some("hello\nworld\nrune\nscape\nsword\n"), Some("darn\nheck\n")))
}

/// The parse context: the vectors' flags (1 bank notes, 2 drop X, 4 the equipment tab, 8 not logged in, 16 a duel to
/// decline), and an RSA block decrypted with the test key, or taken as the plain block it would decrypt to, so that
/// mutations reach what follows it.
pub struct Context {
    pub flags: i32,
    pub real_rsa: bool,
}

impl ParseContext for Context {
    fn logged_in(&self) -> bool {
        self.flags & 8 == 0
    }

    fn duel_declinable(&self) -> bool {
        self.flags & 16 != 0
    }

    fn want_bank_notes(&self) -> bool {
        self.flags & 1 != 0
    }

    fn want_drop_x(&self) -> bool {
        self.flags & 2 != 0
    }

    fn want_equipment_tab(&self) -> bool {
        self.flags & 4 != 0
    }

    fn decrypt_rsa(&self, block: &[u8]) -> Result<Vec<u8>, Fault> {
        if self.real_rsa {
            keys().decrypt(block).map_err(|e| Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(e)))
        } else if block.is_empty() {
            Err(Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some("Zero length BigInteger".into())))
        } else {
            Ok(block.to_vec())
        }
    }

    fn session_id(&self) -> i32 {
        SESSION
    }

    fn jag_words(&self) -> &JagWords {
        words()
    }
}

/// The decoders a client input picks from: the 13 families, then the hosted engine's.
pub const DECODERS: usize = Family::VALUES.len() + 1;

/// What the Java server made of an input, from `rust/server/tests/vectors/protocol/inbound-<family>.tsv`: keyed by
/// the family's index, the opcode, the flags, the length and the payload. Each line was written with the test key's
/// real decryption and the vectors' jag words: an input that is a vector's is checked against it where the context
/// is the same (real RSA; jag words are the 115 family's alone, and are left out of the check there).
type Oracle = HashMap<(usize, i32, i32, i32, Vec<u8>), String>;

pub fn oracle() -> &'static Oracle {
    static O: OnceLock<Oracle> = OnceLock::new();
    O.get_or_init(|| {
        let mut o = HashMap::new();
        for (i, f) in Family::VALUES.iter().enumerate() {
            let path = super::rust_dir().join(format!("server/tests/vectors/protocol/inbound-{}.tsv.gz", f.name()));
            for line in super::gz_text(&path).lines() {
                let p: Vec<&str> = line.split('\t').collect();
                let (Some(op), Some(flags), Some(length)) =
                    (p[0].parse().ok(), p[1].parse().ok(), p.get(2).and_then(|s| s.parse().ok()))
                else {
                    continue;
                };
                o.insert((i, op, flags, length, super::unhex(p[3])), p[4].to_string());
            }
        }
        o
    })
}

/// A throw as a vector holds it: `!` and the class, the message too for the protocol layer's own.
fn thrown(f: &Fault) -> String {
    if f.exception == MALFORMED_PACKET {
        format!("!{}: {}", f.exception, f.message.as_deref().unwrap_or("null"))
    } else {
        format!("!{}", f.exception)
    }
}

/// An input as a decoder takes it: `[decoder, flags | rsa << 5, opcode, length mode, payload...]`.
pub struct Decoded {
    pub decoder: usize,
    pub flags: i32,
    pub real_rsa: bool,
    pub opcode: i32,
    pub length: i32,
    pub payload: Vec<u8>,
}

pub fn decoded(data: &[u8]) -> Option<Decoded> {
    if data.len() < 4 {
        return None;
    }
    let payload = data[4..].to_vec();
    let n = payload.len() as i32;
    Some(Decoded {
        decoder: data[0] as usize % DECODERS,
        flags: i32::from(data[1] & 31),
        real_rsa: data[1] & 32 == 0,
        opcode: i32::from(data[2]),
        // The 235 decoder's frames with a one-byte length count the opcode (RecordVectorsTest's `length`).
        length: if data[3] & 1 != 0 { n + 1 } else { n },
        payload,
    })
}

/// What the decoder made of `d`: the record's text, `null`, or the throw's.
pub fn outcome(d: &Decoded) -> String {
    let c = Context { flags: d.flags, real_rsa: d.real_rsa };
    let mut f = Frame::read(d.opcode, d.payload.clone(), d.length, true);
    let hosted = d.decoder == Family::VALUES.len();
    let r = if hosted {
        f.hosted = true;
        Decoder::decode(&hosted_decoder::INSTANCE, &f, &c)
    } else {
        let family = Family::VALUES[d.decoder];
        if let Some(check) = codecs::opcode_check(family) {
            let _ = check.possibly_valid(d.opcode, d.length);
        }
        codecs::decoder(family).decode(&f, &c)
    };
    match r {
        Ok(Some(record)) => {
            // A hosted command reads into a record of an op the custom client sends (HostedDecoderFuzzTest.java).
            if hosted {
                assert!(
                    codecs::sends(Family::Custom, record.op()),
                    "a hosted command made {}, which no custom client sends",
                    record.op().name()
                );
            }
            record.to_value().text()
        }
        Ok(None) => "null".to_string(),
        Err(e) => thrown(&e),
    }
}

/// A frame through a family's decoder, or a hosted command through the hosted one: a record, nothing or a fault,
/// never a panic. An input that is one of the Java vectors' is held to the Java decoder's outcome.
pub fn client_decoders(data: &[u8]) {
    let Some(d) = decoded(data) else { return };
    let ours = outcome(&d);
    if !d.real_rsa || d.decoder == Family::VALUES.len() || Family::VALUES[d.decoder] == Family::R115 {
        return;
    }
    if let Some(theirs) = oracle().get(&(d.decoder, d.opcode, d.flags, d.length, d.payload.clone())) {
        assert_eq!(&ours, theirs, "the Java decoder's outcome");
    }
}

/// The key `rust/server/tests/vectors/login_requests.txt` was written with, a test key of no world's; the protocol
/// vectors' where the file is missing.
fn login_keys() -> &'static RsaKeys {
    static K: OnceLock<RsaKeys> = OnceLock::new();
    K.get_or_init(|| {
        let text = std::fs::read_to_string(super::rust_dir().join("server/tests/vectors/login_requests.txt"))
            .unwrap_or_default();
        let key = text.lines().find_map(|l| l.strip_prefix("key ")).and_then(|l| {
            let n: Vec<BigUint> = l.split(' ').filter_map(|x| x.parse().ok()).collect();
            (n.len() == 3).then(|| RsaKeys::new(n[0].clone(), n[1].clone(), n[2].clone()))
        });
        key.unwrap_or_else(|| keys().clone())
    })
}

/// What the Java server made of each login, authentic registration and recovery packet of
/// `login_requests.txt`: keyed by the input as [`login_requests`] takes it, `none`, `throws` or `read`.
fn login_oracle() -> &'static HashMap<Vec<u8>, &'static str> {
    static O: OnceLock<HashMap<Vec<u8>, &'static str>> = OnceLock::new();
    O.get_or_init(|| {
        let text = std::fs::read_to_string(super::rust_dir().join("server/tests/vectors/login_requests.txt"))
            .unwrap_or_default();
        let mut o = HashMap::new();
        for line in text.lines() {
            let Some((input, result)) = line.split_once(" => ") else { continue };
            let f: Vec<&str> = input.split(' ').collect();
            let class = match result {
                "~" => "none",
                "throws" => "throws",
                _ => "read",
            };
            if let Some(key) = login_input(&f) {
                o.insert(key, class);
            }
        }
        o
    })
}

/// A vector's line as [`login_requests`] takes it, the real key's decryption picked.
pub fn login_input(f: &[&str]) -> Option<Vec<u8>> {
    let num = |s: &str| s.parse::<i64>().ok();
    let mut out = Vec::new();
    match *f.first()? {
        "login" => {
            out.extend_from_slice(&[0, 0]);
            out.extend_from_slice(&super::unhex(f.get(2)?));
        }
        "authreg" => {
            out.extend_from_slice(&[2, 0]);
            out.extend_from_slice(&(num(f.get(1)?)? as u16).to_be_bytes());
            out.extend_from_slice(&(num(f.get(2)?)? as i32).to_be_bytes());
            out.extend_from_slice(&super::unhex(f.get(4)?));
        }
        "recovery" => {
            out.extend_from_slice(&[3, 0]);
            out.extend_from_slice(&(num(f.get(1)?)? as i32).to_be_bytes());
            out.extend_from_slice(&super::unhex(f.get(2)?));
        }
        _ => return None,
    }
    Some(out)
}

/// An RSA block's decryption, as a login parser takes it.
type Decrypt = dyn Fn(&[u8]) -> Result<Vec<u8>, String>;

/// The login and registration packets the server reads itself, beside the pre-login crate's: a custom client's
/// login (`[0, flags, payload]`), a custom registration (`[1, flags, payload]`), an authentic registration
/// (`[2, flags, length u16, session id i32, payload]`) and recovery (`[3, flags, session id i32, payload]`); the RSA
/// blocks decrypted with the vectors' key, or (flag 1) taken as the plain blocks they decrypt to. A packet of the
/// Java vectors' is held to the Java server's outcome.
pub fn login_requests(data: &[u8]) {
    if data.len() < 2 {
        return;
    }
    let (kind, flags, rest) = (data[0] % 4, data[1], &data[2..]);
    let real = |b: &[u8]| login_keys().decrypt(b);
    let plain = |b: &[u8]| -> Result<Vec<u8>, String> {
        if b.is_empty() { Err("Zero length BigInteger".into()) } else { Ok(b.to_vec()) }
    };
    let decrypt: &Decrypt = if flags & 1 == 0 { &real } else { &plain };
    let class = match kind {
        0 => {
            let k = login_keys();
            let custom = if flags & 1 == 0 {
                k.clone()
            } else {
                RsaKeys::new(k.exponent.clone(), k.modulus.clone(), BigUint::from(1u32))
            };
            match LoginRequest::parse(7, rest, &custom, 0) {
                Some(r) => {
                    let _ = r.profile(flags & 4 != 0);
                    let _ = r.limits();
                    let _ = r.order_key();
                    "read"
                }
                None => "none",
            }
        }
        1 => {
            drop(RegisterRequest::parse(7, rest, 0));
            "read"
        }
        2 => {
            if rest.len() < 6 {
                return;
            }
            let length = i32::from(u16::from_be_bytes([rest[0], rest[1]]));
            let session = i32::from_be_bytes([rest[2], rest[3], rest[4], rest[5]]);
            match AuthenticRegisterRequest::parse(7, &rest[6..], length, decrypt, session, 0) {
                Err(_) => "throws",
                Ok(None) => "none",
                Ok(Some(_)) => "read",
            }
        }
        _ => {
            if rest.len() < 4 {
                return;
            }
            let session = i32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]);
            match AuthenticRecovery::read(&rest[4..], decrypt, session) {
                Err(_) => "throws",
                Ok(None) => "none",
                Ok(Some(_)) => "read",
            }
        }
    };
    if flags & 1 == 0
        && let Some(theirs) = login_oracle().get(data)
    {
        assert_eq!(class, *theirs, "the Java server's outcome");
    }
}
