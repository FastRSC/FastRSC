//! The packet scripts' runner, which the vector tests of the packet handlers and of the content share: players built
//! directly and placed in a world of the data root, each given parsed packets, ticks run, and every player's line
//! written where it changed, with what its outbox took as the client's bytes, the watched tiles' ground items and
//! the streams drawn, as tests/vectors/PacketVectors.java writes them.

#![allow(dead_code)]

use crate::support::{self, Out};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::action::{CoreTriggers, Native};
use fastrsc_server::combat::poison;
use fastrsc_server::content::{Datum, ItemSource, Trigger};
use fastrsc_server::fault::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::npc::Interaction;
use fastrsc_server::model::player::{CacheValue, Item};
use fastrsc_server::model::{GameWorld, MobRef, Player, PlayerId};
use fastrsc_server::persist::game_log_row::Table;
use fastrsc_server::persist::staff_index::Entry;
use fastrsc_server::player::packets::{self, Cx, Packets};
use fastrsc_server::player::player_stat_restore::PlayerStatRestore;
use fastrsc_server::player::{commands, lab_character, skulls};
use fastrsc_server::player::{player_events, player_tick};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::inbound::{self, Inbound, Op, Point};
use fastrsc_server::rng::Streams;
use fastrsc_server::view::ViewUpdater;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use num_bigint::BigUint;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

pub const PLAYERS: usize = 8;
pub const RECORDER: &str = "fastrsc.vectors.Recorder";

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> String {
    let bytes = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect();
    String::from_utf8(bytes).expect("UTF-8")
}

pub fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

/// The seams of PacketVectors' world, which has no server: every one at its default but the game log's, which the
/// Java handlers write to the world's own game log (Shops.java:239, :371, Packets.java:551-554), which the vectors do
/// not show.
struct Logged;

impl world_entry::Seams for Logged {}

impl packets::Seams for Logged {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }

    fn generic_logged(&mut self, world: &mut GameWorld, p: PlayerId, line: &str) -> Result<(), Fault> {
        world.game_log(Table::GenericLogs, Some(p), None, &[line]);
        Ok(())
    }

    fn report_logged(
        &mut self,
        _world: &mut GameWorld,
        _reporter: PlayerId,
        _reported: Option<PlayerId>,
        _name: &str,
        _reason: i32,
        _suggests_or_mutes: bool,
    ) -> Result<(), Fault> {
        Ok(())
    }
}

pub fn flag(s: &str) -> bool {
    s == "1"
}

/// What a turn threw: the exception's class, with its message for the server's own refusals, an unreachable state
/// and a part of the port that is not built, which no Java line can equal.
pub fn thrown(e: &Fault) -> String {
    let not_built = e.message.as_deref().is_some_and(|m| m.starts_with("not built"));
    if e.exception == "fastrsc.server.Unreachable" || not_built {
        format!("threw {}: {}", e.exception, e.message.as_deref().unwrap_or("null"))
    } else {
        format!("threw {}", e.exception)
    }
}

pub fn item(line: &mut String, id: i32, amount: i32, noted: bool, wielded: bool) {
    line.push_str(&format!("{id}*{amount}{}{}.", if noted { "n" } else { "" }, if wielded { "w" } else { "" }));
}

/// A trigger's data, each datum by its kind and what names it.
pub fn shown(world: &GameWorld, data: &[Datum]) -> String {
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
pub struct Recorder {
    pub out: Out,
    pub blocks: Rc<RefCell<HashSet<String>>>,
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

pub struct Run {
    pub world: GameWorld,
    pub packets: Packets,
    pub players: [Option<PlayerId>; PLAYERS],
    pub blocks: Rc<RefCell<HashSet<String>>>,
    pub written: HashMap<String, String>,
    pub watched: Vec<(i32, i32)>,
    pub recorder: Rc<dyn Native>,
    /// Whether the fixtures' lines are written too: what a player's line leaves out, the NPCs and the objects.
    pub extended: bool,
    /// Whether what the plugins' scripts change is written too: each player's menu, shop and line said, and the
    /// watched NPCs' talk; and each line said forgotten at a tick's end, as the view's cleanup forgets it.
    pub scripted: bool,
    pub updater: ViewUpdater,
}

pub fn build(a: &[&str], out: &Out) -> Option<Run> {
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
    let blocks: Rc<RefCell<HashSet<String>>> = Rc::default();
    let recorder = Rc::new(Recorder { out: out.clone(), blocks: blocks.clone() }) as Rc<dyn Native>;
    world.content = Rc::new(CoreTriggers { natives: vec![(RECORDER.to_string(), recorder.clone())] });
    // The pair is never used: no script sends a security block.
    let keys = RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32));
    let packets = Packets::of(Arc::new(keys));
    let updater = ViewUpdater::new(&world);
    Some(Run {
        world,
        packets,
        players: [None; PLAYERS],
        blocks,
        written: HashMap::new(),
        watched: Vec::new(),
        recorder,
        extended: false,
        scripted: false,
        updater,
    })
}

pub fn op(name: &str) -> Op {
    *Op::VALUES.iter().find(|o| o.name() == name).expect("an operation")
}

/// A parsed packet by its record's name, its operation and its fields in their order.
pub fn packet(a: &[&str]) -> Inbound {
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
        "Report" => Inbound::Report(inbound::Report {
            op,
            target_player_name: if a[4] == "-" { String::new() } else { unhex(a[4]) },
            reason: n(5),
            suggests_or_mutes: n(6),
        }),
        "MenuOption" => Inbound::MenuOption(inbound::MenuOption { op, option: n(4) }),
        "Walk" => Inbound::Walk(inbound::Walk { op, first_step: point(4), steps: Vec::new() }),
        "Shop" => Inbound::Shop(inbound::Shop { op, catalog_id: n(4), stock_amount: n(5), price: n(6), amount: n(7) }),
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
    pub fn p(&self, s: &str) -> PlayerId {
        self.players[s.parse::<usize>().unwrap()].expect("a player made")
    }

    pub fn name(&self, m: Option<MobRef>) -> String {
        match m {
            None => "-".to_string(),
            Some(MobRef::Player(p)) => format!("p{}", self.world.player(p).index),
            Some(MobRef::Npc(n)) => format!("n{}", self.world.npc(n).index),
        }
    }

    pub fn player_line(&self, p: PlayerId) -> String {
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
        line
    }

    /// What the fixtures change of a player that its line leaves out.
    pub fn more_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let mut line = format!(
            "more p{} grp={} qp={} ct={} shot={} skull={} psn={} mute={} cannon={} tele={} app={} moved={} xp=",
            q.index,
            q.group_id,
            q.quest_points,
            q.mob.combat_timer,
            q.last_shot,
            q.skull_event.is_some(),
            q.mob.poison_event.is_some(),
            q.flags.mute_expires.map_or("null".to_string(), |m| m.to_string()),
            q.cannon_event.is_some(),
            q.mob.teleporting,
            q.appearance_changed,
            q.last_moved,
        );
        for xp in &q.xp {
            line.push_str(&format!("{xp}."));
        }
        line.push_str(" quests=");
        for (id, stage) in q.quests() {
            line.push_str(&format!("{id}={stage};"));
        }
        line.push_str(" order=");
        for id in q.quest_iteration_order() {
            line.push_str(&format!("{id},"));
        }
        line
    }

    fn said(&self, chat: &Option<fastrsc_server::model::mob::ChatLine>) -> String {
        chat.as_ref().map_or("-".to_string(), |c| format!("{}>{}", hex(c.message.as_bytes()), self.name(c.recipient)))
    }

    /// What a script changes of a player that its line leaves out.
    pub fn scripted_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        format!(
            "script p{} menu={} opt={} cancel={} early={} shop={} batch={} said={}",
            q.index,
            q.menu_handler.is_some(),
            q.option,
            q.canceled_menu_handler,
            q.multi_ended_early,
            q.shop.map_or("-".to_string(), |s| s.to_string()),
            q.batch.is_some(),
            self.said(&q.mob.chat),
        )
    }

    /// A watched NPC's part in a script.
    pub fn scripted_npc_line(&self, n: fastrsc_server::model::NpcId) -> String {
        let n = self.world.npc(n);
        format!(
            "script n{} id={} at={},{} busy={} with={} wants={} menu={} said={}",
            n.index,
            n.id,
            n.mob.x,
            n.mob.y,
            n.mob.busy,
            self.name(n.interacting_player.map(MobRef::Player)),
            n.player_wants_npc,
            n.multi_timeout,
            self.said(&n.mob.chat),
        )
    }

    /// The NPCs within 8 tiles of a watched tile, by index.
    fn watched_npcs(&self) -> Vec<fastrsc_server::model::NpcId> {
        let near = |n: &&fastrsc_server::model::NpcId| {
            let n = self.world.npc(**n);
            self.watched.iter().any(|(x, y)| (n.mob.x - x).abs() <= 8 && (n.mob.y - y).abs() <= 8)
        };
        self.world.npcs.iter().flatten().filter(near).copied().collect()
    }

    /// The NPCs within 8 tiles of a watched tile, by index.
    pub fn npcs_line(&self) -> String {
        let mut line = "npcs ".to_string();
        for n in self.world.npcs.iter().flatten() {
            let n = self.world.npc(*n);
            if self.watched.iter().any(|(x, y)| (n.mob.x - x).abs() <= 8 && (n.mob.y - y).abs() <= 8) {
                line.push_str(&format!(
                    "{}:{}@{},{}{}{} ",
                    n.index,
                    n.id,
                    n.mob.x,
                    n.mob.y,
                    if n.should_respawn { "" } else { "/once" },
                    if n.mob.removed { "/removed" } else { "" },
                ));
            }
        }
        line
    }

    pub fn object(&self, o: Option<fastrsc_server::model::ObjectId>) -> String {
        o.map_or("-".to_string(), |o| {
            let o = self.world.scenery_changes.get(o);
            format!("{}/{}/{}", o.id(), o.direction(), o.r#type())
        })
    }

    pub fn changed(&mut self, who: String, line: String, out: &Out) {
        if self.written.insert(who, line.clone()).as_ref() != Some(&line) {
            out.borrow_mut().push(line);
        }
    }

    /// Each player's line where it differs from the last one written for it, what its outbox took, the watched
    /// tiles and the streams drawn.
    pub fn dump(&mut self, out: &Out) {
        for p in self.players.into_iter().flatten() {
            let index = self.world.player(p).index;
            let line = self.player_line(p);
            self.changed(format!("p{index}"), line, out);
            if self.extended {
                let more = self.more_line(p);
                self.changed(format!("more p{index}"), more, out);
            }
            if self.scripted {
                let line = self.scripted_line(p);
                self.changed(format!("script p{index}"), line, out);
            }
            let sent = self.world.player_mut(p).out.take();
            if !sent.is_empty() {
                out.borrow_mut().push(format!("out p{index} {}", hex(&sent)));
            }
        }
        for (x, y) in self.watched.clone() {
            let mut line = format!("ground {x},{y} ");
            for g in self.world.ground.at(x, y) {
                let g = self.world.ground.get(*g);
                line.push_str(&format!("{}*{}{}/{}.", g.id, g.amount, if g.noted { "n" } else { "" }, g.owner));
            }
            self.changed(format!("g{x},{y}"), line, out);
        }
        if self.extended {
            let npcs = self.npcs_line();
            self.changed("npcs".to_string(), npcs, out);
            for (x, y) in self.watched.clone() {
                let w = &self.world;
                let line = format!(
                    "obj {x},{y} {} {}",
                    self.object(w.scenery_changes.at(&w.regions, x, y)),
                    self.object(w.scenery_changes.scenery_at(&w.regions, x, y)),
                );
                self.changed(format!("o{x},{y}"), line, out);
            }
        }
        if self.scripted {
            for n in self.watched_npcs() {
                let line = self.scripted_npc_line(n);
                self.changed(format!("script n{}", self.world.npc(n).index), line, out);
            }
        }
        for r in self.world.streams.drawn(true) {
            out.borrow_mut().push(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
    }

    pub fn tick(&mut self, out: &Out) {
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
            if self.scripted {
                q.mob.chat = None;
                q.mob.plugin_chat = false;
            }
        }
        if self.scripted {
            for n in self.watched_npcs() {
                let mob = &mut self.world.npc_mut(n).mob;
                mob.chat = None;
                mob.plugin_chat = false;
            }
        }
        self.world.advance_tick();
    }

    pub fn exec(&mut self, out: &Out, a: &[&str]) {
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
                let (now, tick) = (self.world.game_time(), self.world.tick());
                let q = self.world.player_mut(self.p(a[1]));
                match a[2] {
                    "busy" => q.mob.busy = flag(a[3]),
                    "changing" => q.changing_appearance = flag(a[3]),
                    "male" => q.male = flag(a[3]),
                    "iron" => q.iron_man = int(a[3]),
                    "lastlogin" => q.last_login = a[3].parse().unwrap(),
                    "ip" => q.login_ip = Some(a[3].to_string()),
                    "group" => q.group_id = int(a[3]),
                    "fatigue" => q.fatigue = int(a[3]),
                    "skins" => q.unlocked_skin_colours = vec![flag(a[4]); a[3].parse().unwrap()],
                    "ctimer" => q.mob.combat_timer = now + a[3].parse::<i64>().unwrap(),
                    "ranaway" => q.mob.ran_away_timer = tick + a[3].parse::<i64>().unwrap(),
                    other => panic!("no such field: {other}"),
                }
            }
            "npcset" => {
                let (now, tick) = (self.world.game_time(), self.world.tick());
                let n = self.world.npcs[a[1].parse::<usize>().unwrap()].expect("an NPC");
                let x = &mut self.world.npc_mut(n).mob;
                match a[2] {
                    "busy" => x.busy = flag(a[3]),
                    "ctimer" => x.combat_timer = now + a[3].parse::<i64>().unwrap(),
                    "ranaway" => x.ran_away_timer = tick + a[3].parse::<i64>().unwrap(),
                    other => panic!("no such field: {other}"),
                }
            }
            "cache" => {
                let value = match a[3] {
                    "b" => CacheValue::Bool(flag(a[4])),
                    "s" => CacheValue::Str(unhex(a[4])),
                    "l" => CacheValue::Long(a[4].parse().unwrap()),
                    _ => CacheValue::Int(int(a[4])),
                };
                self.world.player_mut(self.p(a[1])).cache.put(a[2], value);
            }
            "uncache" => {
                self.world.player_mut(self.p(a[1])).cache.remove(a[2]);
            }
            "pray" => self.world.player_mut(self.p(a[1])).prayers[a[2].parse::<usize>().unwrap()] = flag(a[3]),
            "quest" => self.world.player_mut(self.p(a[1])).set_quest_stage(int(a[2]), int(a[3])).expect("a quest"),
            "stage" => self.world.player_mut(self.p(a[1])).set_quest_stage(int(a[2]), int(a[3])).expect("a quest"),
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
                say(format!("npc {}", self.world.npc(n).index));
            }
            "drop" => {
                let owner = (a[6] != "-").then(|| self.p(a[6]));
                self.world.drop_item(int(a[1]), int(a[2]), flag(a[3]), owner, int(a[4]), int(a[5]), false, 100);
            }
            "watch" => self.watched.push((int(a[1]), int(a[2]))),
            "testsetup" => {
                // The engine's own TestSetup after the recording class, with the test capability on or off.
                self.extended = true;
                let fixture = Rc::new(commands::TestSetup { test_capability: a[1] == "1" }) as Rc<dyn Native>;
                self.world.content = Rc::new(CoreTriggers {
                    natives: vec![
                        (RECORDER.to_string(), self.recorder.clone()),
                        (commands::TEST_SETUP.to_string(), fixture),
                    ],
                });
            }
            "skull" => {
                let p = self.p(a[1]);
                skulls::add_skull(&mut self.world, p, a[2].parse().unwrap()).expect("a skull");
            }
            "poison" => {
                let m = MobRef::Player(self.p(a[1]));
                self.world.mob_mut(m).poison_damage = int(a[2]);
                poison::start(&mut self.world, m);
            }
            "cure" => {
                let p = self.p(a[1]);
                poison::cure(&mut self.world, MobRef::Player(p));
            }
            "mute" => {
                let p = self.p(a[1]);
                self.world.player_mut(p).flags.mute_expires = (a[2] != "-").then(|| a[2].parse().unwrap());
            }
            "scenery" => {
                let loc =
                    SceneryLoc { id: int(a[1]), x: int(a[2]), y: int(a[3]), direction: int(a[4]), r#type: int(a[5]) };
                self.world.register_scenery(loc).expect("the scenery registers");
            }
            "lab" => {
                let state = lab_character::state(&self.world, self.p(a[1])).expect("a character's state");
                say(format!("lab {state}"));
            }
            "labquests" => say(format!("labquests {}", lab_character::quests())),
            "native" => {
                let mut blocks = self.blocks.borrow_mut();
                blocks.clear();
                blocks.extend(a[1..].iter().map(|s| s.to_string()));
            }
            "in" => {
                let p = self.p(a[1]);
                let packet = packet(a);
                let mut seams = Logged;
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
            // The update phase (GameServer.tick's phase 8): each player's view brought up to date and sent.
            "view" => {
                self.updater.start_updates(&mut self.world);
                for p in self.players.into_iter().flatten() {
                    self.updater.send_update_packets(&mut self.world, p).expect("the view updates");
                }
                self.dump(out);
            }
            "joined" => {
                // What the join's "Login Player" event starts after sendLogin (LoginRequest.java:148).
                let p = self.p(a[1]);
                player_events::joined(&mut self.world, p).expect("the join's events");
            }
            "account" => {
                // An account of the players table, as the staff index loads it at boot.
                self.world.staff_index.put(Entry {
                    id: a[1].parse().unwrap(),
                    username: unhex(a[2]),
                    group_id: 10,
                    banned: 0,
                    login_ip: None,
                    creation_ip: None,
                    login_date: 0,
                    total_level: 3,
                    mute_expires: None,
                    global_mute: None,
                });
            }
            "stopevents" => {
                // What a logout does to the player's events (GameServer.java:1584).
                let p = self.p(a[1]);
                self.world.stop_player_events(p);
            }
            "shop" => {
                let shop = &self.world.shops[a[1].parse::<usize>().unwrap()];
                let mut line = format!("shop {} cycle={} stock=", a[1], shop.on_cycle());
                for i in 0..shop.get_shop_size() {
                    let stock = shop.get_shop_item(i);
                    line.push_str(&format!("{}*{}.", stock.id, stock.amount));
                }
                say(line);
            }
            "shops" => say(format!("shops {}", self.world.shops.len())),
            other => panic!("no such operation: {other}"),
        }
    }
}

pub fn replay(name: &str, script: &str, expected: &str) {
    replay_with(name, script, expected, &mut |_, _, _| false);
}

/// [`replay`], each operation offered first to `own`, which answers whether it took it.
pub fn replay_with(name: &str, script: &str, expected: &str, own: &mut dyn FnMut(&mut Run, &Out, &[&str]) -> bool) {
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
            let run = run.as_mut().expect("a world first");
            if !own(run, &out, &a) {
                run.exec(&out, &a);
            }
        }
    }
    support::same(name, expected, &out.borrow());
}
