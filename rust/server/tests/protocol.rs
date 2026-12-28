//! The protocol layer against the Java server's: the vectors `RecordVectorsTest.java` writes from the Java classes
//! (`tests/vectors/protocol`, gzipped), each read here and held to what this crate makes of the same input.
//!
//! - `inbound-<family>.tsv`: a frame's opcode, the context's flags (1 bank notes, 2 drop X, 4 the equipment tab, 8 not
//!   logged in, 16 a duel to decline), its length, its payload, and the record's text, `null`, or what was thrown.
//! - `outbound-<family>.tsv`: a record's text and the bytes a fresh outbox in the family's framing takes after it.
//! - `outbox-<family>.tsv`: one outbox's calls, a line each, and what they returned.
//! - `chat.tsv`, `profiles.tsv`, `codecs.tsv`, `configs.tsv`: the chat codes, the client profiles, each family's
//!   framing, layout, opcode check and ops, and each realm conf's client flags and server configs frame.
//!
//! Where the Java threw an exception that is not the protocol layer's own, a panic here is taken as the same failure:
//! such a throw is a bug of the engine's, which this crate stops on.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::Fault;
use fastrsc_server::fault::Kind;
use fastrsc_server::net::Frame;
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginCodes, LoginLimits, VersionGate};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::inbound::Op;
use fastrsc_server::protocol::jag_words::JagWords;
use fastrsc_server::protocol::outbound::Outbound;
use fastrsc_server::protocol::outbox::{Kept, Outbox};
use fastrsc_server::protocol::parse_context::ParseContext;
use fastrsc_server::protocol::rev177::chat115;
use fastrsc_server::protocol::text::{FromValue, ToValue, Value};
use fastrsc_server::protocol::{chat_cipher, chat_compression, client_flags, server_configs};
use num_bigint::BigUint;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;

const SESSION: i32 = 0x2468_ace0;
const MODULUS: &str = "9168194219098302613412844309714508738805568511577371250174752900375117113939305420514216227605359626664964699572177036027722395435560292042753500052436129";
const PRIVATE_EXPONENT: &str = "4712868990756408086169115338663229700804443254749684301190735774611857736110819698706628137081258189357260826731164309706134434926062636382976310995252645";
const MALFORMED: &str = "fastrsc.server.protocol.MalformedPacket";

fn big(s: &str) -> BigUint {
    s.parse().expect("a number")
}

fn keys() -> RsaKeys {
    RsaKeys::new(BigUint::from(65537u32), big(MODULUS), big(PRIVATE_EXPONENT))
}

fn vectors(name: &str) -> String {
    use std::io::Read;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/protocol").join(format!("{name}.gz"));
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).expect("hex")).collect()
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".to_string();
    }
    b.iter().map(|v| format!("{v:02x}")).collect()
}

fn quoted(s: &str) -> String {
    match Value::parse(s) {
        Ok(Value::Str(s)) => s,
        other => panic!("{s} is no string: {other:?}"),
    }
}

fn family(name: &str) -> Family {
    Family::VALUES.iter().copied().find(|f| f.name() == name).unwrap_or_else(|| panic!("no family {name}"))
}

/// What a throw is in a vector: `!` and the exception's class, its message too for the protocol layer's own.
fn thrown(f: &Fault) -> String {
    if f.exception == MALFORMED {
        format!("!{}: {}", f.exception, f.message.as_deref().unwrap_or("null"))
    } else {
        format!("!{}", f.exception)
    }
}

/// `run`'s text, a fault's as a vector holds a throw, a panic's as `!panic`.
fn outcome(run: impl FnOnce() -> Result<String, Fault>) -> String {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(text)) => text,
        Ok(Err(f)) => thrown(&f),
        Err(_) => "!panic".to_string(),
    }
}

/// Whether what this crate made is what the vector holds.
fn same(ours: &str, theirs: &str) -> bool {
    ours == theirs || (ours == "!panic" && theirs.starts_with('!') && !theirs.starts_with(&format!("!{MALFORMED}")))
}

struct Differences {
    what: String,
    lines: usize,
    shown: Vec<String>,
    count: usize,
}

impl Differences {
    fn new(what: &str) -> Differences {
        Differences { what: what.to_string(), lines: 0, shown: Vec::new(), count: 0 }
    }

    fn hold(&mut self, at: usize, input: &str, ours: &str, theirs: &str) {
        self.lines += 1;
        if same(ours, theirs) {
            return;
        }
        self.count += 1;
        if self.shown.len() < 20 {
            let cut = |s: &str| s.chars().take(400).collect::<String>();
            self.shown.push(format!("line {}: {}\n  rust {}\n  java {}", at + 1, cut(input), cut(ours), cut(theirs)));
        }
    }

    fn end(self) {
        assert!(self.lines > 0, "{}: no vector", self.what);
        assert!(
            self.count == 0,
            "{}: {} of {} differ from the Java server's:\n{}",
            self.what,
            self.count,
            self.lines,
            self.shown.join("\n")
        );
    }
}

/// Upstream's word lists; none in the public mode without upstream's server directory.
fn jag_words() -> Option<JagWords> {
    let dir = common::upstream_server()?.join("conf").join("server");
    let read = |name: &str| std::fs::read(dir.join(name)).ok().and_then(|b| String::from_utf8(b).ok());
    Some(JagWords::of(read("wordsJag.txt").as_deref(), read("badwordsJag.txt").as_deref()))
}

struct Context {
    flags: i32,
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
        SESSION
    }

    fn jag_words(&self) -> &JagWords {
        &self.words
    }
}

fn inbound(name: &str) {
    let f = family(name);
    let decoder = codecs::decoder(f);
    let Some(words) = jag_words() else { return };
    let mut c = Context { flags: 0, keys: keys(), words };
    let mut d = Differences::new(&format!("inbound {name}"));
    for (at, line) in vectors(&format!("inbound-{name}.tsv")).lines().enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        c.flags = p[1].parse().expect("flags");
        let frame = Frame::read(p[0].parse().expect("opcode"), unhex(p[3]), p[2].parse().expect("length"), false);
        let ours = outcome(|| Ok(decoder.decode(&frame, &c)?.map_or("null".to_string(), |r| r.to_value().text())));
        d.hold(at, &line[..line.rfind('\t').expect("a tab")], &ours, p[4]);
    }
    d.end();
}

fn outbox(f: Family, keys: &[i32]) -> Outbox {
    let mut o = Outbox::new();
    let framing = codecs::framing(f);
    if framing == Framing::Isaac {
        o.authentic(Isaac::new(keys), f);
    } else if framing != Framing::Custom {
        let generator: Rc<dyn fastrsc_server::protocol::generator::Generator> = if f == Family::R69 {
            Rc::new(fastrsc_server::protocol::rev69::Generator::new(
                Box::new(|id| Ok(id % 3 == 1)),
                Box::new(|id| Ok(id % 5 == 2 || id == 10)),
            ))
        } else {
            codecs::generator(f, None)
        };
        o.plain(framing, generator);
    }
    o
}

fn record(text: &str) -> Outbound {
    let v = Value::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    Outbound::from_value(&v).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn outbound(name: &str) {
    let f = family(name);
    let mut d = Differences::new(&format!("outbound {name}"));
    for (at, line) in vectors(&format!("outbound-{name}.tsv")).lines().enumerate() {
        let (text, theirs) = line.split_once('\t').expect("a tab");
        let p = record(text);
        assert_eq!(p.to_value().text(), text, "a record's text is not its own");
        let ours = outcome(|| {
            let mut o = outbox(f, &[0, 0, 0, 0]);
            o.send(&p)?;
            Ok(hex(&o.take()))
        });
        d.hold(at, text, &ours, theirs);
    }
    d.end();
}

fn script(name: &str) {
    let f = family(name);
    let mut o = outbox(f, &[1, 2, 3, 4]);
    let mut kept = Kept::new();
    let mut begun = false;
    let mut d = Differences::new(&format!("outbox {name}"));
    for (at, line) in vectors(&format!("outbox-{name}.tsv")).lines().enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        let number = |i: usize| p[i].parse::<i64>().expect("a number");
        // What the call's line holds after its arguments: what a read returned, or what was thrown, or nothing.
        let (arguments, ours) = match p[0] {
            "state" => {
                let length = if begun { o.frame_length().to_string() } else { "-".to_string() };
                (1, Ok(format!("{}\t{length}\t{}", o.position(), o.is_empty())))
            }
            "take" => {
                let view = o.sent_view_update();
                (1, Ok(format!("{view}\t{}", hex(&o.take()))))
            }
            call => {
                begun = call == "begin" || (begun && !matches!(call, "send" | "kept" | "end" | "cancel"));
                let arguments = match call {
                    "end" | "cancel" | "drop" => 1,
                    "put" => 3,
                    _ => 2,
                };
                let run = catch_unwind(AssertUnwindSafe(|| -> Result<(), Fault> {
                    match call {
                        "send" => o.send(&record(p[1]))?,
                        "kept" => o.send_message(&record(p[1]), &mut kept)?,
                        "begin" => o.begin(number(1) as i32),
                        "byte" => drop(o.write_byte(number(1) as i32)),
                        "short" => drop(o.write_short(number(1) as i32)),
                        "int" => drop(o.write_int(number(1) as i32)),
                        "long" => drop(o.write_long(number(1))),
                        "usi" => drop(o.write_unsigned_short_int(number(1) as i32)),
                        "ubi" => drop(o.write_unsigned_byte_int(number(1) as i32)),
                        "bytes" => drop(o.write(&unhex(p[1]))),
                        "string" => drop(o.write_string(&quoted(p[1]))),
                        "zq" => drop(o.write_zero_quoted(&quoted(p[1]))),
                        "bits" => {
                            o.start_bits();
                            for pair in p[1].split(',').filter(|s| !s.is_empty()) {
                                let (v, n) = pair.split_once(':').expect("a pair");
                                o.write_bits(v.parse().expect("a value"), n.parse().expect("a width"));
                            }
                            o.finish_bits();
                        }
                        "end" => o.end(),
                        "cancel" => o.cancel(),
                        "drop" => o.drop_frame(),
                        "put" => o.put_short(o.position() - number(1) as usize, number(2) as i32),
                        "truncate" => o.truncate(o.position() - number(1) as usize),
                        "raw" => o.raw(&unhex(p[1])),
                        other => panic!("no call {other}"),
                    }
                    Ok(())
                }));
                (
                    arguments,
                    match run {
                        Ok(Ok(())) => Ok(String::new()),
                        Ok(Err(f)) => Err(thrown(&f)),
                        Err(_) => Err("!panic".to_string()),
                    },
                )
            }
        };
        let theirs = p[arguments.min(p.len())..].join("\t");
        let ours = ours.unwrap_or_else(|e| e);
        d.hold(at, &p[..arguments.min(p.len())].join("\t"), &ours, &theirs);
    }
    d.end();
}

macro_rules! families {
    ($($test:ident $name:literal),*) => {
        mod inbound_of {
            $(#[test] fn $test() { super::inbound($name); })*
        }

        mod outbound_of {
            $(#[test] fn $test() { super::outbound($name); })*
        }

        mod outbox_of {
            $(#[test] fn $test() { super::script($name); })*
        }
    };
}

families!(
    custom "CUSTOM", r38 "R38", r69 "R69", r115 "R115", r140 "R140", r177 "R177", r196 "R196", r198 "R198",
    r199 "R199", r201 "R201", r202 "R202", r203 "R203", r235 "R235"
);

#[test]
fn chat() {
    let Some(words) = jag_words() else { return };
    let mut d = Differences::new("chat");
    for (at, line) in vectors("chat.tsv").lines().enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        let text = || quoted(p[1]);
        let said = |s: String| Value::Str(s).text();
        let ours = outcome(|| {
            Ok(match p[0] {
                "cipher-encode" => hex(&chat_cipher::encode(&text())?),
                "cipher-bits" => chat_cipher::bit_length(&text()).to_string(),
                "compress" => hex(&chat_compression::compress(&text())?),
                "encode115" => hex(&chat115::encode(&text(), chat115::generator_words())),
                "encode115-jag" => hex(&chat115::encode(&text(), &words.good)),
                "cipher-decode" => said(chat_cipher::decode(&unhex(p[1]))),
                "decompress" => said(chat_compression::decompress(&unhex(p[1]))?),
                "decode115" => said(chat115::decode(&unhex(p[1]), &words)),
                "decode115-none" => said(chat115::decode(&unhex(p[1]), &JagWords::of(None, None))),
                other => panic!("no code {other}"),
            })
        });
        d.hold(at, &format!("{} {}", p[0], p[1]), &ours, p[2]);
    }
    d.end();
}

fn profile_text(p: &ClientProfile) -> String {
    let name = |n: &str| Value::Name(n.to_string());
    Value::Record(
        "ClientProfile".to_string(),
        vec![
            name(p.family.name()),
            p.version.to_value(),
            p.web_socket.to_value(),
            p.noted_items.to_value(),
            p.custom_privacy_options.to_value(),
            p.bank_pin_interface.to_value(),
            p.custom_client_dialogue.to_value(),
            p.custom_sleep_captcha.to_value(),
            p.drop_x.to_value(),
            p.equipment_tab.to_value(),
            p.player_unlocked_appearances.to_value(),
            p.bank_withdraw_inventory_first.to_value(),
            p.npc_index_modulo.to_value(),
            p.max_view_radius.to_value(),
            p.max_menu_options.to_value(),
            p.bank_display_limit.to_value(),
            p.quest_points.to_value(),
            p.retro_shop_prices.to_value(),
            p.shop_multi_buy.to_value(),
            p.legacy_private_message_feedback.to_value(),
            p.friend_renames.to_value(),
            p.old_password_on_change.to_value(),
            p.retro_appearance_ids.to_value(),
            p.retro_world_layout.to_value(),
            p.depleted_rock_scenery.to_value(),
            p.max_item_id.to_value(),
            p.max_npc_id.to_value(),
            p.max_scenery_id.to_value(),
            p.max_boundary_id.to_value(),
            p.max_animation_id.to_value(),
            p.max_skin_color.to_value(),
            p.max_friends.to_value(),
            p.max_ignore.to_value(),
            p.friend_list_whole.to_value(),
            p.skill_update_packet.to_value(),
            p.message_box.to_value(),
            p.system_update_timer.to_value(),
            p.trade_confirm_screen.to_value(),
            p.item_bank.to_value(),
            p.click_mine.to_value(),
            p.click_fish.to_value(),
            p.click_woodcut.to_value(),
            p.typed_pickaxes.to_value(),
            p.android_client.to_value(),
            name(match p.login_response_codes {
                LoginCodes::Retro => "RETRO",
                LoginCodes::Legacy => "LEGACY",
                LoginCodes::Modern => "MODERN",
            }),
            name(match p.enforce_client_version {
                VersionGate::Custom => "CUSTOM",
                VersionGate::Sprites => "SPRITES",
            }),
            p.guessed_client_version.to_value(),
            p.authentic_game_settings.to_value(),
            p.whole_bank_after_update.to_value(),
            p.shop_max_item_id.to_value(),
            p.spell_checks_first.to_value(),
            p.scenery_grid_range.to_value(),
            p.appearance_keepalive.to_value(),
            p.echoes_own_chat.to_value(),
            p.inventory_slot_updates.to_value(),
            p.retro_view.to_value(),
            p.max_packet_length.to_value(),
            p.max_players_in_view.to_value(),
            p.max_ground_items.to_value(),
            p.max_scenery.to_value(),
            p.max_boundaries.to_value(),
            p.overhead_slots.to_value(),
            p.known_limits.to_value(),
            p.skills.to_value(),
            p.projectile_slots.to_value(),
        ],
    )
    .text()
}

#[test]
fn profiles() {
    let some = LoginLimits {
        max_item_id: 1289,
        max_npc_id: 794,
        max_scenery_id: 1296,
        max_boundary_id: 213,
        max_animation_id: 229,
        max_skin_color: 4,
        android_client: true,
    };
    let mut d = Differences::new("profiles");
    for (at, line) in vectors("profiles.tsv").lines().enumerate() {
        let (input, theirs) = line.split_at(line.match_indices('\t').nth(1).expect("two tabs").0 + 1);
        let p: Vec<&str> = input.trim_end().split('\t').collect();
        let k: i32 = p[1].parse().expect("a case");
        let limits = if k & 1 == 0 { LoginLimits::NONE } else { some };
        let ours = match ClientProfile::of(p[0].parse().expect("a version"), limits, k & 2 != 0) {
            None => "null".to_string(),
            Some(profile) => {
                let mut text = format!("{}\t{}", profile_text(&profile), profile.custom_client());
                for i in [0, 1, 793, 794, 795, 1000, 65535] {
                    text.push_str(&format!(" {}", profile.npc_index(i)));
                }
                text
            }
        };
        d.hold(at, input, &ours, theirs);
    }
    d.end();
}

#[test]
fn codecs_of_each_family() {
    let framing = |f: Framing| match f {
        Framing::Custom => "CUSTOM",
        Framing::Isaac => "ISAAC",
        Framing::Clear => "CLEAR",
        Framing::U16 => "U16",
    };
    let mut d = Differences::new("codecs");
    for (at, line) in vectors("codecs.tsv").lines().enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        let f = family(p[1]);
        let ours = match p[0] {
            "framing" => format!("{}\t{}", framing(codecs::framing(f)), framing(codecs::channel_framing(f))),
            "layout" => {
                let l = codecs::stream_layout(f);
                Value::Record(
                    "StreamLayout".to_string(),
                    vec![
                        l.framing.to_value(),
                        l.view.to_value(),
                        l.opcodes.to_vec().to_value(),
                        l.own_x_bits.to_value(),
                        l.npc_index_bits.to_value(),
                        l.npc_id_bits.to_value(),
                        l.player_chat.to_value(),
                        l.npc_chat.to_value(),
                        l.max_scenery.to_value(),
                        l.max_boundary.to_value(),
                        l.max_item.to_value(),
                    ],
                )
                .text()
            }
            "sends" => Op::VALUES.iter().map(|op| if codecs::sends(f, *op) { '1' } else { '0' }).collect(),
            "check" => match codecs::opcode_check(f) {
                None => "null".to_string(),
                Some(check) => (0..256)
                    .map(|op| {
                        let mut bits = BigUint::from(0u32);
                        for length in 0..=161u64 {
                            bits.set_bit(length, check.possibly_valid(op, length as i32));
                        }
                        format!("{bits:x}")
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            },
            other => panic!("no line {other}"),
        };
        d.hold(at, &format!("{} {}", p[0], p[1]), &ours, &p[2..].join("\t"));
    }
    d.end();
}

#[test]
fn configs() {
    use fastrsc_world::config::{ConfSettings, ConfigParser};
    let Some(root) = common::data_root() else { return };
    let mut d = Differences::new("configs");
    let mut read = std::collections::BTreeMap::new();
    for (at, line) in vectors("configs.tsv").lines().enumerate() {
        let p: Vec<&str> = line.split('\t').collect();
        let config = read.entry(p[1].to_string()).or_insert_with(|| {
            let raw = ConfSettings::empty()
                .read(&root.join("connections.conf"))
                .and_then(|s| s.read(&root.join(p[1])))
                .unwrap_or_else(|e| panic!("{}: {e}", p[1]))
                .r#override(&std::collections::BTreeMap::new());
            ConfigParser::parse(&raw, &root, p[1]).unwrap_or_else(|e| panic!("{}: {e}", p[1]))
        });
        let ours = match p[0] {
            "flags" => client_flags::json(config),
            "authentic" => client_flags::authentic_settings(config).to_string(),
            "steps" => server_configs::steps_per_frame(config).to_string(),
            "frame" => {
                let frame = server_configs::frame(config, p[2] == "true", &BigUint::from(65537u32), &big(MODULUS));
                format!("{}\t{}", p[2], frame.iter().map(|v| format!("{v:02x}")).collect::<String>())
            }
            other => panic!("no line {other}"),
        };
        d.hold(at, &format!("{} {}", p[0], p[1]), &ours, &p[2..].join("\t"));
    }
    d.end();
}
