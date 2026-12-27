//! A seat's answers of the others round its character, held to what the custom client is shown of them: the server's
//! HostedShownTest played each scenario with its player on a socket and again on a seat, and wrote each tick's bytes of
//! the seat's link beside what the socket's client knew after the same tick (its view's players: name, combat level,
//! skull, hits, party; its NPCs' hits; its own combat level; the lines it showed). Here the link's bytes go through the
//! mirror and the seat as the engine's run takes them (`serve`'s tick: the section into the world, then each seat's
//! tick, its controls and its sight), and each tick's answers are held to the client's line. A missing file fails the
//! test. A deliberate deviation (design §2, D-hosted-engine).

use super::*;
use crate::Seat as _;
use crate::link::{FromServer, Reader, from_server, section};
use std::io::Read;

const VECTORS: &str = "../../server/src/test/resources/fastrsc/server/hosted-shown-vectors.txt.gz";
const CROWD_VECTORS: &str = "../../server/src/test/resources/fastrsc/server/hosted-crowd-vectors.txt.gz";

/// The seat's line as HostedShownTest writes the client's: its own combat level, then each player its view holds by
/// index, `index:name:combat:skull:hits/max:mate` (`index:?` for one whose appearance it was not sent since the view
/// took it in), then each NPC, `index:hits/max`, `-` for hits none was shown; then the tick's lines shown, a player's
/// `name:text`, an NPC's `#index:text`, in their order.
fn line(seat: &HostedSeat) -> String {
    let sight = seat.sight();
    let mut players = Vec::new();
    for &i in sight.players.expect("a seat's view") {
        let Some((name, combat)) = seat.player_look(i) else {
            players.push(format!("{i}:?"));
            continue;
        };
        let hits = seat.player_hits(i).map_or("-".to_owned(), |(h, max)| format!("{h}/{max}"));
        let (skull, mate) = (sight.skulled(i) as u8, seat.party_mate(i) as u8);
        players.push(format!("{i}:{name}:{combat}:{skull}:{hits}:{mate}"));
    }
    let mut npcs = Vec::new();
    for &i in sight.npcs.expect("a seat's view") {
        npcs.push(format!("{i}:{}", seat.npc_hits(i).map_or("-".to_owned(), |(h, max)| format!("{h}/{max}"))));
    }
    let said: Vec<String> = seat
        .said
        .iter()
        .map(|(text, from, npc)| match npc {
            Some(i) => format!("#{i}:{text}"),
            None => format!("{from}:{text}"),
        })
        .collect();
    let own = seat.combat_level().map_or("-".to_owned(), |c| c.to_string());
    format!("own {own} players {} npcs {} said {}", players.join(" "), npcs.join(" "), said.join("|"))
}

/// The words of a line, its spaces however many.
fn words(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

/// What a replay of a vectors file found: the steps checked, the first few wrong, and the seat after the last.
struct Replayed<'w> {
    checked: usize,
    wrong: Vec<String>,
    seat: HostedSeat<'w>,
    /// The steps whose view the seat's script reads held other players than the server's view of the seat.
    capped: usize,
}

#[test]
fn a_seats_answers_of_the_others_are_what_its_client_is_shown() {
    let r = replay(VECTORS, false);
    assert!(r.checked > 150, "{} steps checked", r.checked);
    assert!(r.wrong.is_empty(), "the seat answers what its client was not shown:\n{}", r.wrong.join("\n"));
}

/// Where the players crowd past its client's slots and buffer, the seat answers what a socket's client is shown
/// (design §2, U101, U254, U255, U256, U261); its view as the server keeps a hosted seat's, which keeps within neither,
/// is checked against the server's every tick and agrees, though the two differ. The test's realm is an open map: the
/// world's scenery and boundaries, which the server's lists hold, are no part of the check here.
#[test]
fn in_a_crowd_a_seats_answers_are_what_its_client_is_shown_and_its_checked_view_the_servers() {
    let r = replay(CROWD_VECTORS, true);
    assert!(r.checked > 30, "{} steps checked", r.checked);
    assert!(r.wrong.is_empty(), "the seat answers what its client was not shown:\n{}", r.wrong.join("\n"));
    let c = &r.seat.checks;
    let map = |part: &&str| part.starts_with("scenery:") || part.starts_with("boundaries:");
    let wrong: Vec<&str> =
        c.every.iter().flat_map(|d| d.split("; ").filter(|p| !p.is_empty() && !map(p))).take(10).collect();
    assert!(c.checked > 30 && wrong.is_empty(), "of {} views checked these differ: {wrong:?}", c.checked);
    assert!(r.capped > 0, "the crowd kept out of the seat's view a player the server's view of it holds");
}

fn replay(vectors: &str, check: bool) -> Replayed<'static> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(vectors);
    let gz = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..]).read_to_string(&mut text).expect("the vectors, gzipped");
    let realm = realm();
    let mut world = HostedWorld::new(realm);
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let id: u32 = lines.next().and_then(|l| l.strip_prefix("seat ")).expect("the seat's line").parse().expect("a seat");
    let mut seat = HostedSeat::new(&realm.map, id, 640);
    seat.checks.wanted = check;
    let (mut reader, mut checked, mut wrong, mut capped) = (Reader::default(), 0, Vec::new(), 0);
    while let Some(l) = lines.next() {
        let f: Vec<&str> = l.splitn(3, ' ').collect();
        assert_eq!(f[0], "link", "{l}");
        let bytes: Vec<u8> = (0..f.get(2).map_or(0, |h| h.len()) / 2)
            .map(|k| u8::from_str_radix(&f[2][2 * k..2 * k + 2], 16).expect("hex"))
            .collect();
        reader.feed(&bytes);
        // The VIEW records a hosted-family channel is written of the step: conformance.rs's.
        assert!(lines.next().is_some_and(|v| v.starts_with("view ")), "the step's view line");
        while let Some((kind, body)) = reader.frame().expect("a frame") {
            let FromServer::Tick(t) = from_server(kind, &body).expect("the server's frame") else { continue };
            let feed = section(&t).expect("the tick's section");
            world.ended(t.tick, feed.as_ref()).expect("the mirror kept");
            for s in t.seats.iter().filter(|s| s.seat == id) {
                seat.tick(s, t.tick).expect("its records read");
            }
            for c in t.controls.iter().filter(|c| c.seat == id) {
                seat.control(c);
            }
            seat.see(&world);
            if seat.checked_view().is_some_and(|v| v.player_set != seat.sight().players.unwrap_or_default()) {
                capped += 1;
            }
        }
        let shown = lines.next().expect("the step's shown line");
        let (step, want) = shown.strip_prefix("shown ").and_then(|s| s.split_once(' ')).expect("a shown line");
        if want == "-" {
            continue;
        }
        checked += 1;
        let got = line(&seat);
        if words(&got) != words(want) && wrong.len() < 5 {
            wrong.push(format!("step {step}:\n  shown  {want}\n  hosted {got}"));
        }
    }
    Replayed { checked, wrong, seat, capped }
}
