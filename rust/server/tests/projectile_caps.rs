//! The projectiles in flight a client draws stay within its projectile slots each frame, so that its scene's sprites
//! stay within its 1,000: a deliberate deviation (design §2, U261). Past them the viewer's own and those aimed at it
//! are sent, then the nearest; a caster whose last is in flight still goes again; a view within the slots is sent what
//! it is sent with none. Needs the data root.

mod support;

use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId, Projectile};
use fastrsc_server::protocol::chat_cipher;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::view::ViewUpdater;
use fastrsc_server::view::overheads;
use fastrsc_server::view::view_updater::{self, local_players};
use fastrsc_world::spawn::NpcLoc;
use std::collections::HashMap;
use std::rc::Rc;

const X: i32 = 140;
const Y: i32 = 668;
const NPC_ID: i32 = 11;
const SEND_UPDATE_PLAYERS: u8 = 234;
const MAGIC: i32 = 1;
/// The client's own timer, 40 logic cycles, in whole ticks of 32.
const CLIENT_TICKS: i32 = 2;

fn r235() -> ClientProfile {
    ClientProfile::of(235, LoginLimits::NONE, false).expect("235's profile")
}

fn custom() -> ClientProfile {
    ClientProfile::of(10010, LoginLimits::NONE, false).expect("the custom profile")
}

/// A world about the viewer, its players and NPCs, and what its client was sent.
struct Scene {
    world: GameWorld,
    updater: ViewUpdater,
    viewer: PlayerId,
    players: Vec<PlayerId>,
    npcs: Vec<NpcId>,
    /// The client's model: each player's projectile timer in ticks, counted down while in view.
    timers: HashMap<i32, i32>,
    /// The player update's entries of the tick: each one's index and type.
    entries: Vec<(i32, u8)>,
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
            timers: HashMap::new(),
            entries: Vec::new(),
            frames: Vec::new(),
        })
    }

    fn index(&self, p: PlayerId) -> i32 {
        self.world.player(p).index
    }

    fn fire(&mut self, from: MobRef, at: MobRef, kind: i32) {
        self.world.mob_mut(from).projectile = Some(Projectile { victim: at, r#type: kind });
    }

    fn live(&self) -> i32 {
        view_updater::overheads(&self.world.player(self.viewer).view).live(overheads::PROJECTILES)
    }

    /// One tick's view; the mobs' projectiles of the tick reset after it, as the tick's cleanup does.
    fn tick(&mut self) {
        self.updater.start_updates(&mut self.world);
        self.updater.send_update_packets(&mut self.world, self.viewer).expect("the view updates");
        let bytes = self.world.player_mut(self.viewer).out.take();
        self.frames = frames(&bytes);
        if self.world.player(self.viewer).profile.version == 235 {
            self.entries = entries(&self.frames);
            self.model();
        }
        let mut all = self.players.clone();
        all.push(self.viewer);
        for p in all {
            let q = self.world.player_mut(p);
            q.mob.projectile = None;
            q.mob.has_moved = false;
        }
        for &n in &self.npcs {
            let m = &mut self.world.npc_mut(n).mob;
            m.projectile = None;
            m.has_moved = false;
        }
        self.world.advance_tick();
    }

    /// The client's timers after the tick, and its draw of the projectiles within the slots.
    fn model(&mut self) {
        let me = self.index(self.viewer);
        let view = &self.world.player(self.viewer).view;
        for (k, t) in self.timers.iter_mut() {
            if local_players(view).holds(*k) {
                *t = (*t - 1).max(0);
            }
        }
        for &(k, kind) in &self.entries {
            if (kind == 3 || kind == 4) && k != me {
                self.timers.insert(k, CLIENT_TICKS);
            }
        }
        let drawn = 1 + self.timers.iter().filter(|&(k, &t)| t > 0 && local_players(view).holds(*k)).count();
        let slots = self.world.player(self.viewer).profile.projectile_slots;
        assert!(drawn as i32 <= slots, "the client draws {drawn} projectiles");
    }

    /// The casters of the projectiles sent this tick, by index.
    fn shots(&self) -> Vec<i32> {
        self.entries.iter().filter(|&&(_, kind)| kind == 3 || kind == 4).map(|&(k, _)| k).collect()
    }

    fn distance(&self, p: PlayerId) -> i32 {
        let q = self.world.player(p);
        (q.mob.x - X).abs().max((q.mob.y - Y).abs())
    }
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

fn zero_quoted_end(b: &[u8], at: usize) -> usize {
    assert_eq!(b[at], 0);
    let mut i = at + 1;
    while b[i] != 0 {
        i += 1;
    }
    i + 1
}

/// The 235 player updates' entries, in order: each one's index and type.
fn entries(frames: &[Vec<u8>]) -> Vec<(i32, u8)> {
    let mut out = Vec::new();
    for f in frames {
        if f[0] != SEND_UPDATE_PLAYERS {
            continue;
        }
        let count = usize::from(f[1]) << 8 | usize::from(f[2]);
        let mut at = 3;
        for _ in 0..count {
            let index = i32::from(f[at]) << 8 | i32::from(f[at + 1]);
            let kind = f[at + 2];
            at += 3;
            match kind {
                0 => at += 2,
                1 | 6 => {
                    at += if kind == 1 { 1 } else { 0 };
                    let text = chat_cipher::decode(&f[at..]);
                    at += chat_cipher::encode(&text).expect("a line encodes").len();
                }
                2 => at += 3,
                3 | 4 => at += 4,
                5 => {
                    at += 2;
                    at = zero_quoted_end(f, zero_quoted_end(f, at));
                    at += 1 + usize::from(f[at]) + 6;
                }
                other => panic!("an entry of type {other}"),
            }
            out.push((index, kind));
        }
        assert_eq!(f.len(), at, "the packet ends after its count of entries");
    }
    out
}

#[test]
fn a_full_view_past_the_slots_shows_the_viewers_own_those_aimed_at_it_and_the_nearest() {
    let Some(mut s) = Scene::new(r235(), 100, 1) else { return };
    let target = MobRef::Npc(s.npcs[0]);
    let viewer = s.viewer;
    let me = s.index(viewer);
    let at_viewer = [s.players[97], s.players[98], s.players[99]];
    for t in 0..20 {
        s.fire(MobRef::Player(viewer), target, MAGIC);
        for i in 0..s.players.len() {
            let p = s.players[i];
            let at = if at_viewer.contains(&p) { MobRef::Player(viewer) } else { target };
            s.fire(MobRef::Player(p), at, MAGIC);
        }
        s.tick();
        let sent = s.shots();
        assert!(sent.contains(&me), "{t}: the viewer's own");
        for &p in &at_viewer {
            assert!(sent.contains(&s.index(p)), "{t}: one aimed at the viewer");
        }
        if t == 0 {
            assert_eq!(sent.len(), 1 + 3 + 42, "the viewer's own, the 3 aimed at it, then the 42 nearest");
            let (mut farthest_sent, mut nearest_left) = (0, i32::MAX);
            for &p in s.players.iter().filter(|p| !at_viewer.contains(p)) {
                if sent.contains(&s.index(p)) {
                    farthest_sent = farthest_sent.max(s.distance(p));
                } else {
                    nearest_left = nearest_left.min(s.distance(p));
                }
            }
            assert!(farthest_sent <= nearest_left, "nearest first: {farthest_sent} sent, {nearest_left} left");
        }
        assert!(s.live() <= 49, "{t}: {} live", s.live());
    }
}

#[test]
fn a_caster_in_flight_goes_again_and_one_past_its_window_frees_its_slot() {
    let Some(mut s) = Scene::new(r235(), 46, 1) else { return };
    let target = MobRef::Npc(s.npcs[0]);
    let late = s.players[45];
    let again = s.players[0];
    for i in 0..45 {
        let p = s.players[i];
        s.fire(MobRef::Player(p), target, MAGIC);
    }
    s.tick();
    assert_eq!(s.shots().len(), 45, "45 fill the slots past the viewer's own and the 4 kept");
    let window = i32::from(overheads::WINDOW[overheads::PROJECTILES]);
    for t in 1..=window {
        s.fire(MobRef::Player(late), target, MAGIC);
        if t == 1 {
            s.fire(MobRef::Player(again), target, MAGIC);
        }
        s.tick();
        let sent = s.shots();
        if t == 1 {
            assert!(sent.contains(&s.index(again)), "one in flight still goes again");
        }
        assert_eq!(sent.contains(&s.index(late)), t == window, "{t}: sent only once a slot is free");
    }
}

/// A tick's doings within the slots: some players fire at an NPC or a player, an NPC or two at a player.
fn act(s: &mut Scene, rng: &mut u64) {
    let mut next = |n: u64| {
        *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*rng >> 33) % n
    };
    let viewer = s.viewer;
    for i in 0..s.players.len() {
        let p = MobRef::Player(s.players[i]);
        match next(12) {
            0 => {
                let n = s.npcs[next(s.npcs.len() as u64) as usize];
                s.fire(p, MobRef::Npc(n), MAGIC);
            }
            1 => {
                let at = if next(2) == 0 { viewer } else { s.players[next(s.players.len() as u64) as usize] };
                s.fire(p, MobRef::Player(at), 2);
            }
            _ => {}
        }
    }
    for j in 0..s.npcs.len() {
        if next(25) == 0 {
            let at = s.players[next(s.players.len() as u64) as usize];
            s.fire(MobRef::Npc(s.npcs[j]), MobRef::Player(at), 2);
        }
    }
}

#[test]
fn a_view_within_the_slots_is_sent_as_with_no_cap() {
    for make in [r235 as fn() -> ClientProfile, custom] {
        let Some(mut capped) = Scene::new(make(), 40, 20) else { return };
        let mut open_profile = make();
        open_profile.projectile_slots = 100_000;
        let mut open = Scene::new(open_profile, 40, 20).expect("the world built before");
        let mut seed = 9u64;
        for t in 0..40 {
            let (mut a, mut b) = (seed, seed);
            act(&mut capped, &mut a);
            act(&mut open, &mut b);
            seed = a;
            capped.tick();
            open.tick();
            assert!(capped.live() < 45, "{t}: within the slots, {}", capped.live());
            assert_eq!(capped.frames, open.frames, "{t}: the frames");
        }
    }
}

#[test]
fn each_family_has_its_slots_and_the_custom_client_counts_its_npcs_projectiles_too() {
    for v in [38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235] {
        let p = ClientProfile::of(v, LoginLimits::NONE, false).expect("a profile");
        assert_eq!(p.projectile_slots, 50, "{v}'s slots");
        assert_eq!(p.max_ground_items, 393, "{v}'s ground items");
        assert!(
            1 + p.max_players_in_view + p.projectile_slots + 255 + p.max_ground_items + 50 <= 1000,
            "{v}'s sprites"
        );
    }
    let c = custom();
    assert_eq!(c.projectile_slots, 50);
    assert_eq!(c.max_ground_items, 389);
    assert!(1 + c.max_players_in_view + c.projectile_slots + 255 + c.max_ground_items + 50 <= 1000);
    for profile in [r235(), custom()] {
        let is_custom = profile.custom_client();
        let Some(mut s) = Scene::new(profile, 20, 60) else { return };
        let last = MobRef::Npc(*s.npcs.last().expect("NPCs"));
        let first = MobRef::Player(s.players[0]);
        for _ in 0..3 {
            for i in 0..s.players.len() {
                s.fire(MobRef::Player(s.players[i]), last, MAGIC);
            }
            for j in 0..s.npcs.len() {
                s.fire(MobRef::Npc(s.npcs[j]), first, 2);
            }
            s.tick();
        }
        assert_eq!(s.live(), if is_custom { 45 } else { 20 }, "the NPCs' count only where they are shown");
    }
}
