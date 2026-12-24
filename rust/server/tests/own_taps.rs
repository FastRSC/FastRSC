//! `OwnTapsTest`'s translation: a world's owner taps (docs/2026-11-24-world-map.md §7.5), what a viewer is handed,
//! when, and that no client is sent a byte otherwise. The world is `TapWorld`'s: each player's view update flushed in
//! world-list order, then the cleanup's taps and resets, the seeds' panels read as the server reads them
//! ([`GameServer::own_taps_tick`]). A deliberate deviation (design §2, D-map-link).

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_map::own::{ENDED, Out, SEED, Viewer};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::GameServer;
use fastrsc_server::feed::own_taps::{BYTES, OwnTaps};
use fastrsc_server::game_server::Host;
use fastrsc_server::model::game_world::NoLog;
use fastrsc_server::model::mob::NO_DAMAGE;
use fastrsc_server::model::{Player, PlayerId};
use fastrsc_server::net::packet_filter::MemoryLists;
use fastrsc_server::persist::memory::MemoryStore;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::hosted_generator::HostedGenerator;
use fastrsc_server::protocol::outbound::{Built, Outbound};
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::tick::WallClock;
use fastrsc_server::view::player_view::PlayerView;
use fastrsc_server::view::view_seed;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CUSTOM: i32 = 10010;
const R235: i32 = 235;
const R203: i32 = 203;

struct Still;

impl WallClock for Still {
    fn millis(&self) -> i64 {
        1_750_000_000_000
    }
}

/// An OWN frame as a link is handed it.
#[derive(Debug)]
struct Own {
    slot: usize,
    kind: i32,
    payload: Vec<u8>,
    /// Where the payload handed was: the same for each viewer of one copy.
    at: usize,
}

/// A link's end that keeps what it is handed.
struct PageOut(Mutex<Sender<Own>>);

impl Out for PageOut {
    fn own(&self, _world: i32, slot: usize, kind: i32, payload: &[u8]) {
        let _ =
            self.0.lock().unwrap().send(Own { slot, kind, payload: payload.to_vec(), at: payload.as_ptr() as usize });
    }
}

struct Page {
    frames: Receiver<Own>,
    viewer: Arc<Viewer>,
}

impl Page {
    /// The next frame, waiting for the fan-out.
    fn next(&self) -> Own {
        self.frames.recv_timeout(Duration::from_secs(10)).expect("an OWN frame")
    }

    /// The frame that came within `ms`, or none.
    fn poll(&self, ms: u64) -> Option<Own> {
        self.frames.recv_timeout(Duration::from_millis(ms)).ok()
    }

    fn next_of(&self, kind: i32) -> Own {
        loop {
            let f = self.next();
            if f.kind == kind {
                return f;
            }
        }
    }
}

/// `TapWorld`: a world ticked as the game thread ticks one for what the owner taps read.
struct TapWorld {
    server: GameServer,
    players: Vec<PlayerId>,
    sent: HashMap<PlayerId, Vec<u8>>,
}

impl TapWorld {
    fn new() -> Option<TapWorld> {
        let data_root = common::data_root()?;
        let overrides = fastrsc_server::boot::embedded_overrides(1, &BTreeMap::new());
        let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
        let host = Host {
            secret: [0; 16],
            wall: Box::new(Still),
            log: Box::new(NoLog),
            sanction_lists: Box::new(MemoryLists::default()),
            keys: loaded.keys,
            june: fastrsc_server::host::local_time::june(Some("UTC")).expect("UTC"),
            stamp: fastrsc_server::host::local_time::stamp(Some("UTC")).expect("UTC"),
            zone: fastrsc_server::host::local_time::zone(Some("UTC")).expect("UTC"),
            session_id_timers: None,
            store: Some(Arc::new(MemoryStore::new())),
            jag_words: fastrsc_server::protocol::JagWords::of(None, None),
        };
        let mut server = GameServer::boot(loaded.config, loaded.settings, loaded.image, loaded.census, host)
            .expect("the world boots");
        server.own_taps = Some(OwnTaps::new(1));
        Some(TapWorld { server, players: Vec::new(), sent: HashMap::new() })
    }

    fn taps(&mut self) -> &mut OwnTaps {
        self.server.own_taps.as_mut().expect("the taps")
    }

    /// A viewer of world `world` asking for `names` by slot.
    fn watch(&mut self, world: i32, names: &[Option<&str>]) -> Page {
        let (send, frames) = channel();
        let viewer = Arc::new(Viewer::new(Arc::new(PageOut(Mutex::new(send)))));
        let page = Page { frames, viewer };
        self.ask(&page, world, names);
        page
    }

    fn ask(&mut self, page: &Page, world: i32, names: &[Option<&str>]) {
        let names: Vec<Option<String>> = names.iter().map(|n| n.map(str::to_string)).collect();
        page.viewer.set(world, &names);
        self.taps().taps().due(&page.viewer);
    }

    /// A player of a client of `version` at the tile, its outbox in its family's framing.
    fn join(&mut self, name: &str, x: i32, y: i32, version: i32) -> PlayerId {
        let world = &mut self.server.world;
        let hash = fastrsc_server::protocol::names::username_to_hash(name);
        let mut player = Player::new(name, hash, world.skills.count(), world.image.definitions.prayers.len());
        player.membership.admitted().expect("a loaded player");
        player.logged_in = true;
        player.password = Some(String::new());
        player.level.copy_from_slice(&world.skills.min_levels);
        player.max_level.copy_from_slice(&world.skills.min_levels);
        player.mob.x = x;
        player.mob.y = y;
        let profile = ClientProfile::of(version, LoginLimits::NONE, false).expect("a client's profile");
        let family = profile.family;
        player.profile = Rc::new(profile);
        let p = world.make_player(player);
        world.hold_player(p);
        let index = world.roster_put(p).expect("a free slot") as i32;
        world.regions.moved_player(&mut world.players, p);
        let image = world.image.clone();
        let out = &mut world.player_mut(p).out;
        match codecs::framing(family) {
            Framing::Custom => {}
            Framing::Isaac => out.authentic(Isaac::new(&[index, 2, 3, 4]), family),
            f @ (Framing::Clear | Framing::U16) => out.plain(f, codecs::generator(family, Some(image))),
        }
        self.players.push(p);
        self.players.sort_by_key(|&q| self.server.world.player(q).index);
        p
    }

    /// `p` out of the world, as its departure takes it.
    fn leave(&mut self, p: PlayerId) {
        let world = &mut self.server.world;
        world.player_mut(p).logged_in = false;
        self.players.retain(|&q| q != p);
        world.regions.remove_player(&mut world.players, p);
        world.roster_take(p);
    }

    /// `p` a step to the tile, facing `sprite`.
    fn step(&mut self, p: PlayerId, x: i32, y: i32, sprite: i32) {
        let world = &mut self.server.world;
        let m = &mut world.player_mut(p).mob;
        m.x = x;
        m.y = y;
        m.sprite = sprite;
        m.has_moved = true;
        world.regions.moved_player(&mut world.players, p);
    }

    fn tick(&mut self) {
        self.update();
        self.cleanup();
    }

    /// The update phase: each player's view updates, flushed.
    fn update(&mut self) {
        let view = self.server.view.clone();
        view.borrow_mut().start_updates(&mut self.server.world);
        for &p in &self.players {
            view.borrow_mut().send_update_packets(&mut self.server.world, p).expect("the update");
            let sent = self.server.world.player_mut(p).out.take();
            self.sent.insert(p, sent);
        }
    }

    /// The cleanup: the taps' tick, the mobs' flags reset, the clock on.
    fn cleanup(&mut self) {
        self.server.own_taps_tick().expect("the taps' tick");
        for &p in &self.players {
            let player = self.server.world.player_mut(p);
            player.mob.has_moved = false;
            player.mob.sprite_changed = false;
            player.appearance_changed = false;
            player.mob.teleporting = false;
            player.mob.chat = None;
            player.mob.plugin_chat = false;
            player.mob.projectile = None;
            player.mob.damage_update = NO_DAMAGE;
            player.action_bubble = -1;
            player.hp_update = -1;
        }
        self.server.world.advance_tick();
    }

    /// What `p`'s seed is now.
    fn seed(&mut self, p: PlayerId) -> Vec<u8> {
        let state = self.server.client_state(p).expect("the client's state");
        view_seed::of(&self.server.world, p, &state).expect("the seed")
    }
}

fn crowd(w: &mut TapWorld) -> [PlayerId; 3] {
    let a = w.join("Alpha", 120, 648, CUSTOM);
    let b = w.join("Bravo", 121, 649, R235);
    let c = w.join("Charlie", 122, 650, R203);
    [a, b, c]
}

/// Each player of each family is sent the same bytes each tick whether or not it is tapped; a tapped character's
/// viewers are handed what its outbox gave its connection, before any ISAAC encoding, one copy for all of them.
#[test]
fn a_tap_changes_no_byte_sent_and_copies_each_flush_once() {
    let Some(mut tapped) = TapWorld::new() else { return };
    let mut plain = TapWorld::new().expect("the world");
    let a = crowd(&mut tapped);
    let b = crowd(&mut plain);
    let one = tapped.watch(1, &[Some("Alpha"), Some("Bravo"), Some("Charlie")]);
    let two = tapped.watch(1, &[Some("alpha")]);
    for t in 0..6 {
        for (x, ps) in [(&mut tapped, a), (&mut plain, b)] {
            let (x0, y0) = (x.server.world.player(ps[0]).mob.x, x.server.world.player(ps[0]).mob.y);
            x.step(ps[0], x0 + 1, y0, 2);
            let (x1, y1) = (x.server.world.player(ps[1]).mob.x, x.server.world.player(ps[1]).mob.y);
            x.step(ps[1], x1, y1 + if t % 2 == 0 { 1 } else { -1 }, 4);
            x.server.world.player_mut(ps[2]).action_bubble = 10 + t;
        }
        tapped.tick();
        plain.tick();
        for i in 0..a.len() {
            assert_eq!(plain.sent[&b[i]], tapped.sent[&a[i]], "player {i} tick {t}");
        }
    }
    let mut seeds = 0;
    let mut last_alpha = None;
    while let Some(f) = one.poll(200) {
        if f.kind == SEED {
            seeds += 1;
        } else if f.kind == BYTES && f.slot == 0 {
            last_alpha = Some(f);
        }
    }
    assert_eq!(3, seeds);
    let last_alpha = last_alpha.expect("Alpha's bytes");
    assert_eq!(tapped.sent[&a[0]], last_alpha.payload, "a custom client's bytes have no cipher");
    let mut two_last = None;
    while let Some(f) = two.poll(200) {
        if f.kind == BYTES {
            two_last = Some(f);
        }
    }
    assert_eq!(Some(last_alpha.at), two_last.map(|f| f.at), "one copy a flush");
}

/// A tap starts with a seed of the view after that tick's flush, then the next ticks' bytes.
#[test]
fn a_tap_is_a_seed_then_each_ticks_bytes() {
    let Some(mut w) = TapWorld::new() else { return };
    let p = w.join("Alpha", 120, 648, CUSTOM);
    w.tick();
    let page = w.watch(1, &[Some("Alpha")]);
    w.tick();
    let seed = page.next();
    assert_eq!((SEED, 0), (seed.kind, seed.slot));
    assert_eq!(w.seed(p), seed.payload);
    w.step(p, 121, 648, 2);
    w.tick();
    let bytes = page.next();
    assert_eq!(BYTES, bytes.kind);
    assert_eq!(w.sent[&p], bytes.payload);
}

/// A name asked for before the character is online is tapped once it is, and ended when it leaves.
#[test]
fn a_name_waits_for_its_character_and_ends_with_it() {
    let Some(mut w) = TapWorld::new() else { return };
    let page = w.watch(1, &[None, Some("Alpha")]);
    w.tick();
    assert!(page.poll(100).is_none());
    let p = w.join("Alpha", 120, 648, CUSTOM);
    w.tick();
    let seed = page.next();
    assert_eq!((SEED, 1), (seed.kind, seed.slot));
    w.leave(p);
    w.tick();
    let end = page.next();
    assert_eq!((ENDED, 1), (end.kind, end.slot));
    assert!(w.server.world.player(p).out.tap.is_none());
    assert_eq!(0, w.taps().tapped());
    let again = w.join("Alpha", 120, 648, CUSTOM);
    w.tick();
    assert_eq!(SEED, page.next().kind, "tapped again when back");
    assert!(w.server.world.player(again).out.tap.is_some());
}

/// An INTEREST without the name, a WATCH of another world and a link gone each end the stream, and untap it.
#[test]
fn a_tap_ends_when_it_is_no_longer_asked_for() {
    let Some(mut w) = TapWorld::new() else { return };
    let p = w.join("Alpha", 120, 648, CUSTOM);
    w.join("Bravo", 121, 648, CUSTOM);
    let page = w.watch(1, &[Some("Alpha"), Some("Bravo")]);
    w.tick();
    assert_eq!(SEED, page.next().kind);
    assert_eq!(SEED, page.next().kind);
    w.ask(&page, 1, &[None, Some("Bravo")]);
    w.tick();
    assert_eq!(0, page.next_of(ENDED).slot);
    assert!(w.server.world.player(p).out.tap.is_none());
    w.ask(&page, 2, &[None, Some("Bravo")]);
    w.tick();
    assert_eq!(1, page.next_of(ENDED).slot);
    assert_eq!(0, w.taps().tapped());
    w.ask(&page, 1, &[Some("Alpha")]);
    w.tick();
    page.next_of(SEED);
    page.viewer.gone();
    let v = page.viewer.clone();
    w.taps().taps().due(&v);
    w.tick();
    assert_eq!(0, page.next_of(ENDED).slot);
    assert_eq!(0, w.taps().tapped());
}

/// A viewer's reseed seeds each of its streams again, and the others' not.
#[test]
fn a_reseed_seeds_that_viewer_again() {
    let Some(mut w) = TapWorld::new() else { return };
    w.join("Alpha", 120, 648, CUSTOM);
    let one = w.watch(1, &[Some("Alpha")]);
    let two = w.watch(1, &[Some("Alpha")]);
    w.tick();
    assert_eq!(SEED, one.next().kind);
    assert_eq!(SEED, two.next().kind);
    one.viewer.reseed();
    let v = one.viewer.clone();
    w.taps().taps().due(&v);
    w.tick();
    one.next_of(SEED);
    while let Some(f) = two.poll(200) {
        assert_eq!(BYTES, f.kind);
    }
}

/// A character's tick past the tap's bound is not handed over: its viewers are seeded again instead.
#[test]
fn a_tick_past_the_bound_is_a_reseed() {
    let Some(mut w) = TapWorld::new() else { return };
    let p = w.join("Alpha", 120, 648, CUSTOM);
    let page = w.watch(1, &[Some("Alpha")]);
    w.tick();
    assert_eq!(SEED, page.next().kind);
    for _ in 0..20 {
        let big = Outbound::Built(Built { opcode: 48, payload: vec![0; 60_000] });
        w.server.world.player_mut(p).out.send(&big).expect("sent");
    }
    w.tick();
    assert_eq!(SEED, page.next().kind, "the overflowed tick's bytes are dropped");
    assert!(page.poll(100).is_none());
}

/// A session attached beside the first leaves the stream as it is; where the first goes and the attached one is
/// first, as the sessions hand it over, the stream is that session's, seeded afresh from its view at the cleanup, the
/// tick's bytes dropped, then its bytes.
#[test]
fn a_promoted_session_is_seeded_afresh() {
    let Some(mut w) = TapWorld::new() else { return };
    let p = w.join("Alpha", 120, 648, CUSTOM);
    w.join("Bravo", 121, 649, CUSTOM);
    let page = w.watch(1, &[Some("Alpha")]);
    w.tick();
    assert_eq!(SEED, page.next().kind);
    let mut view = PlayerView::new();
    w.server.world.reset_view_of(&mut view);
    w.server.world.player_mut(p).attached.push(fastrsc_server::model::player::player::Attached {
        session: 7,
        out: Outbox::new(),
        view: Some(view),
    });
    w.step(p, 121, 648, 2);
    w.update();
    w.server.world.player_mut(p).attached[0].out.take();
    w.cleanup();
    let bytes = page.next();
    assert_eq!(BYTES, bytes.kind);
    assert_eq!(w.sent[&p], bytes.payload, "the first session's bytes");
    assert!(w.server.world.player(p).attached[0].out.tap.is_none());

    let mut beside = w.server.world.player_mut(p).attached.remove(0);
    let player = w.server.world.player_mut(p);
    std::mem::swap(&mut player.out, &mut beside.out);
    std::mem::swap(&mut player.view, beside.view.as_mut().expect("its view"));
    w.step(p, 122, 648, 2);
    w.tick();
    let seed = page.next();
    assert_eq!(SEED, seed.kind, "the promoted session's view is seeded, its tick's bytes dropped");
    assert_eq!(w.seed(p), seed.payload);
    // The first session's outbox, gone from the player, hands the stream nothing.
    beside.out.send(&Outbound::Built(Built { opcode: 48, payload: vec![1; 16] })).expect("sent");
    beside.out.take();
    assert!(w.server.world.player(p).out.tap.is_some());
    w.step(p, 123, 648, 2);
    w.tick();
    let bytes = page.next();
    assert_eq!(BYTES, bytes.kind);
    assert_eq!(w.sent[&p], bytes.payload, "the promoted session's bytes");
    assert!(page.poll(100).is_none());
}

/// A seat first, which is sent no client's bytes, ends the stream and is never seeded, a reseed asked or not; a
/// client's session first again is seeded and streamed.
#[test]
fn a_seat_as_first_session_ends_the_stream_until_a_client_is_first() {
    let Some(mut w) = TapWorld::new() else { return };
    let p = w.join("Alpha", 120, 648, CUSTOM);
    let page = w.watch(1, &[Some("Alpha")]);
    w.tick();
    assert_eq!(SEED, page.next().kind);

    let mut seat = Outbox::new();
    seat.plain(Framing::Custom, HostedGenerator::of(0));
    w.server.world.player_mut(p).out = seat;
    w.server.world.keep_npcs_only_view(p);
    w.server.world.player_mut(p).hosted = true;
    w.server.world.player_mut(p).view_npcs_only = true;
    w.step(p, 121, 648, 2);
    w.tick();
    let end = page.next();
    assert_eq!((ENDED, 0), (end.kind, end.slot));
    assert!(w.server.world.player(p).out.tap.is_none(), "a seat's outbox is not tapped");
    page.viewer.reseed();
    let v = page.viewer.clone();
    w.taps().taps().due(&v);
    w.step(p, 122, 648, 2);
    w.tick();
    assert!(page.poll(100).is_none(), "nothing while a seat is first");

    w.server.world.player_mut(p).out = Outbox::new();
    w.server.world.player_mut(p).view = PlayerView::new();
    w.server.world.reset_view(p);
    w.server.world.player_mut(p).hosted = false;
    w.server.world.player_mut(p).view_npcs_only = false;
    w.tick();
    let seed = page.next();
    assert_eq!(SEED, seed.kind);
    assert_eq!(w.seed(p), seed.payload);
    w.step(p, 123, 648, 2);
    w.tick();
    let bytes = page.next();
    assert_eq!(BYTES, bytes.kind);
    assert_eq!(w.sent[&p], bytes.payload);
}

/// A character asked for while a seat is its first session is seeded once a client's is.
#[test]
fn a_seat_only_character_is_seeded_once_a_client_is_first() {
    let Some(mut w) = TapWorld::new() else { return };
    let p = w.join("Alpha", 120, 648, CUSTOM);
    w.server.world.player_mut(p).out.plain(Framing::Custom, HostedGenerator::of(0));
    w.server.world.player_mut(p).hosted = true;
    w.server.world.player_mut(p).view_npcs_only = true;
    let page = w.watch(1, &[Some("Alpha")]);
    w.tick();
    w.tick();
    assert!(page.poll(100).is_none());
    assert!(w.server.world.player(p).out.tap.is_none());

    w.server.world.player_mut(p).out = Outbox::new();
    w.server.world.player_mut(p).view = PlayerView::new();
    w.server.world.reset_view(p);
    w.server.world.player_mut(p).hosted = false;
    w.server.world.player_mut(p).view_npcs_only = false;
    w.tick();
    let seed = page.next();
    assert_eq!(SEED, seed.kind);
    assert_eq!(w.seed(p), seed.payload);
}
