//! Combat against the Java server's own classes: tests/vectors/CombatVectors.java ran each script on
//! `fastrsc.server.combat`, `npc.NpcDeath`, `player.Experience` and `player.Skulls` with players and NPCs built
//! directly and wrote what happened; the same script runs here, and every line is compared: the formulas' rolls,
//! fights tick by tick, poison, dragon breath, projectiles, experience and its party shares, NPC deaths with their
//! drops, loot owners and respawns, and the tick's combat vacuum, each tick with the streams drawn in it.

mod support;

use fastrsc_server::Fault;
use fastrsc_server::action::CoreTriggers;
use fastrsc_server::combat::{self, formula, npc_ranging, npc_retreats, osrs_formula, poison, projectiles};
use fastrsc_server::content::{Content, Datum, Trigger, TriggerKind};
use fastrsc_server::event::Dedup;
use fastrsc_server::model::mob::NO_DAMAGE;
use fastrsc_server::model::npc::Damagers;
use fastrsc_server::model::player::party::{Member, Party};
use fastrsc_server::model::player::{CacheValue, Item, Player};
use fastrsc_server::model::{CombatState, GameWorld, MobRef, NpcId, PlayerId};
use fastrsc_server::not_built::Mode;
use fastrsc_server::npc::npc_ai::{self, State};
use fastrsc_server::npc::npc_death;
use fastrsc_server::npc::npc_stat_restore::NpcStatRestore;
use fastrsc_server::player::player_stat_restore::PlayerStatRestore;
use fastrsc_server::player::{experience, player_tick, skulls, xp};
use fastrsc_server::protocol::Generator;
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::outbound::Outbound;
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::rng::Streams;
use fastrsc_world::spawn::NpcLoc;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use support::Out;

const PLAYERS: usize = 8;
const CACHE_KEYS: [&str; 9] = [
    "ringofrecoil",
    "ringoflife",
    "skull_remaining",
    "last_skull",
    "poisoned",
    "occultcrown",
    "herbalistcrown",
    "bl_kbd_1346",
    "bl_ultra_1346",
];

struct Run {
    world: GameWorld,
    players: [Option<PlayerId>; PLAYERS],
    /// The line last written for each mob.
    written: HashMap<String, String>,
}

fn build(a: &[&str], out: &Out) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let mut overrides = BTreeMap::new();
    for pair in &a[3..] {
        let (key, value) = pair.split_once('=').unwrap();
        overrides.insert(key.to_string(), value.to_string());
    }
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    support::log_to(&mut world, out);
    if a[2] == "1" {
        world.populate().expect("the world populates");
    }
    // The other packages' sides of a combat seam are contained and logged, and compared as the lines the Java
    // generator's stand-ins write.
    world.not_built = Mode::Contain;
    // The Java generator's stand-in for a player's death, as a contained line.
    world.deaths.player = Some(Rc::new(|world, p, killer| {
        let dead = fastrsc_server::not_built::who(world, Some(MobRef::Player(p)));
        let by = fastrsc_server::not_built::who(world, killer);
        let fault =
            fastrsc_server::fault::Fault::not_built(format!("Death.killedBy by {by}: a player's death is not built"));
        world.contain(fault, &dead, "a death")
    }));
    // The Java generator's stand-ins for an item shattered and for a ring of avarice's gift, each a line. A loot
    // owner who is not in the world is a player made for the death, whose lines are written on neither side.
    let made = |world: &GameWorld, p: PlayerId| {
        let who = world.player_name(p);
        (who.len() == 2 && who.starts_with('p') && who.as_bytes()[1].is_ascii_digit()).then_some(who)
    };
    let lines = out.clone();
    world.shatter = Some(Rc::new(move |world, p, id| {
        if let Some(who) = made(world, p) {
            lines.borrow_mut().push(format!("shatter {who} {id}"));
        }
        Ok(())
    }));
    let lines = out.clone();
    world.give = Some(Rc::new(move |world, p, id, amount, noted| {
        if let Some(who) = made(world, p) {
            lines.borrow_mut().push(format!("give {who} {id} {amount} {noted}"));
        }
        Ok(true)
    }));
    world.stat_restore = Some(NpcStatRestore::new(world.npcs.len(), world.game_time()));
    Some(Run { world, players: [None; PLAYERS], written: HashMap::new() })
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn flag(s: &str) -> bool {
    s == "1"
}

fn thrown(e: &Fault) -> String {
    if e.exception == "fastrsc.server.Unreachable" {
        format!("threw {}: {}", e.exception, e.message.as_deref().unwrap_or("null"))
    } else {
        format!("threw {}", e.exception)
    }
}

fn tried<T: std::fmt::Display>(r: Result<T, Fault>) -> String {
    match r {
        Ok(v) => v.to_string(),
        Err(e) => thrown(&e),
    }
}

fn ints(v: &[i32]) -> String {
    v.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
}

fn damagers(map: &Damagers) -> String {
    map.iter().map(|(k, v)| format!("{k}:{};", v[0])).collect()
}

impl Run {
    fn p(&self, s: &str) -> PlayerId {
        self.players[s.trim_start_matches('p').parse::<usize>().unwrap()].expect("a player made")
    }

    fn try_p(&self, s: &str) -> Option<PlayerId> {
        self.players.get(s.strip_prefix('p')?.parse::<usize>().ok()?).copied().flatten()
    }

    fn try_npc(&self, s: &str) -> Option<NpcId> {
        self.world.npcs.get(s.strip_prefix('n')?.parse::<usize>().ok()?).copied().flatten()
    }

    fn try_mob(&self, s: &str) -> Option<MobRef> {
        self.try_p(s).map(MobRef::Player).or_else(|| self.try_npc(s).map(MobRef::Npc))
    }

    fn name(&self, m: Option<MobRef>) -> String {
        match m {
            None => "-".to_string(),
            Some(MobRef::Player(p)) => self.world.player(p).username.clone(),
            Some(MobRef::Npc(n)) => format!("n{}", self.world.npc(n).index),
        }
    }

    fn mob_part(&self, r: MobRef) -> String {
        let m = self.world.mob(r);
        let event = match m.combat_event {
            None => "-",
            Some(e) if self.world.events.running(e) => "run",
            Some(_) => "stopped",
        };
        let state = match m.combat_state {
            CombatState::Waiting => "WAITING",
            CombatState::Running => "RUNNING",
            CombatState::Won => "WON",
            CombatState::Lost => "LOST",
            CombatState::Error => "ERROR",
        };
        format!(
            " cs={state} opp={} last={} ce={event} hm={} kt={} dmg={} pois={}/{} busy={} removed={} killed={} timer={} chat={} proj={}",
            self.name(m.opponent),
            self.name(m.last_opponent),
            m.hits_made,
            m.kill_type,
            if m.damage_update == NO_DAMAGE { "-".to_string() } else { m.damage_update.to_string() },
            poison::current_power(&self.world, r),
            m.poison_event.is_some(),
            m.busy,
            m.removed,
            m.killed,
            m.combat_timer,
            m.chat.as_ref().map_or("-".to_string(), |c| format!("{}/{}", c.message, self.name(c.recipient))),
            m.projectile.as_ref().map_or("-".to_string(), |p| format!("{}/{}", self.name(Some(p.victim)), p.r#type)),
        )
    }

    fn player_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let xp: Vec<String> = q.xp.iter().map(i64::to_string).collect();
        let mut line = format!(
            "{} at={},{} lv={} max={} xp={} fat={}{} skull={} kills={}/{} pk={} app={} range={} cache=",
            q.username,
            q.mob.x,
            q.mob.y,
            ints(&q.level),
            ints(&q.max_level),
            xp.join(","),
            q.fatigue,
            self.mob_part(MobRef::Player(p)),
            q.skulled(),
            q.npc_kills,
            q.last_npc_killed_id,
            q.open_pk_points,
            q.appearance_changed,
            q.can_range_again,
        );
        for key in CACHE_KEYS {
            if let Some(v) = q.cache.get(key) {
                let v = match v {
                    CacheValue::Int(i) => i.to_string(),
                    CacheValue::Long(l) => l.to_string(),
                    CacheValue::Bool(b) => b.to_string(),
                    CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
                    CacheValue::Null => "null".to_string(),
                };
                line.push_str(&format!("{key}={v};"));
            }
        }
        line.push_str(" ev=");
        for e in self.world.events.player_events(p) {
            line.push_str(self.world.events.get(e).expect("listed").name());
            line.push(';');
        }
        line
    }

    fn npc_line(&self, n: NpcId) -> String {
        let x = self.world.npc(n);
        let state = match x.state {
            State::Roam => "ROAM",
            State::Aggro => "AGGRO",
            State::Combat => "COMBAT",
            State::Retreat => "RETREAT",
            State::Tackle => "TACKLE",
            State::TackleRetreat => "TACKLE_RETREAT",
        };
        format!(
            "n{} id={} at={},{} lv={} state={state} target={}{} resp={} exec={} cd={} rd={} md={}",
            x.index,
            x.id,
            x.mob.x,
            x.mob.y,
            ints(&x.level),
            self.name(x.target),
            self.mob_part(MobRef::Npc(n)),
            x.respawning,
            x.executed_aggro_script,
            damagers(&x.combat_damagers),
            damagers(&x.range_damagers),
            damagers(&x.mage_damagers),
        )
    }

    fn ground_lines(&self, out: &Out) {
        let mut tiles = BTreeMap::new();
        self.world.ground.for_each_tile(|_, list| {
            if let Some(first) = list.first() {
                let g = self.world.ground.get(*first);
                tiles.insert((g.x, g.y), list.to_vec());
            }
        });
        for ((x, y), list) in tiles {
            let mut line = format!("ground {x},{y}");
            for id in list {
                let g = self.world.ground.get(id);
                line.push_str(&format!(
                    " {}x{}{}@{}{}",
                    g.id,
                    g.amount,
                    if g.noted { "n" } else { "" },
                    g.owner,
                    if g.npc_drop { "d" } else { "" }
                ));
            }
            out.borrow_mut().push(line);
        }
    }

    fn event_lines(&self, out: &Out) {
        let mut line = "events".to_string();
        for e in self.world.events.tracked() {
            let event = self.world.events.get(e).expect("tracked");
            line.push_str(&format!(
                " {}:{}{}",
                event.name().replace(' ', "_"),
                self.world.events.ticks_before_run(e).expect("tracked"),
                if self.world.events.running(e) { "" } else { "!" }
            ));
        }
        out.borrow_mut().push(line);
    }

    fn rng_lines(&mut self, out: &Out) {
        for r in self.world.streams.drawn(true) {
            out.borrow_mut().push(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
    }

    /// Each mob's line where it differs from the last one written for it in this world, then the streams drawn.
    fn dump(&mut self, out: &Out) {
        for p in self.players.into_iter().flatten() {
            let line = self.player_line(p);
            self.changed(self.world.player(p).username.clone(), line, out);
        }
        for i in 0..self.world.npc_count {
            if let Some(n) = self.world.npcs[i] {
                let line = self.npc_line(n);
                self.changed(format!("n{i}"), line, out);
            }
        }
        self.rng_lines(out);
    }

    fn changed(&mut self, who: String, line: String, out: &Out) {
        if self.written.insert(who, line.clone()).as_ref() != Some(&line) {
            out.borrow_mut().push(line);
        }
    }

    fn clear(&mut self, r: MobRef) {
        let m = self.world.mob_mut(r);
        m.has_moved = false;
        m.sprite_changed = false;
        m.damage_update = NO_DAMAGE;
        m.chat = None;
        m.projectile = None;
    }

    fn tick(&mut self, ai: bool, out: &Out) {
        for p in self.players.into_iter().flatten() {
            if let Err(e) = player_tick::after_packets(&mut self.world, p) {
                out.borrow_mut().push(format!("{} {}", self.world.player(p).username, thrown(&e)));
            }
        }
        if ai {
            npc_ai::process(&mut self.world).expect("the NPCs' turn");
        }
        self.world.run_non_player_events().expect("the events run");
        self.world.events.cleanup();
        for i in 0..self.world.npc_count {
            let Some(n) = self.world.npcs[i] else { continue };
            let m = &self.world.npc(n).mob;
            if m.combat_event.is_some_and(|e| !self.world.events.running(e)) && m.opponent.is_some() {
                out.borrow_mut().push(format!("vacuum n{}", self.world.npc(n).index));
            }
            combat::vacuum(&mut self.world, n).expect("the vacuum");
        }
        self.dump(out);
        for p in self.players.into_iter().flatten() {
            self.clear(MobRef::Player(p));
            let q = self.world.player_mut(p);
            q.mob.teleporting = false;
            q.appearance_changed = false;
        }
        for i in 0..self.world.npc_count {
            if let Some(n) = self.world.npcs[i] {
                self.clear(MobRef::Npc(n));
            }
        }
        self.world.advance_tick();
    }

    fn act(&self, out: &Out, what: &str, r: Result<(), Fault>) {
        out.borrow_mut().push(format!("{what} {}", tried(r.map(|()| "ok"))));
    }

    fn exec(&mut self, out: &Out, a: &[&str]) {
        let say = |line: String| out.borrow_mut().push(line);
        let ps: Vec<Option<PlayerId>> = a.iter().map(|s| self.try_p(s)).collect();
        let ns: Vec<Option<NpcId>> = a.iter().map(|s| self.try_npc(s)).collect();
        let ms: Vec<Option<MobRef>> = a.iter().map(|s| self.try_mob(s)).collect();
        let pp = |i: usize| ps[i].expect("a player");
        let nn = |i: usize| ns[i].expect("an NPC");
        let mm = |i: usize| ms[i].expect("a mob");
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let mut q = Player::new(format!("p{k}"), 500 + k as i64, 18, 14);
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.level.fill(1);
                q.max_level.fill(1);
                q.level[3] = 10;
                q.max_level[3] = 10;
                q.xp[3] = 4616;
                q.out.plain(Framing::Custom, Rc::new(Sent { who: format!("p{k}"), out: out.clone() }));
                let w = &mut self.world;
                let p = w.make_player(q);
                w.hold_player(p);
                w.roster.put(&mut w.players, p, k).expect("a free slot");
                w.regions.moved_player(&mut w.players, p);
                // The restoration alone, as the Java generator makes it: its event is not added.
                let _ = PlayerStatRestore::start(w, p);
                self.players[k] = Some(p);
            }
            "offline" => {
                let p = self.players[a[1].parse::<usize>().unwrap()].expect("a player made");
                self.world.roster.take(&mut self.world.players, p);
            }
            "place" => {
                let p = pp(1);
                let q = self.world.player_mut(p);
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                self.world.regions.moved_player(&mut self.world.players, p);
            }
            "stat" => {
                let q = self.world.player_mut(pp(1));
                let skill: usize = a[2].parse().unwrap();
                q.level[skill] = int(a[3]);
                q.max_level[skill] = int(a[4]);
                q.xp[skill] = a[5].parse().unwrap();
            }
            "nstat" => self.world.npc_mut(nn(1)).level[a[2].parse::<usize>().unwrap()] = int(a[3]),
            "style" => self.world.player_mut(pp(1)).combat_style = int(a[2]),
            "pray" => self.world.player_mut(pp(1)).prayers[a[2].parse::<usize>().unwrap()] = flag(a[3]),
            "fatigue" => self.world.player_mut(pp(1)).fatigue = int(a[2]),
            "ip" => self.world.player_mut(pp(1)).login_ip = Some(a[2].to_string()),
            "iron" => self.world.player_mut(pp(1)).iron_man = int(a[2]),
            "busy" => {
                let m = mm(1);
                self.world.mob_mut(m).busy = flag(a[2]);
            }
            "cache" => {
                self.world.player_mut(pp(1)).cache.put(a[2], CacheValue::Bool(flag(a[3])));
            }
            "cacheint" => {
                self.world.player_mut(pp(1)).cache.put(a[2], CacheValue::Int(int(a[3])));
            }
            "quest" => self.world.player_mut(pp(1)).set_quest_stage(int(a[2]), int(a[3])).expect("a quest"),
            "wear" => {
                let p = pp(1);
                let id = int(a[2]);
                if self.world.config.custom.want_equipment_tab {
                    let slot = self.world.image.definitions.item(id).expect("an item").worn_item_index;
                    self.world.player_mut(p).equipment[slot as usize] = Some(Item::new(id, 1, false, true));
                } else {
                    self.world.player_mut(p).inventory.push(Item::new(id, 1, false, true));
                }
            }
            "inv" => self.world.player_mut(pp(1)).inventory.push(Item::new(int(a[2]), int(a[3]), flag(a[4]), false)),
            "party" => {
                let party = Party::new();
                for s in &a[1..] {
                    let p = self.p(s);
                    let member = Member::new(self.world.player(p).username.clone());
                    member.borrow_mut().player = Some(p);
                    party.borrow_mut().members.push(member);
                    self.world.player_mut(p).party = Some(party.clone());
                }
            }
            "npc" => {
                let (x, y, r) = (int(a[2]), int(a[3]), int(a[4]));
                let loc = NpcLoc {
                    id: int(a[1]),
                    start_x: x,
                    start_y: y,
                    min_x: x - r,
                    max_x: x + r,
                    min_y: y - r,
                    max_y: y + r,
                };
                let n = self.world.register_npc(loc).expect("an NPC registers");
                say(format!("npc {}", self.world.npc(n).index));
            }
            "dmg" => {
                let hash: i64 = a[3].parse().unwrap();
                let x = self.world.npc_mut(nn(1));
                match a[2] {
                    "m" => x.add_combat_damage(hash, int(a[4])),
                    "r" => x.add_range_damage(hash, int(a[4])),
                    _ => x.add_mage_damage(hash, int(a[4])),
                }
            }
            "psn" => {
                let m = mm(1);
                self.world.mob_mut(m).poison_damage = int(a[2]);
                poison::start(&mut self.world, m);
                say("psn ok".to_string());
            }
            "cure" => poison::cure(&mut self.world, mm(1)),
            "fight" => {
                let r = combat::start_combat(&mut self.world, mm(1), mm(2));
                self.act(out, "fight", r);
            }
            "duel" => {
                let r = combat::start_duel_fight(&mut self.world, pp(1), pp(2));
                self.act(out, "duel", r);
            }
            "reset" => {
                let r = combat::reset_combat_event(&mut self.world, mm(1));
                self.act(out, "reset", r);
            }
            "fire" => {
                let (c, o) = (mm(1), mm(2));
                let r = projectiles::fire(&mut self.world, c, o, int(a[3]), int(a[4]), flag(a[5]), Dedup::OnePerMob);
                self.act(out, "fire", r);
            }
            "nrange" => {
                let (n, v) = (nn(1), mm(2));
                npc_ranging::start(&mut self.world, n, v);
                say("nrange ok".to_string());
            }
            "breath" => {
                let r = combat::breathe_at_shooter(&mut self.world, pp(1), nn(2));
                self.act(out, "breath", r);
            }
            "kill" => {
                let r = npc_death::killed_by(&mut self.world, nn(1), ms[2]);
                self.act(out, "kill", r);
            }
            "pdmg" => {
                let r = combat::damage_player(&mut self.world, pp(1), int(a[2]));
                self.act(out, "pdmg", r);
            }
            "ndmg" => {
                let r = combat::damage_npc(&mut self.world, nn(1), int(a[2]));
                self.act(out, "ndmg", r);
            }
            "xp" => {
                let skill: usize = a[2].parse().unwrap();
                let r = experience::award(&mut self.world, pp(1), skill, int(a[3]), flag(a[4]), flag(a[5]));
                self.act(out, "xp", r);
            }
            "xpq" => {
                let skill: usize = a[2].parse().unwrap();
                let r = experience::award_quest(&mut self.world, pp(1), skill, int(a[3]), flag(a[4]));
                self.act(out, "xpq", r);
            }
            "xpd" => {
                let dist = [int(a[3]), int(a[4]), int(a[5]), int(a[6])];
                let r = experience::award_split(&mut self.world, pp(1), &dist, int(a[2]), flag(a[7]));
                self.act(out, "xpd", r);
            }
            "setxp" => {
                let skill: usize = a[2].parse().unwrap();
                let r = experience::set_experience(&mut self.world, pp(1), skill, a[3].parse().unwrap());
                self.act(out, "setxp", r);
            }
            "setlevel" => {
                let skill: usize = a[2].parse().unwrap();
                let r = experience::set_level(&mut self.world, pp(1), skill, int(a[3]), flag(a[4]));
                self.act(out, "setlevel", r);
            }
            "skull" => {
                let r = skulls::set_skulled_on(&mut self.world, pp(1), pp(2));
                self.act(out, "skull", r);
            }
            "unskull" => skulls::remove_skull(&mut self.world, pp(1)),
            "melee" => {
                let (s, v) = (mm(1), mm(2));
                let mut line = "melee".to_string();
                for _ in 0..int(a[3]) {
                    let r = if self.world.config.game.osrs_combat_melee {
                        osrs_formula::melee_damage(&mut self.world, s, v)
                    } else {
                        formula::do_melee_damage(&mut self.world, s, v)
                    };
                    line.push_str(&format!(" {}", tried(r)));
                }
                say(line);
                self.rng_lines(out);
            }
            "ranged" => {
                let (s, v) = (mm(1), mm(4));
                let mut line = "ranged".to_string();
                for _ in 0..int(a[6]) {
                    let r = npc_ranging::ranged_damage(&mut self.world, s, int(a[2]), int(a[3]), v, flag(a[5]));
                    line.push_str(&format!(" {}", tried(r)));
                }
                say(line);
                self.rng_lines(out);
            }
            "retreats" => {
                let n = nn(1);
                let hits = self.world.npc(n).level[3];
                let mut line = "retreats".to_string();
                for h in (0..=hits).rev() {
                    self.world.npc_mut(n).level[3] = h;
                    line.push_str(&format!(" {}", npc_retreats::should_retreat(&self.world, n)));
                }
                self.world.npc_mut(n).level[3] = hits;
                say(line);
            }
            "xptab" => {
                let values: [i64; 13] = [
                    0,
                    1,
                    200,
                    -1,
                    i64::from(i32::MAX),
                    i64::from(i32::MIN),
                    0xFFFF_FFFF,
                    0x1_0000_0000,
                    i64::MAX,
                    i64::MAX - 5,
                    2_000_000_000,
                    -2_000_000_000,
                    4_000_000_000,
                ];
                let deltas: [i64; 7] = [0, 1, -1, 400, i64::from(i32::MAX), i64::from(i32::MIN), 2_000_000_000];
                for v in values {
                    let mut line = format!("xptab {v}");
                    for u in [false, true] {
                        line.push_str(&format!(
                            " set={} from={} loaded={}",
                            xp::set(u, v),
                            xp::from_int(u, v as i32),
                            xp::loaded(u, v.wrapping_abs())
                        ));
                        for d in deltas {
                            line.push_str(&format!(" {}", xp::add(u, xp::set(u, v), d)));
                        }
                    }
                    let held = xp::set(true, v);
                    line.push_str(&format!(
                        " int={} auth={} custom={} stored={}",
                        xp::as_int(held),
                        xp::authentic_wire(held),
                        xp::custom_wire(held),
                        xp::stored(i64::from(v as i32))
                    ));
                    say(line);
                }
            }
            "tick" => {
                for _ in 0..a.get(1).map_or(1, |s| int(s)) {
                    say(format!("tick {}", self.world.tick()));
                    self.tick(a.get(2).is_some_and(|s| flag(s)), out);
                }
            }
            "attack" => {
                // Default.onAttackNpc and onAttackPlayer, as the core's triggers queue them.
                let (data, kind) = match mm(2) {
                    MobRef::Npc(n) => (Datum::Npc(n), TriggerKind::AttackNpc),
                    MobRef::Player(p) => (Datum::Player(p), TriggerKind::AttackPlayer),
                };
                let core = CoreTriggers { natives: Vec::new() };
                let r = core.dispatch(&mut self.world, &Trigger { kind, player: pp(1), data: &[data] });
                say(format!("attack {}", tried(r)));
            }
            "stopfight" => {
                // A fight's event stopped under its mobs, which keep each other: what the tick's vacuum finds.
                if let Some(e) = self.world.mob(mm(1)).combat_event {
                    self.world.stop_event(e);
                }
            }
            "rng" => self.rng_lines(out),
            "state" => self.dump(out),
            "ground" => self.ground_lines(out),
            "events" => self.event_lines(out),
            other => panic!("no such operation: {other}"),
        }
    }
}

/// A player's client as the Java generator's stand-in for it: each packet sent written as a line, in the text of
/// its Java record for the kinds the vectors hold whole, else by its name.
struct Sent {
    who: String,
    out: Out,
}

impl Generator for Sent {
    fn opcode(&self, _p: &Outbound) -> i32 {
        -1
    }

    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn write(&self, _p: &Outbound, _o: &mut Outbox) -> Result<bool, Fault> {
        Ok(false)
    }

    fn send(&self, p: &Outbound, _o: &mut Outbox) -> Result<(), Fault> {
        let text = match p {
            Outbound::ServerMessage(m) => {
                format!("ServerMessage[icon={}, type={}, message={}]", m.icon, m.r#type, m.message)
            }
            Outbound::PlaySound(s) => format!("PlaySound[name={}]", s.name),
            Outbound::Stat(s) => format!("Stat[skill={}, current={}, max={}, xp={}]", s.skill, s.current, s.max, s.xp),
            Outbound::Fatigue(f) => format!("Fatigue[serverFatigue={}]", f.server_fatigue),
            Outbound::ExperienceChange(s) => {
                format!("ExperienceChange[skill={}, current={}, max={}, xp={}]", s.skill, s.current, s.max, s.xp)
            }
            Outbound::NpcKills(k) => {
                format!("NpcKills[total={}, recentNpcId={}, recentKills={}]", k.total, k.recent_npc_id, k.recent_kills)
            }
            Outbound::OpenPkPoints(o) => format!("OpenPkPoints[amount={}]", o.amount),
            Outbound::WorldInfo(w) => format!(
                "WorldInfo[serverIndex={}, planeWidth={}, planeHeight={}, planeFloor={}, distanceBetweenFloors={}]",
                w.server_index, w.plane_width, w.plane_height, w.plane_floor, w.distance_between_floors
            ),
            other => other.name().to_string(),
        };
        self.out.borrow_mut().push(format!("sent {} {text}", self.who));
        Ok(())
    }
}

/// A contained seam's log line as the line the Java generator's stand-in for that seam writes; none for a seam
/// whose Java side writes nothing (a row of the store).
fn seam(line: &str) -> Option<Option<String>> {
    let rest = line.strip_prefix("log NOT BUILT, contained: ")?;
    let (head, message) = rest.split_once(" failed: ")?;
    let (action, who) = head.split_once(" of ")?;
    let name = |who: &str| {
        if let Some(p) = who.strip_prefix("player ") {
            p.to_string()
        } else if let Some(n) = who.strip_prefix("[NPC:") {
            format!("n{}", n.split(':').next().unwrap())
        } else {
            "-".to_string()
        }
    };
    let who = name(who);
    // A loot owner who is not in the world is a player made for the death, whose packets go nowhere on either side.
    let made = who.len() == 2 && who.starts_with('p') && who.as_bytes()[1].is_ascii_digit();
    if !made && !who.starts_with('n') && who != "-" {
        return Some(None);
    }
    Some(match action {
        "a death" => {
            let by = message.strip_prefix("Death.killedBy by ")?.strip_suffix(": a player's death is not built")?;
            Some(format!("death {who} by {}", name(by)))
        }
        _ => None,
    })
}

fn replay(name: &str, script: &str, expected: &str) {
    let out: Out = Rc::default();
    let mut run = None;
    for line in script.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        out.borrow_mut().push(format!("> {line}"));
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            let Some(r) = build(&a, &out) else { return };
            run = Some(r);
        } else {
            run.as_mut().expect("a world first").exec(&out, &a);
        }
    }
    let lines: Vec<String> = out
        .borrow()
        .iter()
        .filter_map(|l| match seam(l) {
            None => Some(l.clone()),
            Some(translated) => translated,
        })
        .collect();
    support::same(name, expected, &lines);
}

macro_rules! vectors {
    ($($test:ident: $name:literal;)*) => {
        $(
            #[test]
            fn $test() {
                replay(
                    $name,
                    include_str!(concat!("vectors/", $name, ".script")),
                    include_str!(concat!("vectors/", $name, ".txt")),
                );
            }
        )*
    };
}

vectors! {
    smoke: "combat-smoke";
    the_formulas_roll_as_the_java_formulas: "combat-formulas-uranium";
    the_formulas_roll_as_the_java_formulas_on_cabbage: "combat-formulas-cabbage";
    the_osrs_formulas_roll_as_the_java_ones: "combat-formulas-osrs";
    the_retro_ranged_formula_rolls_as_the_java_one: "combat-formulas-retro";
    fights_go_as_the_java_fights: "combat-fights-uranium";
    fights_go_as_the_java_fights_on_cabbage: "combat-fights-cabbage";
    players_fight_players_as_the_java_players: "combat-players-uranium";
    players_fight_players_as_the_java_players_on_cabbage: "combat-players-cabbage";
    poison_runs_as_the_java_poison: "combat-poison-uranium";
    poison_runs_as_the_java_poison_on_cabbage: "combat-poison-cabbage";
    dragons_breathe_as_the_java_dragons: "combat-breath-uranium";
    dragons_breathe_as_the_java_dragons_on_cabbage: "combat-breath-cabbage";
    projectiles_land_as_the_java_projectiles: "combat-projectiles-uranium";
    projectiles_land_as_the_java_projectiles_on_cabbage: "combat-projectiles-cabbage";
    experience_is_awarded_and_shared_as_the_java_experience: "combat-experience-uranium";
    experience_is_awarded_and_shared_as_the_java_experience_on_cabbage: "combat-experience-cabbage";
    quest_experience_is_awarded_as_the_java_quest_experience: "combat-quest-experience-uranium";
    quest_experience_is_awarded_as_the_java_quest_experience_on_cabbage: "combat-quest-experience-cabbage";
    npcs_die_and_drop_as_the_java_npcs: "combat-deaths-uranium";
    npcs_die_and_drop_as_the_java_npcs_on_cabbage: "combat-deaths-cabbage";
    rare_tables_roll_as_the_java_tables: "combat-rares-cabbage";
    the_vacuum_ends_a_stopped_fight_as_the_java_server: "combat-vacuum-uranium";
    the_vacuum_ends_a_stopped_fight_as_the_java_server_on_cabbage: "combat-vacuum-cabbage";
    attacks_start_fights_as_the_java_triggers: "combat-attacks-uranium";
}
