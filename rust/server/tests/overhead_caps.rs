//! What a client draws over the mobs in its lists stays within its overhead slots each frame.
//! Deliberate deviations (design §2, U254, U255, U256): health bars and action bubbles past them are not sent, the viewer's own and its
//! fight's always are, the nearest first; chat lines past them wait in order in a bounded queue whose oldest goes when
//! it is full; a mob whose held overheads find no room stays out of the view; a crowd within the slots is sent what it
//! is sent with none. Needs the data root.

mod support;

use fastrsc_server::model::mob::{ChatLine, NO_DAMAGE};
use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::protocol::chat_cipher;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::view::ViewUpdater;
use fastrsc_server::view::overheads::{self, Overheads};
use fastrsc_server::view::view_updater::{self, local_players};
use fastrsc_world::spawn::NpcLoc;
use std::collections::HashMap;
use std::rc::Rc;

const X: i32 = 140;
const Y: i32 = 668;
const NPC_ID: i32 = 11;
const SEND_UPDATE_PLAYERS: u8 = 234;
const SEND_UPDATE_NPC: u8 = 104;
/// The client's own timers, in whole ticks of 32 logic cycles: a bar's 200 cycles, a bubble's and a line's 150.
const CLIENT_TICKS: [i32; 3] = [7, 5, 5];

/// A player update's or an NPC update's entry: its mob's index, its type, a line's text.
#[derive(Clone, Debug)]
struct Entry {
    index: i32,
    kind: u8,
    text: Option<String>,
}

fn r235() -> ClientProfile {
    ClientProfile::of(235, LoginLimits::NONE, false).expect("235's profile")
}

/// A world about the viewer, its players and NPCs, and what its client was sent.
struct Scene {
    world: GameWorld,
    updater: ViewUpdater,
    viewer: PlayerId,
    players: Vec<PlayerId>,
    npcs: Vec<NpcId>,
    /// The client's model: by kind, each player's and NPC's timer in ticks, counted down while in view.
    player_timers: [HashMap<i32, i32>; 3],
    npc_timers: [HashMap<NpcId, i32>; 3],
    player_entries: Vec<Entry>,
    npc_entries: Vec<Entry>,
    frames: Vec<Vec<u8>>,
}

impl Scene {
    fn new(profile: ClientProfile, players: usize, npcs: usize) -> Option<Scene> {
        let out = support::Out::default();
        let mut world = support::world("uranium.conf", &out)?;
        let profile = Rc::new(profile);
        let add = |world: &mut GameWorld, name: String, k: i32, x: i32, y: i32| {
            let mut q = Player::new(name, 500 + i64::from(k), 18, 14);
            q.index = k;
            q.mob.x = x;
            q.mob.y = y;
            q.logged_in = true;
            q.profile = profile.clone();
            let p = world.make_player(q);
            world.hold_player(p);
            world.regions.moved_player(&mut world.players, p);
            p
        };
        let viewer = add(&mut world, "viewer".to_string(), 1, X, Y);
        let mut crowd = Vec::new();
        for i in 0..players as i32 {
            crowd.push(add(&mut world, format!("crowd{i:03}"), 2 + i, X - 7 + i % 15, Y - 7 + i / 15 % 15));
        }
        let mut ns = Vec::new();
        for i in 0..npcs as i32 {
            let (x, y) = (X - 6 + i % 13, Y + 6 - i / 13 % 13);
            let loc =
                NpcLoc { id: NPC_ID, start_x: x, start_y: y, min_x: x - 3, max_x: x + 3, min_y: y - 3, max_y: y + 3 };
            ns.push(world.register_npc(loc).expect("an NPC registers"));
        }
        let updater = ViewUpdater::new(&world);
        Some(Scene {
            world,
            updater,
            viewer,
            players: crowd,
            npcs: ns,
            player_timers: Default::default(),
            npc_timers: Default::default(),
            player_entries: Vec::new(),
            npc_entries: Vec::new(),
            frames: Vec::new(),
        })
    }

    fn p(&mut self, i: usize) -> &mut Player {
        self.world.player_mut(self.players[i])
    }

    fn me(&mut self) -> &mut Player {
        self.world.player_mut(self.viewer)
    }

    fn index(&self, p: PlayerId) -> i32 {
        self.world.player(p).index
    }

    fn npc_index(&self, n: NpcId) -> i32 {
        self.world.npc(n).index
    }

    fn overheads(&self) -> &Overheads {
        view_updater::overheads(&self.world.player(self.viewer).view)
    }

    fn holds(&self, k: i32) -> bool {
        local_players(&self.world.player(self.viewer).view).holds(k)
    }

    fn sees(&self, p: PlayerId) -> bool {
        self.world.player(self.viewer).view.players().any(|q| q == p)
    }

    /// One tick's view; the mobs' updates of the tick reset after it, as the tick's cleanup does.
    fn tick(&mut self) {
        self.updater.start_updates(&mut self.world);
        self.updater.send_update_packets(&mut self.world, self.viewer).expect("the view updates");
        let bytes = self.world.player_mut(self.viewer).out.take();
        self.frames = frames(&bytes);
        if self.world.player(self.viewer).profile.version == 235 {
            self.player_entries = entries(&self.frames, SEND_UPDATE_PLAYERS);
            self.npc_entries = entries(&self.frames, SEND_UPDATE_NPC);
            self.model();
        }
        let mut all = self.players.clone();
        all.push(self.viewer);
        for p in all {
            let q = self.world.player_mut(p);
            q.mob.chat = None;
            q.mob.plugin_chat = false;
            q.action_bubble = -1;
            q.mob.damage_update = NO_DAMAGE;
            q.appearance_changed = false;
            q.mob.has_moved = false;
        }
        for &n in &self.npcs {
            let m = &mut self.world.npc_mut(n).mob;
            m.chat = None;
            m.damage_update = NO_DAMAGE;
            m.has_moved = false;
        }
        self.world.advance_tick();
    }

    /// The client's timers after the tick, and its draw of each kind within the slots.
    fn model(&mut self) {
        let me = self.index(self.viewer);
        let view = &self.world.player(self.viewer).view;
        for kind in 0..3 {
            for (k, t) in self.player_timers[kind].iter_mut() {
                if local_players(view).holds(*k) {
                    *t = (*t - 1).max(0);
                }
            }
            for (n, t) in self.npc_timers[kind].iter_mut() {
                if view.sees_npc(*n) {
                    *t = (*t - 1).max(0);
                }
            }
        }
        let by_index: HashMap<i32, NpcId> = self.npcs.iter().map(|&n| (self.world.npc(n).index, n)).collect();
        for e in &self.player_entries {
            let kind = match e.kind {
                0 => overheads::BUBBLES,
                2 => overheads::BARS,
                1 | 6 => overheads::CHAT,
                _ => continue,
            };
            if e.index != me {
                self.player_timers[kind].insert(e.index, CLIENT_TICKS[kind]);
            }
        }
        for e in &self.npc_entries {
            let kind = if e.kind == 1 { overheads::CHAT } else { overheads::BARS };
            self.npc_timers[kind].insert(by_index[&e.index], CLIENT_TICKS[kind]);
        }
        let slots = self.world.player(self.viewer).profile.overhead_slots;
        for kind in 0..3 {
            let players = self.player_timers[kind].iter().filter(|&(k, &t)| t > 0 && local_players(view).holds(*k));
            let npcs = self.npc_timers[kind].iter().filter(|&(n, &t)| t > 0 && view.sees_npc(*n));
            let drawn = 1 + players.count() + npcs.count();
            assert!(drawn as i32 <= slots, "kind {kind}: the client draws {drawn}");
        }
    }

    fn of(entries: &[Entry], kind: u8) -> Vec<i32> {
        entries.iter().filter(|e| e.kind == kind).map(|e| e.index).collect()
    }

    fn lines(entries: &[Entry]) -> Vec<String> {
        entries.iter().filter_map(|e| e.text.clone()).collect()
    }

    fn in_view(&self) -> Vec<PlayerId> {
        self.world.player(self.viewer).view.players().collect()
    }

    fn moved(&mut self, p: PlayerId, x: i32) {
        let q = self.world.player_mut(p);
        q.mob.x = x;
        q.mob.has_moved = true;
        self.world.regions.moved_player(&mut self.world.players, p);
    }
}

fn typed(s: &str) -> Option<ChatLine> {
    Some(ChatLine::typed(s.to_string(), None, false))
}

/// The frames of an outbox, each a u16 of its own size, the opcode and the payload: the opcode and the payload.
fn frames(b: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < b.len() {
        let size = usize::from(b[at]) << 8 | usize::from(b[at + 1]);
        out.push(b[at + 2..at + size].to_vec());
        at += size;
    }
    out
}

fn line(f: &[u8], at: usize) -> (String, usize) {
    let text = chat_cipher::decode(&f[at..]);
    let n = chat_cipher::encode(&text).expect("a line encodes").len();
    (text, n)
}

fn zero_quoted_end(b: &[u8], at: usize) -> usize {
    assert_eq!(b[at], 0);
    let mut i = at + 1;
    while b[i] != 0 {
        i += 1;
    }
    i + 1
}

/// The 235 entries of the frames of `opcode`, in order.
fn entries(frames: &[Vec<u8>], opcode: u8) -> Vec<Entry> {
    let mut out = Vec::new();
    for f in frames {
        assert!(f.len() <= 5000, "a packet within the client's buffer");
        if f[0] != opcode {
            continue;
        }
        let count = usize::from(f[1]) << 8 | usize::from(f[2]);
        let mut at = 3;
        for _ in 0..count {
            let index = i32::from(f[at]) << 8 | i32::from(f[at + 1]);
            let kind = f[at + 2];
            at += 3;
            let mut text = None;
            if opcode == SEND_UPDATE_NPC {
                if kind == 1 {
                    at += 2;
                    let (t, n) = line(f, at);
                    text = Some(t);
                    at += n;
                } else {
                    at += 3;
                }
            } else {
                match kind {
                    0 => at += 2,
                    1 | 6 => {
                        at += if kind == 1 { 1 } else { 0 };
                        let (t, n) = line(f, at);
                        text = Some(t);
                        at += n;
                    }
                    2 => at += 3,
                    5 => {
                        at += 2;
                        at = zero_quoted_end(f, zero_quoted_end(f, at));
                        at += 1 + usize::from(f[at]) + 6;
                    }
                    other => panic!("an entry of type {other}"),
                }
            }
            out.push(Entry { index, kind, text });
        }
        assert_eq!(f.len(), at, "the packet ends after its count of entries");
    }
    out
}

#[test]
fn bars_of_a_crowd_of_fights_stay_within_the_slots_and_the_viewers_own_fight_always_shows() {
    let Some(mut s) = Scene::new(r235(), 40, 60) else { return };
    let opponent = s.npcs[59];
    s.me().mob.opponent = Some(MobRef::Npc(opponent));
    s.me().mob.sprite = 8;
    let viewer = s.viewer;
    s.world.npc_mut(opponent).mob.opponent = Some(MobRef::Player(viewer));
    s.world.npc_mut(opponent).mob.sprite = 9;
    let me = s.index(viewer);
    let theirs = s.npc_index(opponent);
    for t in 0..30 {
        s.me().mob.damage_update = 1;
        s.world.npc_mut(opponent).mob.damage_update = 1;
        if t % 3 == 0 {
            for i in 0..s.players.len() {
                s.p(i).mob.damage_update = 0;
            }
            for &n in &s.npcs {
                s.world.npc_mut(n).mob.damage_update = 2;
            }
        }
        s.tick();
        if t == 0 {
            assert_eq!(Scene::of(&s.player_entries, 2).len(), 41, "the viewer's own bar and the 40 players'");
            assert_eq!(
                Scene::of(&s.npc_entries, 2).len(),
                5,
                "the opponent's, then the 4 nearest NPCs' as far as the slots go"
            );
        }
        assert!(Scene::of(&s.player_entries, 2).contains(&me), "{t}: the viewer's own bar");
        assert!(Scene::of(&s.npc_entries, 2).contains(&theirs), "{t}: its opponent's bar");
        assert!(s.overheads().live(overheads::BARS) <= 49, "{t}: {} live", s.overheads().live(overheads::BARS));
    }
}

#[test]
fn bubbles_of_80_miners_go_nearest_first_and_the_viewers_own_always() {
    let Some(mut s) = Scene::new(r235(), 80, 0) else { return };
    let me = s.index(s.viewer);
    for t in 0..20 {
        s.me().action_bubble = 1263;
        for i in 0..s.players.len() {
            s.p(i).action_bubble = 156;
        }
        s.tick();
        let sent = Scene::of(&s.player_entries, 0);
        assert!(sent.contains(&me), "{t}: the viewer's own bubble");
        if t == 0 {
            assert_eq!(sent.len(), 50, "the viewer's own and 49");
            let (mut farthest_sent, mut nearest_left) = (0, i32::MAX);
            for &p in &s.players {
                let q = s.world.player(p);
                let d = (q.mob.x - X).abs().max((q.mob.y - Y).abs());
                if sent.contains(&q.index) {
                    farthest_sent = farthest_sent.max(d);
                } else {
                    nearest_left = nearest_left.min(d);
                }
            }
            assert!(farthest_sent <= nearest_left, "nearest first: {farthest_sent} sent, {nearest_left} left");
        }
        assert!(s.overheads().live(overheads::BUBBLES) <= 49);
    }
}

#[test]
fn a_bubble_past_its_window_frees_its_slot() {
    let Some(mut s) = Scene::new(r235(), 50, 0) else { return };
    let late = s.index(s.players[49]);
    for i in 0..49 {
        s.p(i).action_bubble = 156;
    }
    s.tick();
    assert_eq!(Scene::of(&s.player_entries, 0).len(), 49, "49 fill the slots");
    let window = i32::from(overheads::WINDOW[overheads::BUBBLES]);
    for t in 1..=window {
        s.p(49).action_bubble = 156;
        s.tick();
        let sent = Scene::of(&s.player_entries, 0).contains(&late);
        assert_eq!(sent, t == window, "{t}: sent only once the window has passed");
    }
}

#[test]
fn lines_past_the_slots_wait_and_each_arrives_once_in_order() {
    let Some(mut s) = Scene::new(r235(), 70, 0) else { return };
    s.tick();
    let mut order = Vec::new();
    for p in s.in_view() {
        let name = format!("hi from {}", s.world.player(p).username);
        s.world.player_mut(p).mob.chat = typed(&name);
        order.push(name);
    }
    assert_eq!(order.len(), 70);
    let mut heard = Vec::new();
    let window = usize::from(overheads::WINDOW[overheads::CHAT]);
    for t in 0..30 {
        s.tick();
        let lines = Scene::lines(&s.player_entries);
        if t == 0 {
            assert_eq!(lines.len(), 45, "the slots but the viewer's and the pinned ones'");
            assert_eq!(s.overheads().waiting(), 25);
        } else if t < window {
            assert!(lines.is_empty(), "{t}: no room until the window passes");
        }
        heard.extend(lines);
    }
    assert_eq!(heard, order, "every line once, in order");
    assert_eq!(s.overheads().waiting(), 0);
}

#[test]
fn a_speakers_lines_wait_behind_each_other() {
    let Some(mut s) = Scene::new(r235(), 46, 0) else { return };
    s.tick();
    let last = s.index(s.players[45]);
    for i in 0..45 {
        s.p(i).mob.chat = typed(&format!("fill {i}"));
    }
    s.tick();
    let mut heard = Vec::new();
    for t in 0..12 {
        if t < 3 {
            s.p(45).mob.chat = typed(&format!("line {t}"));
        }
        s.tick();
        for e in &s.player_entries {
            if e.index == last
                && let Some(text) = &e.text
            {
                heard.push(format!("{t} {text}"));
            }
        }
    }
    let open = usize::from(overheads::WINDOW[overheads::CHAT]) - 1;
    assert_eq!(
        heard,
        vec![format!("{open} line 0"), format!("{} line 1", open + 1), format!("{} line 2", open + 2)],
        "the first once the slots free, then one a tick, in order"
    );
}

#[test]
fn a_full_queue_drops_its_oldest_line() {
    let Some(mut s) = Scene::new(r235(), 45 + 51, 0) else { return };
    s.tick();
    for i in 0..45 {
        s.p(i).mob.chat = typed(&format!("fill {i}"));
    }
    s.tick();
    assert_eq!(s.overheads().live(overheads::CHAT), 45);
    let late = s.players[95];
    let mut waiting = Vec::new();
    for p in s.in_view() {
        let i = s.players.iter().position(|&q| q == p).expect("one of the crowd");
        if i >= 45 && p != late {
            s.world.player_mut(p).mob.chat = typed(&format!("wait {i}"));
            waiting.push(format!("wait {i}"));
        }
    }
    assert_eq!(waiting.len(), 50);
    s.tick();
    assert_eq!(s.overheads().waiting(), 50, "the queue holds the client's slots of lines");
    s.world.player_mut(late).mob.chat = typed("late");
    s.tick();
    assert_eq!(s.overheads().waiting(), 50, "still full");
    waiting.remove(0);
    waiting.push("late".to_string());
    let mut heard = Vec::new();
    for _ in 0..40 {
        s.tick();
        heard.extend(Scene::lines(&s.player_entries));
    }
    assert_eq!(heard, waiting, "the oldest dropped, the rest and the new one in order");
}

#[test]
fn the_viewers_own_line_and_one_said_to_it_never_wait() {
    let Some(mut s) = Scene::new(r235(), 50, 1) else { return };
    let talker = s.npcs[0];
    s.tick();
    for i in 0..50 {
        s.p(i).mob.chat = typed(&format!("fill {i}"));
    }
    s.tick();
    assert!(s.overheads().waiting() > 0, "the slots are full");
    s.me().mob.chat = typed("mine");
    s.me().mob.plugin_chat = true;
    let viewer = s.viewer;
    s.world.npc_mut(talker).mob.chat = Some(ChatLine::said("hello viewer".to_string(), Some(MobRef::Player(viewer))));
    s.tick();
    assert!(Scene::lines(&s.player_entries).contains(&"mine".to_string()), "the viewer's own line");
    assert!(Scene::lines(&s.npc_entries).contains(&"hello viewer".to_string()), "the line said to it");
}

#[test]
fn a_mob_whose_held_line_finds_no_room_stays_out_of_the_view() {
    let Some(mut s) = Scene::new(r235(), 46, 0) else { return };
    let walker = s.players[45];
    s.tick();
    s.world.player_mut(walker).mob.chat = typed("bye");
    s.tick();
    s.moved(walker, X + 30);
    s.tick();
    assert!(!s.sees(walker), "out of range");
    for i in 0..45 {
        s.p(i).mob.chat = typed(&format!("fill {i}"));
    }
    s.tick();
    s.moved(walker, X + 1);
    let mut back = None;
    for t in 0..12 {
        s.tick();
        if back.is_none() && s.sees(walker) {
            back = Some(t);
        }
    }
    assert_eq!(
        back,
        Some(usize::from(overheads::WINDOW[overheads::CHAT])),
        "back in view the tick after its held line has a slot"
    );
    assert!(s.holds(s.index(walker)));
}

/// A tick's doings within the slots: some speak, some swing, some are hit, an NPC or two speak or are hit.
fn act(s: &mut Scene, rng: &mut u64) {
    let mut next = |n: u64| {
        *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*rng >> 33) % n
    };
    for i in 0..s.players.len() {
        match next(20) {
            0 => {
                let text = format!("line {}", next(1000));
                s.p(i).mob.chat = typed(&text);
            }
            1 => s.p(i).action_bubble = 156,
            2 => s.p(i).mob.damage_update = next(5) as i32,
            _ => {}
        }
    }
    for j in 0..s.npcs.len() {
        let n = s.npcs[j];
        match next(30) {
            0 => {
                let text = format!("npc {}", next(1000));
                s.world.npc_mut(n).mob.chat = Some(ChatLine::said(text, None));
            }
            1 => s.world.npc_mut(n).mob.damage_update = next(3) as i32,
            _ => {}
        }
    }
}

#[test]
fn a_crowd_within_the_slots_is_sent_as_with_no_cap() {
    let Some(mut capped) = Scene::new(r235(), 40, 20) else { return };
    let mut open_profile = r235();
    open_profile.overhead_slots = 100_000;
    let mut open = Scene::new(open_profile, 40, 20).expect("the world built before");
    let mut seed = 5u64;
    for t in 0..40 {
        let (mut a, mut b) = (seed, seed);
        act(&mut capped, &mut a);
        act(&mut open, &mut b);
        seed = a;
        capped.tick();
        open.tick();
        assert_eq!(capped.frames, open.frames, "{t}: the frames");
    }
}

#[test]
fn each_family_has_its_slots_and_a_custom_client_takes_149_others() {
    for v in [38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235] {
        let p = ClientProfile::of(v, LoginLimits::NONE, false).expect("a profile");
        assert_eq!(p.overhead_slots, 50, "{v}'s slots");
    }
    let custom = ClientProfile::of(10010, LoginLimits::NONE, false).expect("the custom profile");
    assert_eq!(custom.overhead_slots, 150);
    let Some(mut s) = Scene::new(custom, 200, 0) else { return };
    for _ in 0..3 {
        for i in 0..s.players.len() {
            s.p(i).action_bubble = 156;
        }
        s.tick();
    }
    assert_eq!(s.overheads().live(overheads::BUBBLES), 149);
}
