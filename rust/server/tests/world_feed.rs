//! The world feed's frames, byte for byte against the Java server's goldens (the server's
//! `WorldFeedGoldenTest` holds the same files, which the map service's feed client reads in its own tests): a fixed walk
//! of a world sampled tick by tick, written by the recorder and the feed as a JSON reader and a binary reader read it.

mod support;

use fastrsc_server::feed::FeedRecorder;
use fastrsc_server::feed::world_feed::{DEFAULT_TICK_MS, Identity, Reader, WorldFeed};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::model::ground_item::GroundItem;
use fastrsc_server::model::mob::{ChatLine, NO_DAMAGE, Projectile};
use fastrsc_server::model::player::{CacheValue, Item};
use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::persist::game_log_row::Table;
use fastrsc_server::rng::Streams;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

/// `TestWorld.of(conf)`: the conf's world, not populated, seeded 1, its clock at 0.
fn test_world(conf: &str) -> Option<GameWorld> {
    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, conf, &BTreeMap::new()).expect("the conf loads");
    let tick = loaded.config.game.game_tick;
    Some(GameWorld::new(loaded.config, loaded.image, Streams::seeded(1), 0, tick))
}

/// The Java server's golden of `name`.
fn golden(name: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../server/src/test/resources/fastrsc/server/feed")
        .join(name);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(2 * b.len());
    for x in b {
        write!(s, "{x:02x}").expect("a string takes it");
    }
    s
}

struct Walk {
    world: GameWorld,
    feed: WorldFeed,
    players: Vec<PlayerId>,
    tick: i64,
    out: String,
    binary_out: String,
}

impl Walk {
    fn new() -> Option<Walk> {
        let mut world = test_world("uranium.conf")?;
        let feed = WorldFeed::new(
            Identity { world: 1, realm: "radium".to_string(), name: "1".to_string(), interval: 1 },
            DEFAULT_TICK_MS,
            Arc::new(|_: &str| {}),
        );
        let recorder = feed.recorder(&mut world);
        world.feed = Some(Box::new(recorder));
        Some(Walk { world, feed, players: Vec::new(), tick: 100, out: String::new(), binary_out: String::new() })
    }

    /// `TestWorld.player` and `resetWornItems`: a logged-in player at the tile in its region, its levels the minima,
    /// in the world list.
    fn join(&mut self, name: &str, index: i32, x: i32, y: i32) -> PlayerId {
        let skills = SkillTable::of(&self.world.config);
        let mut p = Player::new(name, fastrsc_server::protocol::names::username_to_hash(name), skills.count(), 0);
        p.index = index;
        p.mob.x = x;
        p.mob.y = y;
        p.logged_in = true;
        let n = p.level.len();
        p.level.copy_from_slice(&skills.min_levels[..n]);
        p.max_level.copy_from_slice(&skills.min_levels[..n]);
        let id = self.world.make_player(p);
        self.world.hold_player(id);
        self.world.regions.moved_player(&mut self.world.players, id);
        self.world.roster_put(id).expect("a free index");
        let q = self.world.player_mut(id);
        q.index = index;
        let (head, body) = (q.head_sprite, q.body_sprite);
        fastrsc_server::player::look::base(&mut q.worn_items, head, body);
        q.appearance_changed = true;
        self.players.push(id);
        id
    }

    fn npc(&mut self, id: i32, x: i32, y: i32) -> NpcId {
        let loc = NpcLoc { id, start_x: x, start_y: y, min_x: x - 3, max_x: x + 3, min_y: y - 3, max_y: y + 3 };
        let n = self.world.register_npc(loc).expect("an NPC registered");
        self.world.npc_mut(n).mob.teleporting = false;
        n
    }

    fn p(&mut self, id: PlayerId) -> &mut Player {
        self.world.player_mut(id)
    }

    /// One tick's cleanup, as the game server runs it, and the frames it sent the readers.
    fn sample(&mut self, r: &Reader, rb: &Reader) {
        let mut feed = self.world.feed.take().expect("the walk's recorder");
        assert!(feed.begin(&mut self.world, self.tick));
        for &p in &self.players {
            feed.player(&self.world, p);
            let q = self.world.player_mut(p);
            q.mob.has_moved = false;
            q.mob.sprite_changed = false;
            q.appearance_changed = false;
            q.mob.chat = None;
            q.mob.damage_update = NO_DAMAGE;
            q.action_bubble = -1;
            q.mob.projectile = None;
        }
        for i in 0..self.world.npc_count {
            let n = self.world.npcs[i];
            feed.npc(&self.world, i, n);
            if let Some(n) = n {
                let m = &mut self.world.npc_mut(n).mob;
                m.damage_update = NO_DAMAGE;
                m.chat = None;
                m.projectile = None;
            }
        }
        feed.end(&mut self.world);
        self.world.feed = Some(feed);
        self.tick += 1;
        assert!(self.feed.step(), "a sample handed over");
        while let Some(f) = r.take() {
            self.out.push_str(std::str::from_utf8(&f).expect("a JSON line"));
        }
        while let Some(f) = rb.take() {
            self.binary_out.push_str(&hex(&f));
            self.binary_out.push('\n');
        }
    }

    fn recorder(&mut self) -> &mut FeedRecorder {
        self.world.feed.as_mut().expect("the walk's recorder")
    }
}

/// Fails at the first line that differs.
fn same(name: &str, expected: &str, actual: &str) {
    let actual: Vec<String> = actual.lines().map(str::to_string).collect();
    support::same(name, expected, &actual);
}

/// The hello, a full snapshot, then a delta of each kind (a step, a hit with a dialogue line over the head, an NPC's
/// step with a line naming a player, an arrow from a player at an NPC and a spell back, an item placed, restacked and
/// taken, a player gone, an NPC gone, a login at a freed index wearing a helmet, a lone step, a player's drop placed
/// private and marked public as its owner's time runs out, a sword wielded and nothing else, every kind of chat, a
/// teleport's bubble and an opted-out player's telegrab bubble, a doorframe and a fire in the wilderness placed where
/// the boot had none, the fire burnt out, a live tick timed, and one timed with the memory read, of a fixed memory).
#[test]
fn the_frames_of_a_fixed_walk_are_the_golden_ones() {
    let Some(mut w) = Walk::new() else { return };
    let alpha = w.join("Alpha", 0, 120, 648);
    let bravo = w.join("Bravo", 1, 125, 650);
    w.join("Wilder", 2, 220, 300);
    let hider = w.join("Hider", 3, 122, 648);
    w.p(hider).flags.map_hidden = true;
    let staff = w.join("Staff", 4, 124, 648);
    w.p(staff).group_id = 3;
    w.p(staff).cache.put("invisible", CacheValue::Bool(true));
    w.p(alpha).level[3] = 7;
    w.p(alpha).mob.sprite = 4;
    let man = w.npc(11, 126, 649);
    let far = w.npc(11, 230, 310);
    let g0 = w.world.ground.make(GroundItem::new(10, 25, false, 0, 0, 130, 650, None));
    w.world.ground.add(g0);

    w.out.push_str(std::str::from_utf8(&w.feed.hello()).expect("a JSON line"));
    let r = w.feed.subscribe_with(64, false, false);
    let rb = w.feed.subscribe_with(64, true, false);
    let hello = hex(&w.feed.binary_hello());
    w.binary_out.push_str(&hello);
    w.binary_out.push('\n');
    w.sample(&r, &rb);
    w.sample(&r, &rb);
    w.p(alpha).mob.x = 121;
    w.p(alpha).mob.has_moved = true;
    w.sample(&r, &rb);
    w.p(bravo).mob.damage_update = 3;
    w.p(bravo).level[3] = 7;
    w.p(bravo).mob.chat = Some(ChatLine::said("hello".to_string(), Some(MobRef::Npc(man))));
    w.world.npc_mut(man).mob.x += 1;
    w.world.npc_mut(man).mob.chat = Some(ChatLine::said("Welcome, alpha!".to_string(), Some(MobRef::Player(bravo))));
    w.p(bravo).mob.projectile = Some(Projectile { victim: MobRef::Npc(man), r#type: 2 });
    w.world.npc_mut(man).mob.projectile = Some(Projectile { victim: MobRef::Player(bravo), r#type: 1 });
    w.sample(&r, &rb);
    let g = w.world.ground.make(GroundItem::new(20, 1, true, 0, 0, 131, 651, None));
    w.world.ground.add(g);
    w.sample(&r, &rb);
    w.world.ground.get_mut(g).amount = 2;
    w.world.ground.touched(g);
    w.sample(&r, &rb);
    w.world.ground.remove(g);
    w.world.ground.get_mut(g).removed = true;
    w.players.retain(|&p| p != bravo);
    w.world.roster_take(bravo);
    w.world.unregister_npc(man).expect("the NPC unregistered");
    w.sample(&r, &rb);
    let delta = w.join("Delta", 1, 126, 650);
    w.p(delta).inventory.push(Item::new(6, 1, false, true));
    w.p(hider).mob.x = 123;
    w.p(hider).mob.sprite = 2;
    w.p(hider).mob.has_moved = true;
    w.p(staff).mob.y = 649;
    w.p(staff).mob.sprite = 4;
    w.p(staff).mob.has_moved = true;
    w.world.npc_mut(far).mob.x += 1;
    w.world.npc_mut(far).mob.sprite = 2;
    w.sample(&r, &rb);
    w.p(hider).mob.x = 124;
    w.p(hider).mob.has_moved = true;
    w.sample(&r, &rb);
    w.world.place_item(10, 3, false, Some(alpha), 132, 652);
    w.sample(&r, &rb);
    let skip = w.world.scaled_game_ms(64_000) / i64::from(w.world.game_tick) + 1;
    w.world.skip_ticks(skip);
    w.sample(&r, &rb);
    w.p(alpha).inventory.push(Item::new(1, 1, false, true));
    w.sample(&r, &rb);
    w.p(alpha).mob.chat = Some(ChatLine::typed("Hi all".to_string(), None, false));
    w.world.game_log(Table::ChatLogs, Some(alpha), None, &["Alpha", "Hi all"]);
    w.world.game_log(Table::PrivateMessageLogs, Some(alpha), None, &["Alpha", "psst", "Charlie"]);
    w.world.game_log(Table::PrivateMessageLogs, Some(alpha), None, &["Alpha", "to everyone", "Global$"]);
    let mut feed = w.world.feed.take().expect("the walk's recorder");
    feed.clan_chat(&w.world, alpha, "Clan", "clan \"line\"");
    feed.heard_public(&w.world, staff, alpha);
    feed.heard_public(&w.world, hider, alpha);
    feed.heard_clan(&w.world, alpha, "Alpha", "Clan", "clan \"line\"");
    w.world.feed = Some(feed);
    w.sample(&r, &rb);
    fastrsc_server::player::walking::teleport(&mut w.world, alpha, 128, 656, true).expect("a teleport");
    fastrsc_server::player::walking::teleport_bubble(&mut w.world, hider, 133, 653, true).expect("a bubble");
    w.sample(&r, &rb);
    // The world is not populated: its boot has no scenery, and each object registered is one the boot lacks.
    w.world.register_scenery(SceneryLoc { id: 1, x: 134, y: 654, direction: 1, r#type: 1 }).expect("a doorframe");
    let fire =
        w.world.register_scenery(SceneryLoc { id: 97, x: 221, y: 301, direction: 0, r#type: 0 }).expect("a fire");
    w.sample(&r, &rb);
    w.world.unregister_scenery(fire).expect("the fire burnt out");
    w.sample(&r, &rb);
    let jvm = Arc::new(std::sync::Mutex::new([300i64 << 20, 512 << 20, 40, 75, -1]));
    struct Fixed(Arc<std::sync::Mutex<[i64; 5]>>);
    impl fastrsc_server::feed::feed_recorder::Memory for Fixed {
        fn read(&mut self, into: &mut [i64; 5]) {
            *into = *self.0.lock().expect("the fixed memory");
        }
    }
    w.recorder().memory_source = Box::new(Fixed(jvm.clone()));
    assert_eq!(2, w.recorder().memory_every, "about a second of 640 ms ticks");
    let tick = w.tick;
    w.recorder().timed(tick - 1, 4_321_987, 12_345, 1_500_000, 6);
    w.sample(&r, &rb);
    let tick = w.tick;
    w.recorder().timed(tick - 1, 650_123_456, 0, -1, 6);
    *jvm.lock().expect("the fixed memory") = [280 << 20, 512 << 20, 43, 79, 1];
    w.recorder().timed(tick, 2_000_001, 999, 0, 7);
    w.recorder().timed(tick + 1, 3_000_000, 1_000, 2_048, 7);
    w.tick += 2;
    w.sample(&r, &rb);

    same("golden.ndjson", &golden("golden.ndjson"), &w.out);
    same("golden.hex", &golden("golden.hex"), &w.binary_out);
}

/// The frames of a JSON reader and a binary reader watching two players: the hello, a full snapshot, the watch asked
/// and answered at once with both players' details and with the next sample their skills, quests, cache and fatigue,
/// a change of amount, an unwatched player's change sending nothing, a watched player gone, another player at its
/// index, and the watch cut to one so that the other's change sends nothing.
#[test]
fn the_details_frames_of_a_fixed_watch_are_the_golden_ones() {
    let Some(mut w) = Walk::new() else { return };
    let alpha = w.join("Alpha", 0, 120, 648);
    w.p(alpha).inventory.push(Item::new(10, 25, false, false));
    w.p(alpha).inventory.push(Item::new(1, 1, false, true));
    w.p(alpha).bank.push(Item::new(11, 300, false, false));
    w.p(alpha).bank.push(Item::new(10, 1_000_000, false, false));
    let bravo = w.join("Bravo", 1, 125, 650);
    w.p(bravo).inventory.push(Item::new(10, 3, true, false));
    let carol = w.join("Carol", 2, 127, 650);
    w.p(carol).inventory.push(Item::new(10, 1, false, false));

    w.out.push_str(std::str::from_utf8(&w.feed.hello()).expect("a JSON line"));
    let r = w.feed.subscribe_with(64, false, false);
    let rb = w.feed.subscribe_with(64, true, false);
    let hello = hex(&w.feed.binary_hello());
    w.binary_out.push_str(&hello);
    w.binary_out.push('\n');
    w.sample(&r, &rb);
    w.feed.watch(&r, &[0, 1]).expect("a watch");
    w.feed.watch(&rb, &[1, 0]).expect("a watch");
    w.sample(&r, &rb);
    w.p(alpha).inventory.get(0).expect("an item").set_amount(30);
    w.sample(&r, &rb);
    w.p(carol).inventory.get(0).expect("an item").set_amount(2);
    w.sample(&r, &rb);
    w.players.retain(|&p| p != bravo);
    w.world.roster_take(bravo);
    w.sample(&r, &rb);
    let dora = w.join("Dora", 1, 126, 650);
    w.p(dora).bank.push(Item::new(20, 4, false, false));
    w.sample(&r, &rb);
    w.feed.watch(&r, &[1]).expect("a watch");
    w.feed.watch(&rb, &[1]).expect("a watch");
    w.sample(&r, &rb);
    w.p(alpha).inventory.get(0).expect("an item").set_amount(31);
    w.sample(&r, &rb);

    same("details-golden.ndjson", &golden("details-golden.ndjson"), &w.out);
    same("details-golden.hex", &golden("details-golden.hex"), &w.binary_out);
}
