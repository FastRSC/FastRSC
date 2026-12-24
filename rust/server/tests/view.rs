//! The view against the Java server's: tests/vectors/ViewVectors.java ran each script of tests/vectors/view on the
//! Java classes, players of every client family built directly in a world of the data root, and wrote the bytes each
//! player's outbox took at each tick. Each script is replayed here the same way, twice, with the view's own checks
//! and without them, and every take is held to the Java server's bytes.
//!
//! The steps and the output's lines are ViewVectors.java's. A missing file fails its test.

#![forbid(unsafe_code)]

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::model::mob::{ChatLine, NO_DAMAGE, Projectile};
use fastrsc_server::model::npc::HITS;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::{GameWorld, ItemId, MobRef, NpcId, ObjectId, Player, PlayerId};
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::rng::Streams;
use fastrsc_server::view::{ViewUpdater, view_seed};
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

const PLAYERS: usize = 320;
const SLOTS: usize = 64;

fn int(s: &str) -> i32 {
    s.parse().unwrap_or_else(|e| panic!("{s} is no int: {e}"))
}

fn flag(s: &str) -> bool {
    s == "1"
}

fn hex(b: &[u8]) -> String {
    if b.is_empty() {
        return "-".to_string();
    }
    b.iter().map(|v| format!("{v:02x}")).collect()
}

fn read(name: &str) -> String {
    use std::io::Read;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/view").join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text
}

struct Run {
    world: GameWorld,
    updater: ViewUpdater,
    players: Vec<Option<PlayerId>>,
    items: Vec<Option<ItemId>>,
    objects: Vec<Option<ObjectId>>,
    tick: i32,
    /// Whether the script's `check` steps are taken; else the view runs without its checks.
    checks: bool,
    out: Vec<String>,
    /// The takes that were not empty, by the family of the player's client.
    takes: BTreeMap<Family, usize>,
}

fn build(a: &[&str]) -> Option<(GameWorld, ViewUpdater)> {
    let data_root = support::common::data_root()?;
    let overrides: BTreeMap<String, String> = a[3..]
        .iter()
        .map(|o| {
            let (key, value) = o.split_once('=').expect("an override is key=value");
            (key.to_string(), value.to_string())
        })
        .collect();
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    if a[2] == "1" {
        world.populate().expect("the world populates");
    }
    let updater = ViewUpdater::new(&world);
    Some((world, updater))
}

impl Run {
    fn p(&self, s: &str) -> Option<PlayerId> {
        self.players[int(s) as usize]
    }

    fn npc(&self, s: &str) -> Option<NpcId> {
        let i = int(s);
        if i >= 0 && (i as usize) < self.world.npc_count { self.world.npcs[i as usize] } else { None }
    }

    /// `p<k>`, `n<index>` or `-`.
    fn mob(&self, s: &str) -> Option<MobRef> {
        match s.as_bytes()[0] {
            b'-' => None,
            b'p' => self.p(&s[1..]).map(MobRef::Player),
            _ => self.npc(&s[1..]).map(MobRef::Npc),
        }
    }

    fn player(&mut self, s: &str) -> Option<&mut Player> {
        self.p(s).map(|p| self.world.player_mut(p))
    }

    fn exec(&mut self, a: &[&str]) {
        match a[0] {
            "check" => {
                if self.checks {
                    self.updater.check_packed(flag(a[1]));
                }
            }
            "player" => {
                let k = int(a[1]) as usize;
                let mut q = Player::new(format!("p{k}"), 500 + k as i64, 18, 14);
                q.index = k as i32;
                q.mob.x = int(a[3]);
                q.mob.y = int(a[4]);
                q.logged_in = true;
                q.profile =
                    Rc::new(ClientProfile::of(int(a[2]), LoginLimits::NONE, false).expect("a client's version"));
                let family = q.profile.family;
                let framing = codecs::framing(family);
                if framing == Framing::Isaac {
                    q.out.authentic(Isaac::new(&[0, 0, 0, 0]), family);
                } else if framing != Framing::Custom {
                    q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone())));
                }
                let p = self.world.make_player(q);
                self.world.hold_player(p);
                self.world.regions.moved_player(&mut self.world.players, p);
                self.players[k] = Some(p);
            }
            "move" | "tele" => {
                if let Some(p) = self.p(a[1]) {
                    let q = self.world.player_mut(p);
                    q.mob.x = int(a[2]);
                    q.mob.y = int(a[3]);
                    if a[0] == "move" {
                        q.mob.has_moved = true;
                    } else {
                        q.mob.teleporting = true;
                    }
                    self.world.regions.moved_player(&mut self.world.players, p);
                }
            }
            "sprite" => {
                if let Some(q) = self.player(a[1]) {
                    q.mob.sprite = int(a[2]);
                    q.mob.sprite_changed = true;
                }
            }
            "logout" => {
                if let Some(q) = self.player(a[1]) {
                    q.logged_in = false;
                }
            }
            "unreg" => {
                if let Some(q) = self.player(a[1]) {
                    q.unregistering = flag(a[2]);
                }
            }
            "gone" => {
                if let Some(p) = self.p(a[1]) {
                    self.world.regions.remove_player(&mut self.world.players, p);
                    self.world.player_mut(p).index = -1;
                    let mut view = std::mem::take(&mut self.world.player_mut(p).view);
                    self.world.release_view(&mut view);
                    self.world.release_player(p);
                    self.players[int(a[1]) as usize] = None;
                }
            }
            "look" => {
                if let Some(q) = self.player(a[1]) {
                    q.appearance_id = int(a[2]);
                    for (i, w) in a[3].split(',').enumerate() {
                        q.worn_items[i] = int(w);
                    }
                    q.hair_colour = int(a[4]);
                    q.top_colour = int(a[5]);
                    q.trouser_colour = int(a[6]);
                    q.skin_colour = int(a[7]);
                    q.appearance_changed = true;
                }
            }
            "stats" => {
                if let Some(q) = self.player(a[1]) {
                    for i in 0..q.level.len() {
                        q.level[i] = (int(a[2]) + i as i32 * 7) % 99 + 1;
                        q.max_level[i] = q.level[i];
                    }
                }
            }
            "chat" => {
                let recipient = self.mob(a[3]);
                if let Some(q) = self.player(a[1]) {
                    q.mob.chat =
                        Some(ChatLine { message: a[2].to_string(), recipient, muted: flag(a[4]), typed: !flag(a[5]) });
                    q.mob.plugin_chat = flag(a[5]);
                }
            }
            "bubble" => {
                if let Some(q) = self.player(a[1]) {
                    q.action_bubble = int(a[2]);
                }
            }
            "damage" => {
                if let Some(q) = self.player(a[1]) {
                    q.mob.damage_update = int(a[2]);
                }
            }
            "hp" => {
                if let Some(q) = self.player(a[1]) {
                    q.hp_update = q.index;
                }
            }
            "shot" => {
                if let (Some(victim), Some(q)) = (self.mob(a[2]), self.player(a[1])) {
                    q.mob.projectile = Some(Projectile { victim, r#type: int(a[3]) });
                }
            }
            "fight" => {
                if let (Some(other), Some(q)) = (self.mob(a[2]), self.player(a[1])) {
                    q.mob.opponent = Some(other);
                    q.mob.sprite = int(a[3]);
                    q.mob.sprite_changed = true;
                }
            }
            "unfight" => {
                if let Some(q) = self.player(a[1]) {
                    q.mob.opponent = None;
                    q.mob.sprite = int(a[2]);
                    q.mob.sprite_changed = true;
                }
            }
            "group" => {
                if let Some(q) = self.player(a[1]) {
                    q.group_id = int(a[2]);
                }
            }
            "cache" => {
                if let Some(q) = self.player(a[1]) {
                    let value = if a[3] == "b" { CacheValue::Bool(flag(a[4])) } else { CacheValue::Int(int(a[4])) };
                    q.cache.put(a[2], value);
                }
            }
            "privacy" => {
                if let Some(q) = self.player(a[1]) {
                    q.privacy[0] = int(a[2]);
                }
            }
            "friend" => {
                if let Some(q) = self.player(a[1]) {
                    q.friends.insert(500 + i64::from(int(a[2])), format!("p{}", a[2]));
                }
            }
            "ignore" => {
                if let Some(q) = self.player(a[1]) {
                    let hash = 500 + i64::from(int(a[2]));
                    if !q.ignores.contains(hash) {
                        q.ignores.push(hash);
                    }
                }
            }
            "ironman" => {
                if let Some(q) = self.player(a[1]) {
                    q.iron_man = int(a[2]);
                }
            }
            "changing" => {
                if let Some(q) = self.player(a[1]) {
                    q.changing_appearance = flag(a[2]);
                }
            }
            "icon" => {
                if let Some(q) = self.player(a[1]) {
                    q.preferred_icon = int(a[2]);
                }
            }
            "npcmove" | "npctele" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.x = int(a[2]);
                    s.mob.y = int(a[3]);
                    if a[0] == "npcmove" {
                        s.mob.has_moved = true;
                    } else {
                        s.mob.teleporting = true;
                    }
                    self.world.regions.moved(&mut self.world.npc_arena, n);
                }
            }
            "npcsprite" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.sprite = int(a[2]);
                    s.mob.sprite_changed = true;
                }
            }
            "npcchat" => {
                if let Some(n) = self.npc(a[1]) {
                    let recipient = self.mob(a[3]);
                    self.world.npc_mut(n).mob.chat = Some(ChatLine::said(a[2].to_string(), recipient));
                }
            }
            "npcdamage" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.damage_update = int(a[2]);
                    s.level[HITS] = (s.level[HITS] - int(a[2]).max(0)).max(0);
                }
            }
            "npcshot" => {
                if let (Some(n), Some(victim)) = (self.npc(a[1]), self.mob(a[2])) {
                    self.world.npc_mut(n).mob.projectile = Some(Projectile { victim, r#type: int(a[3]) });
                }
            }
            "npcfight" => {
                if let (Some(n), Some(other)) = (self.npc(a[1]), self.mob(a[2])) {
                    let s = self.world.npc_mut(n);
                    s.mob.opponent = Some(other);
                    s.mob.sprite = int(a[3]);
                    s.mob.sprite_changed = true;
                }
            }
            "npcunfight" => {
                if let Some(n) = self.npc(a[1]) {
                    let s = self.world.npc_mut(n);
                    s.mob.opponent = None;
                    s.mob.sprite = int(a[2]);
                    s.mob.sprite_changed = true;
                }
            }
            "npcrespawn" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.npc_mut(n).respawning = flag(a[2]);
                }
            }
            "npcgone" => {
                if let Some(n) = self.npc(a[1]) {
                    self.world.unregister_npc(n).expect("an NPC unregisters");
                }
            }
            "npcnew" => {
                let (x, y) = (int(a[2]), int(a[3]));
                let loc = NpcLoc {
                    id: int(a[1]),
                    start_x: x,
                    start_y: y,
                    min_x: x - 2,
                    max_x: x + 2,
                    min_y: y - 2,
                    max_y: y + 2,
                };
                self.world.register_npc(loc).expect("an NPC registers");
            }
            "item" => {
                let slot = int(a[1]) as usize;
                let owner = if a[5] == "-" { None } else { self.p(a[5]) };
                let g = self.world.place_item(int(a[2]), int(a[3]), flag(a[4]), owner, int(a[6]), int(a[7]));
                self.world.ground.hold(g);
                if let Some(old) = self.items[slot].replace(g) {
                    self.world.ground.release(old);
                }
            }
            "take" => {
                if let Some(g) = self.items[int(a[1]) as usize].take() {
                    self.world.unregister_item(g);
                    self.world.ground.release(g);
                }
            }
            "scenery" => {
                let loc =
                    SceneryLoc { id: int(a[2]), x: int(a[3]), y: int(a[4]), direction: int(a[5]), r#type: int(a[6]) };
                self.objects[int(a[1]) as usize] = Some(self.world.register_scenery(loc).expect("a scenery registers"));
            }
            "rock" => {
                let loc = SceneryLoc { id: 98, x: int(a[2]), y: int(a[3]), direction: 0, r#type: 0 };
                let o = self.world.register_scenery(loc).expect("a scenery registers");
                self.world.scenery_changes.get_mut(o).perm_id = int(a[4]);
                self.objects[int(a[1]) as usize] = Some(o);
            }
            "unscenery" => {
                if let Some(o) = self.objects[int(a[1]) as usize].take()
                    && !self.world.scenery_changes.get(o).removed()
                {
                    self.world.unregister_scenery(o).expect("a scenery unregisters");
                }
            }
            "tick" => self.tick(),
            "skip" => self.world.skip_ticks(i64::from(int(a[1]))),
            "seed" => {
                if let Some(p) = self.p(a[1]) {
                    let seed = view_seed::of(&self.world, p, &[]).expect("a seed");
                    self.out.push(format!("seed {} {}", a[1], hex(&seed)));
                }
            }
            other => panic!("no step {other}"),
        }
    }

    /// The update phase and the cleanup of the update flags, then the tick's end, where every object nothing holds
    /// is taken back.
    fn tick(&mut self) {
        self.updater.start_updates(&mut self.world);
        for k in 0..self.players.len() {
            let Some(p) = self.players[k] else { continue };
            if let Err(e) = self.updater.send_update_packets(&mut self.world, p) {
                self.out.push(format!("! {k} {}", e.exception));
                self.world.player_mut(p).out.drop_frame();
            }
            let q = self.world.player_mut(p);
            let bytes = q.out.take();
            if !bytes.is_empty() {
                *self.takes.entry(q.profile.family).or_default() += 1;
            }
            self.out.push(format!("{} {k} {}", self.tick, hex(&bytes)));
        }
        for p in self.players.iter().flatten() {
            let q = self.world.player_mut(*p);
            q.mob.has_moved = false;
            q.mob.sprite_changed = false;
            q.appearance_changed = false;
            q.mob.teleporting = false;
            q.mob.chat = None;
            q.mob.plugin_chat = false;
            q.mob.projectile = None;
            q.mob.damage_update = NO_DAMAGE;
            q.action_bubble = -1;
            q.hp_update = -1;
        }
        for i in 0..self.world.npc_count {
            if let Some(n) = self.world.npcs[i] {
                let m = &mut self.world.npc_mut(n).mob;
                m.has_moved = false;
                m.sprite_changed = false;
                m.teleporting = false;
                m.damage_update = NO_DAMAGE;
                m.chat = None;
                m.plugin_chat = false;
                m.projectile = None;
            }
        }
        self.world.advance_tick();
        self.world.sweep();
        self.tick += 1;
    }
}

/// Where two takes first differ, for the failure's message.
fn difference(java: &str, rust: &str) -> String {
    let at = java.bytes().zip(rust.bytes()).position(|(a, b)| a != b).unwrap_or(java.len().min(rust.len()));
    let from = at.saturating_sub(40);
    format!(
        "they differ at byte {} of {} (Java) and {} (Rust)\n  Java: ..{}\n  Rust: ..{}",
        at / 2,
        java.len() / 2,
        rust.len() / 2,
        &java[from..java.len().min(at + 80)],
        &rust[from..rust.len().min(at + 80)]
    )
}

/// The script replayed and held to the Java server's output, line by line as it is written; the takes by family.
fn replay_with(name: &str, script: &str, expected: &[&str], checks: bool) -> Option<BTreeMap<Family, usize>> {
    let mut run: Option<Run> = None;
    let mut held = 0;
    let mut last_steps: Vec<&str> = Vec::new();
    for line in script.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            let (world, updater) = build(&a)?;
            run = Some(Run {
                world,
                updater,
                players: vec![None; PLAYERS],
                items: vec![None; SLOTS],
                objects: vec![None; SLOTS],
                tick: 0,
                checks,
                out: Vec::new(),
                takes: BTreeMap::new(),
            });
            continue;
        }
        let run = run.as_mut().expect("a script begins with its world");
        last_steps.push(line);
        run.exec(&a);
        for actual in run.out.drain(..) {
            let java = expected.get(held).copied().unwrap_or("<nothing>");
            if java != actual {
                let (ja, ra) = (java.rsplit(' ').next().unwrap_or(""), actual.rsplit(' ').next().unwrap_or(""));
                let who = actual.split(' ').nth(1).and_then(|k| k.parse::<usize>().ok()).and_then(|k| run.players[k]);
                let family = who.map_or("?", |p| run.world.player(p).profile.family.name());
                panic!(
                    "{name} (checks {checks}): line {} differs, a {family} client's\n  Java: {}\n  Rust: {}\n{}\nthe steps since the tick before, this one's last:\n{}",
                    held + 1,
                    &java[..java.len().min(60)],
                    &actual[..actual.len().min(60)],
                    difference(ja, ra),
                    last_steps.join("\n")
                );
            }
            held += 1;
        }
        if a[0] == "tick" {
            last_steps.clear();
        }
    }
    assert_eq!(held, expected.len(), "{name}: the Java server wrote more: {:?}", expected.get(held));
    run.map(|r| r.takes)
}

fn replay(name: &str, least: usize) {
    let script = read(&format!("{name}.script.gz"));
    let expected = read(&format!("{name}.txt.gz"));
    let expected: Vec<&str> = expected.lines().collect();
    let Some(takes) = replay_with(name, &script, &expected, true) else { return };
    let without = replay_with(name, &script, &expected, false).expect("the world built before");
    assert_eq!(takes, without, "{name}: the takes with the view's checks and without");
    let total: usize = takes.values().sum();
    let by_family: Vec<String> = takes.iter().map(|(f, n)| format!("{} {n}", f.name())).collect();
    println!("{name}: {total} takes held to the Java server's bytes, by family: {}", by_family.join(", "));
    assert!(total >= least, "{name}: {total} takes, fewer than the {least} its script is meant to give");
}

#[test]
fn the_mixed_views_are_the_java_servers() {
    replay("view-mixed", 10_000);
}

#[test]
fn the_views_of_a_world_with_notes_and_invisible_npcs_are_the_java_servers() {
    replay("view-cabbage", 8_000);
}

#[test]
fn the_views_at_a_view_distance_of_three_are_the_java_servers() {
    replay("view-far", 5_000);
}

#[test]
fn the_views_with_no_npc_cache_and_the_zone_change_are_the_java_servers() {
    replay("view-nocache", 1_500);
}

#[test]
fn a_crowds_views_are_the_java_servers() {
    replay("view-crowd", 10_000);
}
