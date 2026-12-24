//! Magic, ranged attacks and players' deaths against the Java server's own `Packets`, `Death` and `NpcDeath`:
//! tests/vectors/MagicVectors.java built players directly, placed them in a world of the data root, gave each parsed
//! packets, started fights, killed mobs outright and ran ticks, and wrote every player's and every made NPC's line
//! where it changed, what each outbox took as the client's bytes, the watched tiles' ground items with their owners,
//! the game log's rows and the streams drawn. The same scripts run here, and every line is compared.

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::action::{CoreTriggers, Native};
use fastrsc_server::content::{Content, Datum, ItemSource, Trigger};
use fastrsc_server::fault::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::mob::NO_DAMAGE;
use fastrsc_server::model::npc::Interaction;
use fastrsc_server::model::player::{CacheValue, Item};
use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::not_built::Mode;
use fastrsc_server::npc::npc_stat_restore::NpcStatRestore;
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};
use fastrsc_server::player::batch::Batch;
use fastrsc_server::player::packets::Seams;
use fastrsc_server::player::packets::{self, Cx, Packets};
use fastrsc_server::player::player_stat_restore::PlayerStatRestore;
use fastrsc_server::player::player_tick;
use fastrsc_server::player::{duels, new_player, player_events, skulls};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::inbound::{self, Inbound, Op, Point};
use fastrsc_server::rng::Streams;
use fastrsc_server::social::GameLogs;
use fastrsc_world::spawn::NpcLoc;
use num_bigint::BigUint;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use support::Out;

const PLAYERS: usize = 8;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> String {
    let bytes = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect();
    String::from_utf8(bytes).expect("UTF-8")
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn flag(s: &str) -> bool {
    s == "1"
}

fn thrown(e: &Fault) -> String {
    eprintln!("thrown: {e:?}");
    if e.exception == "fastrsc.server.Unreachable" {
        format!("threw {}: {}", e.exception, e.message.as_deref().unwrap_or("null"))
    } else {
        format!("threw {}", e.exception)
    }
}

fn item(line: &mut String, id: i32, amount: i32, noted: bool, wielded: bool) {
    line.push_str(&format!("{id}*{amount}{}{}.", if noted { "n" } else { "" }, if wielded { "w" } else { "" }));
}

/// A trigger's data, each datum by its kind and what names it.
fn shown(world: &GameWorld, data: &[Datum]) -> String {
    let mut s = "[".to_string();
    for d in data {
        s.push_str(&match d {
            Datum::Npc(n) => format!("n{}", world.npc(*n).index),
            Datum::Player(p) => format!("p{}", world.player(*p).index),
            Datum::Item(i) => {
                let mut line = "i".to_string();
                item(&mut line, i.id(), i.amount(), i.noted(), i.wielded());
                line.pop();
                line
            }
            Datum::GroundItem(g) => {
                let g = world.ground.get(*g);
                format!("g{}*{}@{},{}", g.id, g.amount, g.x, g.y)
            }
            Datum::Object(o) => {
                let o = world.scenery_changes.get(*o);
                format!("o{}@{},{}", o.id(), o.x(), o.y())
            }
            Datum::Int(i) => format!("#{i}"),
            Datum::Bool(b) => if *b { "t" } else { "f" }.to_string(),
            Datum::Text(t) => format!("s{}", hex(t.as_bytes())),
            Datum::Texts(t) => format!("a{}", t.len()),
            Datum::Source(ItemSource::Inventory) => "SINVENTORY".to_string(),
            Datum::Source(ItemSource::Equipment) => "SEQUIPMENT".to_string(),
            Datum::Source(ItemSource::Bank) => "SBANK".to_string(),
            Datum::Spell(_) => "?SpellDef".to_string(),
        });
        s.push(' ');
    }
    s.push(']');
    s
}

/// The recording stand-in for a plugin class: it blocks the triggers the script names.
struct Recorder {
    out: Out,
    blocks: Rc<RefCell<HashSet<String>>>,
}

/// "pass:TRIGGER" in the script's list: the content lets that trigger through to the engine.
struct Passing {
    core: CoreTriggers,
    blocks: Rc<RefCell<HashSet<String>>>,
}

impl Content for Passing {
    fn dispatch(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<bool, Fault> {
        if self.blocks.borrow().contains(&format!("pass:{}", t.kind.constant())) {
            return Ok(false);
        }
        self.core.dispatch(world, t)
    }

    fn interrupt_plugins(&self, world: &mut GameWorld, player: PlayerId) {
        self.core.interrupt_plugins(world, player);
    }
}

impl Native for Recorder {
    fn block(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<bool, Fault> {
        let name = t.kind.constant();
        let blocks = self.blocks.borrow().contains(&name);
        let who = world.player_name(t.player);
        self.out.borrow_mut().push(format!("native block {name} {who} {} {blocks}", shown(world, t.data)));
        Ok(blocks)
    }

    fn run(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<(), Fault> {
        let who = world.player_name(t.player);
        self.out.borrow_mut().push(format!("native run {} {who} {}", t.kind.constant(), shown(world, t.data)));
        Ok(())
    }
}

fn table(t: Table) -> &'static str {
    match t {
        Table::GenericLogs => "GENERIC_LOGS",
        Table::LiveFeeds => "LIVE_FEEDS",
        other => panic!("no script logs to {other:?}"),
    }
}

fn gamelog(table_name: &str, actor: i64, target: i64, values: &[&str]) -> String {
    format!("gamelog {table_name} {actor} {target} {}", hex(format!("[{}]", values.join(", ")).as_bytes()))
}

/// The game log's rows, each a line as the Java generator's tap writes it.
struct Tap(Out);

impl GameLogs for Tap {
    fn add(&mut self, row: GameLogRow) {
        let values: Vec<String> = row
            .values
            .iter()
            .map(|v| match v {
                Value::Null => "null".to_string(),
                Value::Int(n) => n.to_string(),
                Value::Long(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Text(s) => s.clone(),
            })
            .collect();
        // The rows the Java generator's tap writes: the generic log, and the live feed's of a kill and of a death.
        let last = values.last().map_or("", String::as_str);
        let told = match row.table {
            Table::GenericLogs => true,
            Table::LiveFeeds => last.starts_with("has PKed ") || last.starts_with("has died "),
            _ => false,
        };
        if !told {
            return;
        }
        let values: Vec<&str> = values.iter().map(String::as_str).collect();
        self.0.borrow_mut().push(gamelog(table(row.table), row.actor, row.target, &values));
    }
}

/// The other packages' sides of a duel's death, as the Java generator has them: the log's row and the save, each a
/// line.
struct Reached(Out);

impl world_entry::Seams for Reached {}

impl Seams for Reached {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }

    fn generic_logged(&mut self, world: &mut GameWorld, p: PlayerId, line: &str) -> Result<(), Fault> {
        let actor = world.player(p).database_id();
        let target = world.player(p).duel.recipient.map_or(0, |o| world.player(o).database_id());
        self.0.borrow_mut().push(gamelog("GENERIC_LOGS", actor, target, &[line]));
        Ok(())
    }

    fn save_together(&mut self, world: &mut GameWorld, a: PlayerId, b: PlayerId) -> Result<(), Fault> {
        let line = format!("saveTogether {} {}", world.player(a).username, world.player(b).username);
        self.0.borrow_mut().push(line);
        Ok(())
    }
}

struct Run {
    world: GameWorld,
    packets: Rc<Packets>,
    made: Vec<NpcId>,
    players: [Option<PlayerId>; PLAYERS],
    blocks: Rc<RefCell<HashSet<String>>>,
    written: HashMap<String, String>,
    watched: Vec<(i32, i32)>,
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
    // The store's sides of a seam are contained and logged, and left out of the comparison.
    world.not_built = Mode::Contain;
    if a[2] == "1" {
        world.populate().expect("the world populates");
    }
    let blocks: Rc<RefCell<HashSet<String>>> = Rc::default();
    let core = CoreTriggers {
        natives: vec![(
            "fastrsc.vectors.Recorder".to_string(),
            Rc::new(Recorder { out: out.clone(), blocks: blocks.clone() }) as Rc<dyn Native>,
        )],
    };
    world.content = Rc::new(Passing { core, blocks: blocks.clone() });
    // The pair is never used: no script sends a security block.
    let keys = RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32));
    let packets = Rc::new(Packets::of(Arc::new(keys)));
    world.stat_restore = Some(NpcStatRestore::new(world.npcs.len(), world.game_time()));
    world.social.game_logs = Some(Box::new(Tap(out.clone())));
    let (lines, with) = (out.clone(), packets.clone());
    world.deaths.duel_drop = Some(Rc::new(move |world, p| {
        let mut seams = Reached(lines.clone());
        duels::drop_on_death(world, p, &mut Cx { packets: &with, seams: &mut seams })
    }));
    let (lines, with) = (out.clone(), packets.clone());
    world.deaths.tutorial_skip = Some(Rc::new(move |world, p| {
        let mut seams = Reached(lines.clone());
        new_player::skip_tutorial(world, p, &mut Cx { packets: &with, seams: &mut seams })
    }));
    Some(Run {
        world,
        packets,
        made: Vec::new(),
        players: [None; PLAYERS],
        blocks,
        written: HashMap::new(),
        watched: Vec::new(),
    })
}

fn op(name: &str) -> Op {
    *Op::VALUES.iter().find(|o| o.name() == name).expect("an operation")
}

/// A parsed packet by its record's name, its operation and its fields in their order.
fn packet(a: &[&str]) -> Inbound {
    let op = op(a[3]);
    let n = |i: usize| int(a[i]);
    let point = |i: usize| Point { x: int(a[i]), y: int(a[i + 1]) };
    match a[2] {
        "NoPayload" => Inbound::NoPayload(inbound::NoPayload { op }),
        "TargetMob" => Inbound::TargetMob(inbound::TargetMob { op, server_index: n(4) }),
        "TargetObject" => Inbound::TargetObject(inbound::TargetObject { op, coord_object: point(4), direction: n(6) }),
        "TargetPosition" => {
            Inbound::TargetPosition(inbound::TargetPosition { op, coordinate: point(4), item_id: n(6) })
        }
        "ItemOnMob" => Inbound::ItemOnMob(inbound::ItemOnMob { op, server_index: n(4), slot_index: n(5) }),
        "ItemOnObject" => Inbound::ItemOnObject(inbound::ItemOnObject {
            op,
            coord_object: point(4),
            direction: n(6),
            slot_id: n(7),
            item_id: n(8),
        }),
        "ItemOnGroundItem" => Inbound::ItemOnGroundItem(inbound::ItemOnGroundItem {
            op,
            ground_item_coord: point(4),
            slot_index: n(6),
            ground_item_id: n(7),
        }),
        "ItemOnItem" => Inbound::ItemOnItem(inbound::ItemOnItem { op, slot_index1: n(4), slot_index2: n(5) }),
        "ItemCommand" => Inbound::ItemCommand(inbound::ItemCommand {
            op,
            index: n(4),
            amount: n(5),
            real_index: n(6),
            command_index: n(7),
        }),
        "Equip" => Inbound::Equip(inbound::Equip { op, slot_index: n(4) }),
        "Prayer" => Inbound::Prayer(inbound::Prayer { op, prayer_id: n(4) }),
        "CombatStyle" => Inbound::CombatStyle(inbound::CombatStyle { op, style: n(4) }),
        "Command" => Inbound::Command(inbound::Command { op, command: unhex(a[4]) }),
        "Spell" => Inbound::Spell(inbound::Spell {
            op,
            spell: n(4),
            target_index: n(5),
            target_coord: (a[6] != "-").then(|| point(6)),
            direction: 0,
        }),
        "PlayerAppearance" => Inbound::PlayerAppearance(inbound::PlayerAppearance {
            op,
            head_restrictions: n(4),
            head_type: n(5),
            body_type: n(6),
            must_equal2: n(7),
            hair_colour: n(8),
            top_colour: n(9),
            trouser_colour: n(10),
            skin_colour: n(11),
            chosen_class: n(12),
            pk_mode: n(13),
            ironman_mode: n(14),
            is_one_xp: n(15),
        }),
        other => panic!("no such packet: {other}"),
    }
}

impl Run {
    fn p(&self, s: &str) -> PlayerId {
        self.players[s.parse::<usize>().unwrap()].expect("a player made")
    }

    fn name(&self, m: Option<MobRef>) -> String {
        match m {
            None => "-".to_string(),
            Some(MobRef::Player(p)) => format!("p{}", self.world.player(p).index),
            Some(MobRef::Npc(n)) => format!("n{}", self.world.npc(n).index),
        }
    }

    fn mob(&self, s: &str) -> Option<MobRef> {
        match s.as_bytes()[0] {
            b'-' => None,
            b'p' => Some(MobRef::Player(self.p(&s[1..]))),
            _ => Some(MobRef::Npc(self.world.npcs[s[1..].parse::<usize>().unwrap()].expect("an NPC"))),
        }
    }

    fn npc_line(&self, n: NpcId) -> String {
        let x = self.world.npc(n);
        let damage = |d: i32| if d == NO_DAMAGE { "-".to_string() } else { d.to_string() };
        let chat = x
            .mob
            .chat
            .as_ref()
            .map_or("-".to_string(), |c| format!("{}/{}", hex(c.message.as_bytes()), self.name(c.recipient)));
        let mut line = format!(
            "n{} id={} at={},{} sprite={} removed={} respawning={} busy={} dmg={} opp={} poison={}/{} chat={chat} lv=",
            x.index,
            x.id,
            x.mob.x,
            x.mob.y,
            x.mob.sprite,
            x.mob.removed,
            x.respawning,
            x.mob.busy,
            damage(x.mob.damage_update),
            self.name(x.mob.opponent),
            x.mob.poison_damage,
            x.mob.poison_event.is_some(),
        );
        for level in &x.level {
            line.push_str(&format!("{level}."));
        }
        line
    }

    fn player_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let interaction = match q.npc_interaction {
            None => "null",
            Some(Interaction::NpcAttack) => "NPC_ATTACK",
            Some(Interaction::NpcTalkTo) => "NPC_TALK_TO",
            Some(Interaction::NpcOp) => "NPC_OP",
            Some(Interaction::NpcUseItem) => "NPC_USE_ITEM",
            Some(Interaction::NpcKill) => "NPC_KILL",
            Some(Interaction::NpcCastSpell) => "NPC_CAST_SPELL",
            Some(Interaction::NpcGnomeballOp) => "NPC_GNOMEBALL_OP",
        };
        let mut line = format!(
            "p{} at={},{} sprite={} busy={} wta={} follow={}/{} inter={}/{interaction} click={} chg={} male={} iron={} \
             look={},{},{},{},{},{} drain={} fat={} drop={} q={} worn=",
            q.index,
            q.mob.x,
            q.mob.y,
            q.mob.sprite,
            q.mob.busy,
            q.walk_to_action.is_some(),
            self.name(q.mob.following),
            q.mob.end_follow_radius,
            self.name(q.interacting_npc.map(MobRef::Npc)),
            q.click,
            q.changing_appearance,
            q.male,
            q.iron_man,
            q.head_sprite,
            q.body_sprite,
            q.hair_colour,
            q.top_colour,
            q.trouser_colour,
            q.skin_colour,
            q.prayer_drain,
            q.fatigue,
            q.drop_item_event.as_ref().map_or("-".to_string(), |i| i.id().to_string()),
            q.walk_queue.len(),
        );
        for w in &q.worn_items {
            line.push_str(&format!("{w},"));
        }
        line.push_str(" inv=");
        for i in q.inventory.iter() {
            item(&mut line, i.id(), i.amount(), i.noted(), i.wielded());
        }
        line.push_str(" eq=");
        for (slot, i) in q.equipment.iter().enumerate() {
            if let Some(i) = i {
                line.push_str(&format!("{slot}:"));
                item(&mut line, i.id(), i.amount(), i.noted(), i.wielded());
            }
        }
        line.push_str(" bank=");
        for i in q.bank.iter() {
            item(&mut line, i.id(), i.amount(), i.noted(), i.wielded());
        }
        line.push_str(" pray=");
        for on in &q.prayers {
            line.push(if *on { '1' } else { '0' });
        }
        line.push_str(" lv=");
        for (level, max) in q.level.iter().zip(&q.max_level) {
            line.push_str(&format!("{level}/{max}."));
        }
        line.push_str(" cache=");
        for (key, value) in q.cache.iter() {
            let value = match value {
                CacheValue::Int(i) => i.to_string(),
                CacheValue::Long(l) => l.to_string(),
                CacheValue::Bool(b) => b.to_string(),
                CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
                CacheValue::Null => "null".to_string(),
            };
            line.push_str(&format!("{key}={value};"));
        }
        line.push_str(" ev=");
        for e in self.world.events.player_events(p) {
            line.push_str(&self.world.events.get(e).expect("listed").name().replace(' ', "_"));
            line.push(';');
        }
        let damage = if q.mob.damage_update == NO_DAMAGE { "-".to_string() } else { q.mob.damage_update.to_string() };
        let projectile = q
            .mob
            .projectile
            .as_ref()
            .map_or("-".to_string(), |j| format!("{}/{}", self.name(Some(j.victim)), j.r#type));
        line.push_str(&format!(
            " killed={} kt={} skull={} charge={} pk={}/{} cast={} range={} hc={} re={} te={} dmg={damage} opp={} \
             proj={projectile} poison={}/{} attr=",
            q.mob.killed,
            q.mob.kill_type,
            q.skull_event.is_some(),
            q.charge_event.is_some(),
            q.pk_kills,
            q.pk_deaths,
            q.last_spell_cast,
            q.can_range_again,
            q.iron_man_hc_death,
            q.range_event.is_some(),
            q.throwing_event.is_some(),
            self.name(q.mob.opponent),
            q.mob.poison_damage,
            q.mob.poison_event.is_some(),
        ));
        let mut keys: Vec<&String> = q.mob.attributes.keys().collect();
        keys.sort();
        for key in keys {
            line.push_str(&format!("{key};"));
        }
        line.push_str(&format!(
            " duel={}/{}/{}",
            q.duel.active,
            self.name(q.duel.recipient.map(MobRef::Player)),
            q.duel.offer.len()
        ));
        line
    }

    fn changed(&mut self, who: String, line: String, out: &Out) {
        if self.written.insert(who, line.clone()).as_ref() != Some(&line) {
            out.borrow_mut().push(line);
        }
    }

    /// Each player's line where it differs from the last one written for it, what its outbox took, the watched
    /// tiles and the streams drawn.
    fn dump(&mut self, out: &Out) {
        for p in self.players.into_iter().flatten() {
            let index = self.world.player(p).index;
            let line = self.player_line(p);
            self.changed(format!("p{index}"), line, out);
            let sent = self.world.player_mut(p).out.take();
            if !sent.is_empty() {
                out.borrow_mut().push(format!("out p{index} {}", hex(&sent)));
            }
        }
        for n in self.made.clone() {
            let line = self.npc_line(n);
            self.changed(format!("n{}", self.world.npc(n).index), line, out);
        }
        for (x, y) in self.watched.clone() {
            let mut line = format!("ground {x},{y} ");
            for g in self.world.ground.at(x, y) {
                let g = self.world.ground.get(*g);
                line.push_str(&format!(
                    "{}*{}{}/{}/{}/{}{}.",
                    g.id,
                    g.amount,
                    if g.noted { "n" } else { "" },
                    g.owner,
                    g.killed_by_mob,
                    if g.player_kill { "k" } else { "" },
                    g.killer_hash
                ));
            }
            self.changed(format!("g{x},{y}"), line, out);
        }
        for r in self.world.streams.drawn(true) {
            out.borrow_mut().push(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
    }

    fn tick(&mut self, out: &Out) {
        for p in self.players.into_iter().flatten() {
            if let Err(e) = player_tick::after_packets(&mut self.world, p) {
                // A turn that threw ends the player's events: the server would have stopped there.
                out.borrow_mut().push(format!("p{} {}", self.world.player(p).index, thrown(&e)));
                self.world.stop_player_events(p);
            }
        }
        self.world.run_non_player_events().expect("the events run");
        self.world.events.cleanup();
        self.dump(out);
        for p in self.players.into_iter().flatten() {
            let q = self.world.player_mut(p);
            q.mob.has_moved = false;
            q.mob.teleporting = false;
            q.mob.sprite_changed = false;
            q.appearance_changed = false;
        }
        self.world.advance_tick();
    }

    fn exec(&mut self, out: &Out, a: &[&str]) {
        let say = |line: String| out.borrow_mut().push(line);
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let prayers = self.world.image.definitions.prayers.len();
                let mut q = Player::new(format!("p{k}"), 500 + k as i64, self.world.skills.count(), prayers);
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.level.fill(1);
                q.max_level.fill(1);
                let limits = LoginLimits {
                    max_item_id: 1400,
                    max_npc_id: 800,
                    max_scenery_id: 1200,
                    max_boundary_id: 220,
                    max_animation_id: 300,
                    max_skin_color: 10,
                    android_client: false,
                };
                let profile = ClientProfile::of(int(a[4]), limits, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k as i32 + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone()))),
                }
                let w = &mut self.world;
                let p = w.make_player(q);
                w.hold_player(p);
                w.roster.put(&mut w.players, p, k).expect("a free slot");
                w.regions.moved_player(&mut w.players, p);
                // The restoration alone, as the Java generator makes it: its event is not added.
                let _ = PlayerStatRestore::start(w, p);
                self.players[k] = Some(p);
            }
            "place" => {
                let p = self.p(a[1]);
                let q = self.world.player_mut(p);
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                self.world.regions.moved_player(&mut self.world.players, p);
            }
            "stat" => {
                let q = self.world.player_mut(self.p(a[1]));
                let skill: usize = a[2].parse().unwrap();
                q.level[skill] = int(a[3]);
                q.max_level[skill] = int(a[4]);
            }
            "inv" => {
                let item = Item::new(int(a[2]), int(a[3]), flag(a[4]), flag(a[5]));
                self.world.player_mut(self.p(a[1])).inventory.push(item);
            }
            "eq" => {
                let item = Item::new(int(a[3]), int(a[4]), false, true);
                self.world.player_mut(self.p(a[1])).equipment[a[2].parse::<usize>().unwrap()] = Some(item);
            }
            "worn" => self.world.player_mut(self.p(a[1])).worn_items[a[2].parse::<usize>().unwrap()] = int(a[3]),
            "bank" => {
                let item = Item::new(int(a[2]), int(a[3]), false, false);
                self.world.player_mut(self.p(a[1])).bank.push(item);
            }
            "set" => {
                let (now, tick, wall) = (self.world.game_time(), self.world.tick(), self.world.wall_time());
                let q = self.world.player_mut(self.p(a[1]));
                match a[2] {
                    "busy" => q.mob.busy = flag(a[3]),
                    "changing" => q.changing_appearance = flag(a[3]),
                    "male" => q.male = flag(a[3]),
                    "iron" => q.iron_man = int(a[3]),
                    "lastlogin" => q.last_login = a[3].parse().unwrap(),
                    "group" => q.group_id = int(a[3]),
                    "fatigue" => q.fatigue = int(a[3]),
                    "skins" => q.unlocked_skin_colours = vec![flag(a[4]); a[3].parse().unwrap()],
                    "ctimer" => q.mob.combat_timer = now + a[3].parse::<i64>().unwrap(),
                    "ranaway" => q.mob.ran_away_timer = tick + a[3].parse::<i64>().unwrap(),
                    "skull" => {
                        let p = self.p(a[1]);
                        skulls::add_skull(&mut self.world, p, a[3].parse().unwrap()).expect("a skull");
                    }
                    "charge" => {
                        let p = self.p(a[1]);
                        player_events::add_charge(&mut self.world, p, a[3].parse().unwrap());
                    }
                    "killtype" => q.mob.kill_type = int(a[3]),
                    "lastcast" => q.last_spell_cast = wall + a[3].parse::<i64>().unwrap(),
                    "loggedin" => q.logged_in = flag(a[3]),
                    "restriction" => q.iron_man_restriction = int(a[3]),
                    other => panic!("no such field: {other}"),
                }
            }
            "duel" => {
                let other = self.p(a[2]);
                let p = self.p(a[1]);
                self.world.set_duel_recipient(p, Some(other));
                let q = self.world.player_mut(p);
                q.duel.active = flag(a[3]);
                for (i, c) in a[4].chars().enumerate() {
                    q.duel.options[i] = c == '1';
                }
            }
            "stake" => {
                let item = Item::new(int(a[2]), int(a[3]), flag(a[4]), false);
                self.world.player_mut(self.p(a[1])).duel.offer.push(item);
            }
            "batch" => {
                let p = self.p(a[1]);
                if a[2] == "new" {
                    self.world.player_mut(p).batch = Some(Batch::new(&self.world, p));
                }
                let batch = self.world.player(p).batch.clone().expect("a batch");
                let w = &mut self.world;
                match a[2] {
                    "new" => {}
                    "init" => batch.borrow_mut().initialize(w, int(a[3])),
                    "start" => batch.borrow_mut().start(w).expect("the bar is sent"),
                    "update" => batch.borrow_mut().update(w).expect("the bar is sent"),
                    "stop" => batch.borrow_mut().stop(w),
                    "loc" => batch.borrow_mut().set_location(int(a[3]), int(a[4])),
                    "op" => w.player_mut(p).npc_interaction = flag(a[3]).then_some(Interaction::NpcOp),
                    other => panic!("no such batch operation: {other}"),
                }
                let b = batch.borrow();
                say(format!(
                    "batch first={} bar={} done={}",
                    b.is_first_in_batch(),
                    b.is_showing_bar(),
                    b.is_complete()
                ));
                self.dump(out);
            }
            "fight" => {
                let (attacker, victim) = (self.mob(a[1]).unwrap(), self.mob(a[2]).unwrap());
                fastrsc_server::combat::start_combat(&mut self.world, attacker, victim).expect("a fight starts");
            }
            "kill" => {
                let (killed, killer) = (self.mob(a[1]).unwrap(), self.mob(a[2]));
                match fastrsc_server::combat::kill(&mut self.world, killed, killer) {
                    Ok(()) => say("kill ok".to_string()),
                    Err(e) => say(format!("kill {}", thrown(&e))),
                }
                self.dump(out);
            }
            "npcset" => {
                let (now, tick) = (self.world.game_time(), self.world.tick());
                let n = self.world.npcs[a[1].parse::<usize>().unwrap()].expect("an NPC");
                let x = &mut self.world.npc_mut(n).mob;
                match a[2] {
                    "busy" => x.busy = flag(a[3]),
                    "level" => self.world.npc_mut(n).level[a[3].parse::<usize>().unwrap()] = int(a[4]),
                    "ctimer" => x.combat_timer = now + a[3].parse::<i64>().unwrap(),
                    "ranaway" => x.ran_away_timer = tick + a[3].parse::<i64>().unwrap(),
                    other => panic!("no such field: {other}"),
                }
            }
            "cache" => {
                let value = match a[3] {
                    "b" => CacheValue::Bool(flag(a[4])),
                    "s" => CacheValue::Str(a[4].to_string()),
                    _ => CacheValue::Int(int(a[4])),
                };
                self.world.player_mut(self.p(a[1])).cache.put(a[2].replace('+', " "), value);
            }
            "uncache" => {
                self.world.player_mut(self.p(a[1])).cache.remove(a[2]);
            }
            "pray" => self.world.player_mut(self.p(a[1])).prayers[a[2].parse::<usize>().unwrap()] = flag(a[3]),
            "quest" => self.world.player_mut(self.p(a[1])).set_quest_stage(int(a[2]), int(a[3])).expect("a quest"),
            "npc" => {
                let (x, y, r) = (int(a[2]), int(a[3]), int(a[4]));
                let n = self
                    .world
                    .register_npc(NpcLoc {
                        id: int(a[1]),
                        start_x: x,
                        start_y: y,
                        min_x: x - r,
                        max_x: x + r,
                        min_y: y - r,
                        max_y: y + r,
                    })
                    .expect("a free index");
                self.made.push(n);
                say(format!("npc {}", self.world.npc(n).index));
            }
            "drop" => {
                let owner = (a[6] != "-").then(|| self.p(a[6]));
                self.world.drop_item(int(a[1]), int(a[2]), flag(a[3]), owner, int(a[4]), int(a[5]), false, 100);
            }
            "watch" => self.watched.push((int(a[1]), int(a[2]))),
            "native" => {
                let mut blocks = self.blocks.borrow_mut();
                blocks.clear();
                blocks.extend(a[1..].iter().map(|s| s.to_string()));
            }
            "in" => {
                let p = self.p(a[1]);
                let packet = packet(a);
                let mut seams = Reached(out.clone());
                let mut cx = Cx { packets: &self.packets, seams: &mut seams };
                match packets::handle(&mut self.world, p, &packet, &mut cx) {
                    Ok(()) => say("in ok".to_string()),
                    Err(e) => say(format!("in {}", thrown(&e))),
                }
                self.dump(out);
            }
            "tick" => {
                for _ in 0..a.get(1).map_or(1, |n| int(n)) {
                    self.tick(out);
                }
            }
            "dump" => self.dump(out),
            other => panic!("no such operation: {other}"),
        }
    }
}

/// A contained seam of the store, which the Java generator writes nothing for: a row of the drop log or of the
/// live feed that is not a death's, a maximum level saved.
fn store(line: &str) -> bool {
    line.strip_prefix("log NOT BUILT, contained: ").and_then(|rest| rest.split_once(" failed: ")).is_some_and(
        |(_, m)| {
            m.starts_with("GameWorld.gameLog of DROPLOGS")
                || m.starts_with("GameWorld.gameLog of LIVE_FEEDS")
                || m.starts_with("GameWorld.saveMaxSkill")
        },
    )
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
    let lines: Vec<String> = out.borrow().iter().filter(|l| !store(l)).cloned().collect();
    support::same(name, expected, &lines);
}

macro_rules! vectors {
    ($($(#[$meta:meta])* $test:ident: $name:literal,)*) => {
        $(
            $(#[$meta])*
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
    batch_cabbage: "batch-cabbage",
    batch_uranium: "batch-uranium",
    death_duels_cabbage: "death-duels-cabbage",
    death_duels_uranium: "death-duels-uranium",
    death_duels_worn_cabbage: "death-duels-worn-cabbage",
    death_duels_worn_uranium: "death-duels-worn-uranium",
    death_kills_cabbage: "death-kills-cabbage",
    death_kills_feed: "death-kills-feed",
    death_kills_retro: "death-kills-retro",
    death_kills_uranium: "death-kills-uranium",
    magic_cases_cabbage: "magic-cases-cabbage",
    magic_cases_uranium: "magic-cases-uranium",
    magic_ground_cabbage: "magic-ground-cabbage",
    magic_ground_retro: "magic-ground-retro",
    magic_ground_uranium: "magic-ground-uranium",
    magic_items_cabbage: "magic-items-cabbage",
    magic_items_retro: "magic-items-retro",
    magic_items_uranium: "magic-items-uranium",
    magic_mobs_cabbage: "magic-mobs-cabbage",
    magic_mobs_retro: "magic-mobs-retro",
    magic_mobs_uranium: "magic-mobs-uranium",
    magic_orbs_cabbage: "magic-orbs-cabbage",
    magic_orbs_uranium: "magic-orbs-uranium",
    magic_self_cabbage: "magic-self-cabbage",
    magic_self_retro: "magic-self-retro",
    magic_self_uranium: "magic-self-uranium",
    magic_smoke: "magic-smoke",
    ranged_cases_cabbage: "ranged-cases-cabbage",
    ranged_cases_uranium: "ranged-cases-uranium",
    ranged_pairings_cabbage: "ranged-pairings-cabbage",
    ranged_pairings_uranium: "ranged-pairings-uranium",
    ranged_shots_cabbage: "ranged-shots-cabbage",
    ranged_shots_retro: "ranged-shots-retro",
    ranged_shots_uranium: "ranged-shots-uranium",
}
