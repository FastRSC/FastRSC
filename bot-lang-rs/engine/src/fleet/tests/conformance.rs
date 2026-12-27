//! One script on one stepped world, run by the engine as a trusted seat and as a hosted-family channel (D5,
//! docs/self-hosted-bots.md §3.3, §13 row 3): the server's HostedShownTest played each scenario with Sub on a seat and
//! on a socket, the world the same tick by tick, and wrote each step's bytes of the seat's link beside the VIEW records
//! a hosted-family channel of Sub is written of its socket twin's view updates. Here one fleet takes the seat's link
//! through the mirror (`HostedWorld`), another the seat's own records and the VIEW records alone (`ChannelWorld`), each
//! running the same script, which reads the players, the NPCs and the ground items round it and says what it read in
//! a chat line each tick. The two fleets' commands are held to the same bytes every step: whatever the trusted engine
//! reads of the world beyond the seat's client, it hands its script nothing the client was not shown, and the
//! self-hosted engine knows all the client knows. Neither fleet holds a CPU bucket, as the self-hosted engine runs
//! none. A missing file fails the test. A deliberate deviation (design §2, D-hosted-family).

use super::*;
use crate::channel::ChannelWorld;
use crate::link::{Entry, FromServer, Reader, from_server, section};
use std::io::Read;

const VECTORS: &str = "../../server/src/test/resources/fastrsc/server/hosted-shown-vectors.txt.gz";
const CROWD_VECTORS: &str = "../../server/src/test/resources/fastrsc/server/hosted-crowd-vectors.txt.gz";

/// What the bot reads of the others round it, said in one line: the players, those skulled and fighting as its client
/// knows them, the NPCs, the ground items, a digest of each one's tile, level, fight and hits, and the first player's
/// name. Light enough for a crowd's view within a tick's budget.
const SAYS: &str = r#"let d = 0;
function mix(v: number): void {
    d = (d * 31 + v) % 1000000007;
}
export function onTick(): Action {
    d = 0;
    const ps = bot.players();
    for (const p of ps) {
        mix(p.x * 4096 + p.y);
        mix(p.combatLevel);
    }
    const skulled = bot.players({skulled: true}).length;
    const fighting = bot.players({inCombat: true}).length;
    const dp = d;
    d = 0;
    const ns = bot.npcs();
    for (const n of ns) {
        mix(n.index * 16777216 + n.x * 4096 + n.y);
        mix((n.inCombat ? 1000 : 0) + (n.hitsPercent >= 0 ? n.hitsPercent + 1 : 0));
    }
    const dn = d;
    d = 0;
    const gs = bot.groundItems();
    for (const g of gs) {
        mix(g.def.id * 16777216 + g.x * 4096 + g.y);
    }
    const name = ps.length > 0 ? ps[0].name : "-";
    return bot.packet.chat(`${ps.length} ${skulled} ${fighting} ${ns.length} ${gs.length} ${dp} ${dn} ${d} ${name}`);
}
"#;

/// A step's frames of commands, as bytes, less the trusted seat's asking for its checked view.
fn encoded(mut frames: Vec<ToServer>) -> Vec<u8> {
    for f in &mut frames {
        if let ToServer::Commands { entries, .. } = f {
            entries.retain(|(_, e)| !matches!(e, Entry::CheckViews));
        }
    }
    frames.iter().flat_map(|f| f.encode()).collect()
}

/// A fleet of no bucket running `SAYS` on seat `seat`, keeping its view beside the server's where `checked`.
fn fleet(seat: u32, checked: bool) -> Fleet<'static> {
    let mut f = Fleet::new(realm(), 1, 1);
    f.check_views = checked;
    f.rates = Rates { earn: u64::MAX / 4, carry: u64::MAX / 4, tick: u64::MAX / 4 };
    f.run(seat, spec(1, "u", "Sub", &program(SAYS)));
    f
}

struct Played {
    steps: usize,
    said: usize,
    differ: Vec<String>,
}

fn play(vectors: &str, checked: bool) -> Played {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(vectors);
    let gz = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..]).read_to_string(&mut text).expect("the vectors, gzipped");
    let realm = realm();
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let id: u32 = lines.next().and_then(|l| l.strip_prefix("seat ")).expect("the seat's line").parse().expect("a seat");
    // The crowd's link carries the server's view of the seat (CHECK_VIEWS), which a checked seat keeps its own beside.
    let (mut trusted, mut channel) = (fleet(id, checked), fleet(id, false));
    let (mut mirror, mut views) = (HostedWorld::new(realm), ChannelWorld::new(realm));
    let mut reader = Reader::default();
    let mut played = Played { steps: 0, said: 0, differ: Vec::new() };
    let hex = |h: &str| -> Vec<u8> {
        (0..h.len() / 2).map(|k| u8::from_str_radix(&h[2 * k..2 * k + 2], 16).expect("hex")).collect()
    };
    let mut clock = || 0;
    while let Some(l) = lines.next() {
        let f: Vec<&str> = l.splitn(3, ' ').collect();
        assert_eq!(f[0], "link", "{l}");
        let step = f[1];
        reader.feed(&hex(f.get(2).copied().unwrap_or("")));
        let v: Vec<&str> = lines.next().expect("the step's view line").splitn(3, ' ').collect();
        assert_eq!((v[0], v[1]), ("view", step), "the step's view line");
        let mut view = hex(v.get(2).copied().unwrap_or(""));
        assert!(lines.next().is_some_and(|s| s.starts_with("shown ")), "the step's shown line");
        while let Some((kind, body)) = reader.frame().expect("a frame") {
            let FromServer::Tick(t) = from_server(kind, &body).expect("the server's frame") else { continue };
            mirror.ended(t.tick, section(&t).expect("the tick's section").as_ref()).expect("the mirror kept");
            let (mut a, mut b) = (Vec::new(), Vec::new());
            trusted.tick(&t, &mirror, None, &mut clock, false, &mut |f| a.push(f));
            // The channel's SEAT: the seat's records, then its VIEW records, and no WORLD section.
            let mut seats = t.seats.clone();
            if let Some(s) = seats.iter_mut().find(|s| s.seat == id) {
                s.records.append(&mut view);
            }
            let bad = views.ended(t.tick, &mut seats);
            assert!(bad.is_empty(), "step {step}: the VIEW records read: {bad:?}");
            let ct = Tick { world: t.world, tick: t.tick, seats, controls: t.controls.clone(), section: None };
            channel.tick(&ct, &views, None, &mut clock, false, &mut |f| b.push(f));
            played.steps += 1;
            let said = |frames: &[ToServer]| {
                frames.iter().any(|f| {
                    matches!(f, ToServer::Commands { entries, .. } if entries.iter().any(|(_, e)| matches!(e, Entry::Command { .. })))
                })
            };
            played.said += said(&a) as usize;
            let (a, b) = (encoded(a), encoded(b));
            if a != b && played.differ.len() < 5 {
                let (ta, tb) = (chat_text(&a), chat_text(&b));
                played.differ.push(format!("step {step} (tick {}):\n  seat    {ta}\n  channel {tb}", t.tick));
            }
        }
        assert!(view.is_empty(), "step {step}: VIEW records with no tick of the seat's to carry them");
    }
    for (f, of) in [(&trusted, "seat"), (&channel, "channel")] {
        let fault = f.bot(id).map(|b| b.fault.clone());
        assert!(fault.as_ref().is_some_and(Option::is_none), "the {of}'s bot ran without a fault: {fault:?}");
    }
    played
}

/// The text of a CHAT command (216's line) among a frame's bytes, as the script made it; else the bytes.
fn chat_text(b: &[u8]) -> String {
    let printable: String = b.iter().map(|&c| if (32..127).contains(&c) { c as char } else { '.' }).collect();
    printable.split("..").filter(|s| s.len() > 8).collect::<Vec<_>>().join(" | ")
}

#[test]
fn a_script_says_the_same_as_a_trusted_seat_and_as_a_hosted_family_channel() {
    let p = play(VECTORS, false);
    assert!(p.steps > 150 && p.said > 100, "{} steps, {} said", p.steps, p.said);
    assert!(p.differ.is_empty(), "the seat's and the channel's commands differ:\n{}", p.differ.join("\n"));
}

/// Among a crowd past the client's slots and buffer (design §2, U101, U254), its lines and bars, an appearance left for
/// a later tick and a player kept out of the view.
#[test]
fn in_a_crowd_a_script_says_the_same_as_a_trusted_seat_and_as_a_hosted_family_channel() {
    let p = play(CROWD_VECTORS, true);
    assert!(p.steps > 30 && p.said > 20, "{} steps, {} said", p.steps, p.said);
    assert!(p.differ.is_empty(), "the seat's and the channel's commands differ:\n{}", p.differ.join("\n"));
}
