//! Every family's decoder, and the hosted commands', over arbitrary frames: what a client sends is read into a
//! record, refused, or a fault the player's packet is dropped for; never a panic, which stops the world.

use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::Fault;
use fastrsc_server::fault::Kind;
use fastrsc_server::net::Frame;
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_server::protocol::codecs;
use fastrsc_server::protocol::decoder::Decoder;
use fastrsc_server::protocol::hosted_decoder;
use fastrsc_server::protocol::jag_words::JagWords;
use fastrsc_server::protocol::parse_context::ParseContext;
use num_bigint::BigUint;
use std::panic::{AssertUnwindSafe, catch_unwind};

const MODULUS: &str = "9168194219098302613412844309714508738805568511577371250174752900375117113939305420514216227605359626664964699572177036027722395435560292042753500052436129";
const PRIVATE_EXPONENT: &str = "4712868990756408086169115338663229700804443254749684301190735774611857736110819698706628137081258189357260826731164309706134434926062636382976310995252645";

struct Context {
    flags: u32,
    keys: RsaKeys,
    words: JagWords,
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
        self.keys.decrypt(block).map_err(|e| Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(e)))
    }

    fn session_id(&self) -> i32 {
        0x2468_ace0
    }

    fn jag_words(&self) -> &JagWords {
        &self.words
    }
}

/// Seeded: the same inputs every run.
struct Rng(fastrsc_java::SplittableRandom);

impl Rng {
    fn new(seed: i64) -> Rng {
        Rng(fastrsc_java::SplittableRandom::new(seed))
    }

    fn next(&mut self) -> u64 {
        self.0.next_long() as u64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    /// Bytes a parser is likeliest to turn on: edges of each width, newlines, zeros, and noise.
    fn payload(&mut self) -> Vec<u8> {
        let n = [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 31, 64, 200, 600][self.below(15)];
        let mut b = Vec::with_capacity(n);
        while b.len() < n {
            match self.below(8) {
                0 => b.push(0),
                1 => b.push(0xFF),
                2 => b.push(10),
                3 => b.extend([0x7F, 0xFF]),
                4 => b.extend([0x80, 0x00]),
                5 => b.extend([0xFF, 0xFF, 0xFF, 0xFF]),
                _ => b.push(self.next() as u8),
            }
        }
        b.truncate(n);
        b
    }
}

fn context() -> Context {
    let big = |s: &str| s.parse::<BigUint>().expect("a number");
    Context {
        flags: 0,
        keys: RsaKeys::new(BigUint::from(65537u32), big(MODULUS), big(PRIVATE_EXPONENT)),
        words: JagWords::of(None, None),
    }
}

fn hammer(name: &str, decoder: &dyn Decoder, hosted: bool, seed: u64) {
    let mut c = context();
    let mut rng = Rng::new(seed as i64);
    let mut panics = Vec::new();
    for round in 0..150_000 {
        let opcode = if rng.below(4) == 0 { rng.next() as i32 } else { rng.below(256) as i32 };
        let payload = rng.payload();
        let length = payload.len() as i32 + if rng.below(4) == 0 { 1 } else { 0 };
        let mut frame = Frame::read(opcode, payload, length, rng.below(2) == 0);
        frame.hosted = hosted;
        c.flags = rng.below(32) as u32;
        if catch_unwind(AssertUnwindSafe(|| {
            let _ = decoder.decode(&frame, &c);
        }))
        .is_err()
            && panics.len() < 10
        {
            panics.push(format!("round {round}: opcode {opcode} flags {} payload {:02x?}", c.flags, frame.payload));
        }
    }
    assert!(panics.is_empty(), "{name}: a frame panics the decoder:\n{}", panics.join("\n"));
}

/// Each frame of the Java server's inbound vectors (`tests/vectors/protocol`), cut, extended and bit-flipped.
fn mutated_vectors(name: &str, decoder: &dyn Decoder, seed: u64) {
    use std::io::Read;
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/vectors/protocol")
        .join(format!("inbound-{name}.tsv.gz"));
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .read_to_string(&mut text)
        .unwrap();
    let mut c = context();
    let mut rng = Rng::new(seed as i64);
    let mut panics = Vec::new();
    for line in text.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        let opcode: i32 = p[0].parse().expect("opcode");
        let base: Vec<u8> = if p[3] == "-" {
            Vec::new()
        } else {
            (0..p[3].len() / 2).map(|i| u8::from_str_radix(&p[3][i * 2..i * 2 + 2], 16).expect("hex")).collect()
        };
        for _ in 0..4 {
            let mut payload = base.clone();
            match rng.below(4) {
                0 if !payload.is_empty() => payload.truncate(rng.below(payload.len())),
                1 => {
                    let n = rng.below(8);
                    payload.extend((0..n).map(|_| rng.next() as u8));
                }
                _ if !payload.is_empty() => {
                    for _ in 0..1 + rng.below(3) {
                        let at = rng.below(payload.len());
                        payload[at] = match rng.below(3) {
                            0 => payload[at] ^ (1 << rng.below(8)),
                            1 => 0xFF,
                            _ => 0,
                        };
                    }
                }
                _ => {}
            }
            let length = payload.len() as i32;
            let frame = Frame::read(opcode, payload, length, false);
            c.flags = p[1].parse().expect("flags");
            if catch_unwind(AssertUnwindSafe(|| {
                let _ = decoder.decode(&frame, &c);
            }))
            .is_err()
                && panics.len() < 10
            {
                panics.push(format!("opcode {opcode} flags {} payload {:02x?}", c.flags, frame.payload));
            }
        }
    }
    assert!(panics.is_empty(), "{name}: a mutated vector panics the decoder:\n{}", panics.join("\n"));
}

#[test]
fn no_family_decoder_panics_on_mutated_vectors() {
    for (i, f) in Family::VALUES.iter().enumerate() {
        mutated_vectors(f.name(), &*codecs::decoder(*f), 0x5151 + i as u64);
    }
}

#[test]
fn no_family_decoder_panics_on_arbitrary_frames() {
    for (i, f) in Family::VALUES.iter().enumerate() {
        hammer(f.name(), &*codecs::decoder(*f), false, 0x9E37_79B9 + i as u64);
    }
}

#[test]
fn the_hosted_decoder_never_panics_on_arbitrary_commands() {
    hammer("hosted", &hosted_decoder::INSTANCE, true, 0xC0FF_EE11);
}
