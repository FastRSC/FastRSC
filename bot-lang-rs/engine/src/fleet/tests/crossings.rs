//! A hosted bot taking each crossing the walker takes by a routine of its own (walk's `bespoke`), on a world of the
//! crossing's own tiles: its walk across it by `bot.walkTo`, the server played by `Server`, which answers each command
//! as the crossing's handlers do (the lines, menus, items, scenery and teleports of upstream's plugins at 273e630b6),
//! a tick at a time.

use super::*;
use crate::link::Record as R;
use crate::link::world::{Line, Npc, Place, PlaceKey, Player};
use bot_inputs::{Action, Consumable, Engage, Entry, FareClause, Spec, Stand, Target, Transport};
use std::collections::{BTreeMap, VecDeque};

/// A world of at least `w` by `h` tiles, whole clusters and floors, walkable only in `windows`, each its corner and its
/// steps as the walk file has them, two hex digits a tile; with `transports`, each gated on carrying what it names,
/// scenery defs `(id, width, height, kind)` and the placement's rows `rows` (scenery, walls). Its transports are as a
/// hosted world's cut leaves them: a fare of anything but coins a check of the pack, kept aside (`World::spends`).
fn crossing_realm(
    (w, h): (u32, u32),
    windows: &[((u32, u32), &[&str])],
    gated: Vec<(Transport, &[(u16, u32)])>,
    defs: &[(u16, u8, u8, u8)],
    rows: &str,
) -> &'static Realm<'static> {
    let (w, h) = (w.next_multiple_of(16), h.next_multiple_of(944));
    let n = (w * h) as usize;
    let mut steps = vec![0u8; n];
    for &((x0, y0), rows) in windows {
        for (dy, row) in rows.iter().enumerate() {
            for dx in 0..row.len() / 2 {
                let b = u8::from_str_radix(&row[dx * 2..dx * 2 + 2], 16).expect("a step byte");
                steps[((y0 + dy as u32) * w + x0 + dx as u32) as usize] = b;
            }
        }
    }
    let mut facts = Vec::new();
    let mut transports = Vec::new();
    let mut spends: Vec<Vec<FareClause>> = Vec::new();
    for (mut t, carried) in gated {
        for &(item, n) in carried {
            t.gate.extend([2, facts.len() as i32]);
            facts.push(bot_inputs::Fact {
                kind: 0,
                kind_name: "CARRIED_AT_LEAST".into(),
                item: item as i32,
                skill: -1,
                threshold: n as i32,
                cache_key: String::new(),
                probe: [false, true],
                refuses_notes: false,
            });
        }
        if carried.len() > 1 {
            t.gate.extend([4, carried.len() as i32]);
        }
        spends.push(t.fares.iter().filter(|c| c.id != COINS as i32).cloned().collect());
        t.fares.retain(|c| c.id == COINS as i32);
        t.consumes = !t.fares.is_empty();
        transports.push(t);
    }
    let most = defs.iter().map(|d| d.0 as usize).max().unwrap_or(0);
    let mut scenery = vec![bot_inputs::SceneryDef { width: 1, height: 1, kind: 0 }; most + 1];
    for &(id, width, height, kind) in defs {
        scenery[id as usize] = bot_inputs::SceneryDef { width, height, kind };
    }
    let mut ids = [COINS, ROPE, ARROWS, AIR, WATER, EARTH, PASS, TICKET];
    ids.sort_unstable();
    let consumables = ids.iter().map(|&id| Consumable { id: id as i32, charge: None }).collect();
    let input = bot_inputs::Input {
        width: w,
        height: h,
        floor_height: 944,
        steps: steps.clone(),
        reach: steps.repeat(3),
        mask: vec![0; n],
        loc_mask: vec![0; n],
        scenery,
        facts,
        consumables,
        transports,
        ..Default::default()
    };
    let mut world = walk::World::load(input, 16);
    world.bespoke = true;
    world.spends = spends;
    let world: &'static walk::World = Box::leak(Box::new(world));
    let world = Box::new(crate::walker::native::Native::new(world));
    let defs = Defs::load(include_str!("../../../../../web/frontend/src/lab/bots/gamedata/defs.ts"), false);
    let rules = format!("version\t3\nrules\t640\t1\t0\t0\t0\t120\t648\t500\t1\t0\n{rows}");
    let place = Placement::parse(&rules).expect("a placement");
    Box::leak(Box::new(Realm::new(world, defs, place)))
}

/// A transport hbj takes by its hand-written script `script`, from `entries` to `landing`, spending `fares`, its
/// scenery on `at`.
fn bespoke(
    name: &str,
    script: &str,
    entries: &[(u32, u32)],
    landing: (u32, u32),
    fares: &[(u16, u32)],
    at: Option<(i32, i32)>,
) -> Transport {
    Transport {
        name: name.into(),
        kind: "Test".into(),
        cost: 100,
        price: 0,
        gate: Vec::new(),
        probe: [true, true],
        consumes: !fares.is_empty(),
        fares: fares.iter().map(|&(id, count)| FareClause { when: vec![0], id: id as i32, count }).collect(),
        boundary: [-1; 4],
        scenery: at.map_or([-1, -1], |(x, y)| [x, y]),
        region: None,
        landing: (0, 0),
        entries: entries.iter().map(|&(x, y)| Entry { x, y, lx: landing.0, ly: landing.1 }).collect(),
        engage: Engage::Bespoke(script.into()),
        worn_apart: Vec::new(),
    }
}

/// A transport the walker takes as declared: scenery `id` on `at` operated from `from`, landing on `to`.
fn declared(name: &str, id: u32, at: (u32, u32), from: (u32, u32), to: (u32, u32)) -> Transport {
    let spec = Spec {
        target: Target::Scenery { id, x: at.0, y: at.1, also: Vec::new() },
        action: Action::Interact(1),
        stand: Stand::OnEntry,
        awaits: false,
        sequenced: false,
        dialog: Vec::new(),
    };
    Transport {
        engage: Engage::Declared(spec),
        entries: vec![Entry { x: from.0, y: from.1, lx: to.0, ly: to.1 }],
        scenery: [at.0 as i32, at.1 as i32],
        ..bespoke(name, "", &[], to, &[], None)
    }
}

const ROPE: u16 = 237;
const AIR: u16 = 33;
const WATER: u16 = 32;
const EARTH: u16 = 34;
const PASS: u16 = 1030;
const TICKET: u16 = 987;
const SHORTBOW: u16 = 189;

/// A command the bot sent, as the server reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Cmd {
    /// A walk's points, the first step then each later one.
    Walk(Vec<(u16, u16)>),
    Talk(u16),
    Answer(u8),
    /// A scenery's command (1 or 2) on its tile.
    Object(u8, (u16, u16)),
    UseOnObject((u16, u16), u16),
    Wall((u16, u16), u8),
    ItemOnItem {
        on: u16,
        using: u16,
    },
    Buy(u16, u16),
    Other(u8),
}

fn decode(b: &[u8]) -> Cmd {
    let u = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
    match b[0] {
        Command::WALK | Command::WALK_TO_ENTITY => {
            let first = (u(1), u(3));
            let mut points = vec![first];
            for k in 0..b[5] as usize {
                let (dx, dy) = (b[6 + k * 2] as i8, b[7 + k * 2] as i8);
                points.push(((first.0 as i32 + dx as i32) as u16, (first.1 as i32 + dy as i32) as u16));
            }
            Cmd::Walk(points)
        }
        Command::NPC_TALK => Cmd::Talk(u(1)),
        Command::ANSWER => Cmd::Answer(b[1]),
        Command::OBJECT_COMMAND => Cmd::Object(1, (u(1), u(3))),
        Command::OBJECT_COMMAND2 => Cmd::Object(2, (u(1), u(3))),
        Command::OBJECT_USE_ITEM => Cmd::UseOnObject((u(1), u(3)), u(5)),
        Command::BOUNDARY_COMMAND => Cmd::Wall((u(1), u(3)), b[5]),
        Command::ITEM_USE_ITEM => Cmd::ItemOnItem { on: u(1), using: u(3) },
        Command::SHOP_BUY => Cmd::Buy(u(1), u(5)),
        k => Cmd::Other(k),
    }
}

type Later = Box<dyn FnOnce(&mut Server)>;

/// The server's side of one bot's crossing: the player's tile and walk, its pack, the lines, menu and shop it is sent
/// next, the NPCs and scenery about it, what runs later (a plugin's delays), and the commands it took.
struct Server {
    tick: u32,
    pos: (u16, u16),
    walk: VecDeque<(u16, u16)>,
    pack: Vec<(u16, u32)>,
    pack_sent: bool,
    lines: Vec<String>,
    npc_line: Option<(u16, String)>,
    /// What the player says this tick (`say`).
    own_line: Option<String>,
    menu: Option<Vec<String>>,
    /// A menu shown and not yet answered: its plugin holds the player busy.
    menu_shown: bool,
    menu_closed: bool,
    /// The shop it opens: modifier, items (id, stock); open or not.
    shop: Option<(u8, Vec<(u16, u16)>)>,
    shop_open: bool,
    shop_sent: bool,
    npcs: Vec<(u16, u16, (u16, u16))>,
    places: BTreeMap<PlaceKey, Place>,
    later: Vec<(u32, Later)>,
    /// The tick through which a plugin runs: the player busy, a walk dropped.
    busy_until: u32,
    took: Vec<Cmd>,
}

impl Server {
    fn new(pos: (u16, u16), pack: &[(u16, u32)]) -> Server {
        Server {
            tick: 1,
            pos,
            walk: VecDeque::new(),
            pack: pack.to_vec(),
            pack_sent: false,
            lines: Vec::new(),
            npc_line: None,
            own_line: None,
            menu: None,
            menu_shown: false,
            menu_closed: false,
            shop: None,
            shop_open: false,
            shop_sent: false,
            npcs: Vec::new(),
            places: BTreeMap::new(),
            later: Vec::new(),
            busy_until: 0,
            took: Vec::new(),
        }
    }

    fn say(&mut self, line: &str) {
        self.lines.push(line.to_owned());
    }

    /// `f` run `ticks` from now, the player busy until then.
    fn after(&mut self, ticks: u32, f: impl FnOnce(&mut Server) + 'static) {
        let at = self.tick + ticks;
        self.busy_until = self.busy_until.max(at);
        self.later.push((at, Box::new(f)));
    }

    fn busy(&self) -> bool {
        self.tick < self.busy_until || self.menu_shown
    }

    fn count(&self, id: u16) -> u32 {
        self.pack.iter().filter(|p| p.0 == id).map(|p| p.1).sum()
    }

    fn slot_of(&self, slot: u16) -> Option<u16> {
        self.pack.get(slot as usize).map(|p| p.0)
    }

    /// `n` of item `id` taken: off its stack, or slots of it.
    fn remove(&mut self, id: u16, n: u32) {
        let mut left = n;
        while left > 0 {
            let i = self.pack.iter().position(|p| p.0 == id).expect("an item the server takes");
            let take = left.min(self.pack[i].1);
            self.pack[i].1 -= take;
            left -= take;
            if self.pack[i].1 == 0 {
                self.pack.remove(i);
            }
        }
        self.pack_sent = false;
    }

    /// `n` of `id` given: onto its stack for a stackable, else a slot.
    fn give(&mut self, id: u16, n: u32, stacks: bool) {
        match self.pack.iter_mut().find(|p| p.0 == id && stacks) {
            Some(p) => p.1 += n,
            None => self.pack.push((id, n)),
        }
        self.pack_sent = false;
    }

    fn teleport(&mut self, to: (u16, u16)) {
        self.pos = to;
        self.walk.clear();
    }

    fn open_menu(&mut self, options: &[&str]) {
        self.menu = Some(options.iter().map(|o| o.to_string()).collect());
        self.menu_shown = true;
    }

    /// The scenery on `at` replaced by `id` (`baked` the map's), and put back `ticks` later.
    fn replace(&mut self, at: (u16, u16), id: u16, baked: u16, ticks: u32) {
        let key = PlaceKey { kind: 0, x: at.0, y: at.1, side: 0 };
        self.places.insert(key, Place { now: (id as i32) << 3, baked: (baked as i32) << 3 });
        let at_tick = self.tick + ticks;
        self.later.push((
            at_tick,
            Box::new(move |s: &mut Server| {
                s.places.remove(&key);
            }),
        ));
    }

    /// The boundary on `at` facing `dir` replaced by `id` for `ticks`.
    fn replace_wall(&mut self, at: (u16, u16), dir: u8, id: u16, baked: u16, ticks: u32) {
        let key = PlaceKey { kind: 1, x: at.0, y: at.1, side: dir };
        self.places.insert(key, Place { now: (id as i32) << 3 | dir as i32, baked: (baked as i32) << 3 | dir as i32 });
        let at_tick = self.tick + ticks;
        self.later.push((
            at_tick,
            Box::new(move |s: &mut Server| {
                s.places.remove(&key);
            }),
        ));
    }

    fn near(&self, at: (u16, u16), r: u16) -> bool {
        self.pos.0.abs_diff(at.0).max(self.pos.1.abs_diff(at.1)) <= r
    }

    /// Whether the player stands beside a `w` by `h` scenery on `at`, or on its edge.
    fn beside(&self, at: (u16, u16), (w, h): (u16, u16)) -> bool {
        let (x, y) = self.pos;
        x + 1 >= at.0 && x <= at.0 + w && y + 1 >= at.1 && y <= at.1 + h
    }

    /// The records of this tick: its pack, lines, menu and shop as they changed.
    fn records(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        if !self.pack_sent {
            out.extend(pack(&self.pack));
            self.pack_sent = true;
        }
        for l in std::mem::take(&mut self.lines) {
            let mut b = 0i32.to_be_bytes().to_vec();
            b.extend_from_slice(&[0, 0]);
            for s in [l.as_str(), "", ""] {
                b.extend_from_slice(&(s.len() as u16).to_be_bytes());
                b.extend_from_slice(s.as_bytes());
            }
            out.extend(record(R::MESSAGE, &b));
        }
        if std::mem::take(&mut self.menu_closed) {
            out.extend(record(R::MENU_CLOSE, &[]));
        }
        if let Some(m) = self.menu.take() {
            let m: Vec<&str> = m.iter().map(String::as_str).collect();
            out.extend(menu_record(&m));
        }
        if !self.shop_sent {
            self.shop_sent = true;
            match (&self.shop, self.shop_open) {
                (Some((modifier, items)), true) => {
                    let mut b = vec![0, 70, *modifier, 3, items.len() as u8];
                    for &(id, stock) in items {
                        for v in [id, stock, 20] {
                            b.extend_from_slice(&v.to_be_bytes());
                        }
                    }
                    out.extend(record(R::SHOP_OPEN, &b));
                }
                (Some(_), false) => out.extend(record(R::SHOP_CLOSE, &[])),
                _ => {}
            }
        }
        out
    }

    fn mirror(&mut self, m: &mut crate::link::Mirror) {
        let line = self.own_line.take().map(|text| Line { flags: 0, to: 0, text });
        let me = Player { name: "p1".into(), x: self.pos.0, y: self.pos.1, line, ..Default::default() };
        m.players.insert(1, me);
        let said = self.npc_line.take();
        for &(index, id, (x, y)) in &self.npcs {
            let line = said.as_ref().filter(|l| l.0 == index).map(|l| Line { flags: 0, to: 1, text: l.1.clone() });
            m.npcs.insert(index, Npc { id, x, y, line, ..Default::default() });
        }
        m.places = self.places.clone();
    }

    /// The server's tick before the bot's: what runs now, then a step of the walk.
    fn step(&mut self) {
        let mut due = Vec::new();
        let mut i = 0;
        while i < self.later.len() {
            if self.later[i].0 <= self.tick {
                due.push(self.later.remove(i).1);
            } else {
                i += 1;
            }
        }
        for f in due {
            f(self);
        }
        let Some(&to) = self.walk.front() else { return };
        let (x, y) = self.pos;
        let toward = |a: u16, b: u16| {
            if b > a {
                a + 1
            } else if b < a {
                a - 1
            } else {
                a
            }
        };
        self.pos = (toward(x, to.0), toward(y, to.1));
        if self.pos == to {
            self.walk.pop_front();
        }
    }

    /// A command taken: a walk walked unless a plugin holds the player, closing the shop; the rest the crossing's
    /// handlers'. Any but an answer cancels a menu shown, and with it its plugin, then is taken
    /// (PayloadProcessorManager.java:175-188); a walk or an act the server drops while a plugin runs
    /// (WalkRequest.java:24-29, GameObjectAction.java:33-36, ItemUseOnItem.java:23-26).
    fn take(&mut self, c: Cmd, handle: &mut impl FnMut(&mut Server, &Cmd)) {
        self.took.push(c.clone());
        if matches!(c, Cmd::Other(_)) {
            return;
        }
        match c {
            Cmd::Answer(_) if self.menu_shown => {
                self.menu_shown = false;
                handle(self, &c);
                return;
            }
            Cmd::Answer(_) => return,
            _ if self.menu_shown => {
                (self.menu_shown, self.menu_closed, self.busy_until) = (false, true, 0);
            }
            _ => {}
        }
        if !matches!(c, Cmd::Buy(..)) && self.shop_open {
            self.shop_open = false;
            self.shop_sent = false;
        }
        if let Cmd::Walk(points) = &c {
            if !self.busy() {
                self.walk = points.iter().copied().collect();
            }
            return;
        }
        if self.busy() {
            return;
        }
        handle(self, &c);
    }
}

/// What a bot of `src` does from `start` carrying `pack` over `ticks` ticks of `realm`, the server answering as
/// `setup` and `handle` make it: its statuses' whys, its traces, and the server as it ended.
fn cross(
    realm: &'static Realm<'static>,
    src: &str,
    ticks: u32,
    server: Server,
    mut handle: impl FnMut(&mut Server, &Cmd),
) -> (Vec<String>, Server) {
    let p = program(src);
    let mut f = Fleet::new(realm, 3, 1);
    f.reports = true;
    f.shard.trace = true;
    f.run(1, spec(10, "u", "alice", &p));
    mirrored_tick(&mut f, 1, HostedWorld::new(realm), Vec::new(), Vec::new());
    let mut s = server;
    let mut whys = Vec::new();
    for n in 2..2 + ticks {
        s.tick = n;
        s.step();
        let mut w = HostedWorld::new(realm);
        w.mirror.tick = Some(n);
        s.mirror(&mut w.mirror);
        w.ended(n, None).expect("no section");
        let records = s.records();
        let seat = SeatTick { seat: 1, flags: IN_WORLD, index: 1, x: s.pos.0, y: s.pos.1, records };
        let opened = if n == 2 { vec![Control { kind: OPENED, seat: 1, code: LOGIN_OK }] } else { Vec::new() };
        let e = mirrored_tick(&mut f, n, w, vec![seat], opened);
        let done = statuses(&e).into_iter().map(|s| s.3).filter(|w| !w.is_empty()).collect::<Vec<_>>();
        let mut over = !done.is_empty();
        whys.extend(done);
        if let Some(t) = f.bot(1).and_then(|b| b.last.as_ref()?.trace.as_ref()) {
            let t: String = String::from_utf8_lossy(t).chars().filter(|c| !c.is_control()).collect();
            over |= t.contains("stop") && t.contains("there");
            whys.push(format!("tick {n} at {:?}: {t}", s.pos));
        }
        for c in e.into_iter().filter(|e| e.0 == COMMAND).map(|e| decode(&e.2)) {
            s.take(c, &mut handle);
        }
        if over {
            break;
        }
    }
    (whys, s)
}

/// A bot walking to `(x, y)`, stopping there.
fn walk_to(x: u16, y: u16) -> String {
    format!("export function onTick(): Action {{\n    return bot.walkTo({x}, {y}) ?? bot.stop(\"there\");\n}}\n")
}

fn landed(whys: &[String], s: &Server, at: (u16, u16)) {
    let said = whys.join("\n");
    assert_eq!(s.pos, at, "the bot stands on its goal:\n{said}\n{:?}", s.took);
    assert!(whys.last().is_some_and(|w| w.contains("stop") && w.contains("there")), "stopped there:\n{said}");
    let warned: Vec<&String> = whys.iter().filter(|w| w.contains('⚠') || w.contains("No route")).collect();
    assert!(warned.is_empty(), "no warning on the way: {warned:?}");
}

const SHANTAY: u16 = 549;
const SHANTAY_PASS_GUARD: u16 = 719;
const STONE_GATE: u16 = 916;

/// The Shantay pass bought from Shantay's shop and the stone gate taken with it: his menu's shop (ShantayPassNpcs.java
/// :175-176, :404-407), the pass at 6 coins (:39-55), and the gate's poster, menu and the guard's hand-over
/// (:494-542).
#[test]
fn a_hosted_bot_buys_a_shantay_pass_and_goes_through_the_gate_with_it() {
    let realm = crossing_realm(
        (80, 760),
        &[((54, 722), &SHANTAY_STEPS)],
        vec![(
            bespoke(
                "SHANTAY_PASS_INTO_DESERT#buy",
                "SHANTAY_PASS",
                &[(62, 732), (63, 732)],
                (62, 735),
                &[(COINS, 6)],
                Some((62, 733)),
            ),
            &[(COINS, 6)],
        )],
        &[(STONE_GATE, 2, 2, 1)],
        "scenery\t916\t62\t733\t6\t2\t2\n",
    );
    let mut server = Server::new((61, 728), &[(COINS, 50)]);
    server.npcs = vec![(5, SHANTAY, (63, 730)), (6, SHANTAY_PASS_GUARD, (63, 732))];
    server.shop = Some((120, vec![(PASS, 20)]));
    let (whys, s) = cross(realm, &walk_to(62, 735), 200, server, |s, c| match *c {
        Cmd::Talk(5) if s.near((63, 730), 1) => {
            s.npc_line = Some((5, "Hello effendi, I am Shantay.".into()));
            s.after(3, |s| {
                s.open_menu(&["What is this place?", "Can I see what you have to sell please?", "I must be going."])
            });
        }
        Cmd::Answer(1) => {
            s.npc_line = Some((5, "Absolutely Effendi!".into()));
            s.after(3, |s| (s.shop_open, s.shop_sent) = (true, false));
        }
        Cmd::Buy(PASS, 1) if s.shop_open && s.count(COINS) >= 6 => {
            s.remove(COINS, 6);
            s.give(PASS, 1, true);
        }
        Cmd::Object(1, (62, 733)) if s.pos.1 < 735 && s.near((62, 733), 1) => {
            let poster = [
                "There is a large poster on the wall near the gateway. It reads..",
                "@gre@The Desert is a VERY Dangerous place...do not enter if you are scared of dying.",
                "@gre@Beware of high temperatures, sand storms, robbers, and slavers...",
                "@gre@No responsibility is taken by Shantay ",
                "@gre@If anything bad should happen to you in any circumstances whatsoever.",
                "That seems pretty scary! Are you sure you want to go through?",
            ];
            for (i, l) in poster.into_iter().enumerate() {
                s.after(3 * i as u32, move |s| s.say(l));
            }
            s.after(18, |s| {
                s.open_menu(&["Yeah, that poster doesn't scare me!", "No, I'm having serious second thoughts now."])
            });
        }
        Cmd::Answer(0) if s.count(PASS) > 0 => {
            s.npc_line = Some((6, "Can I see your Shantay Desert Pass please.".into()));
            s.after(3, |s| {
                s.say("You hand over a Shantay Pass.");
                s.remove(PASS, 1);
            });
            s.after(9, |s| {
                s.say("you go through the gate");
                s.teleport((62, 735));
            });
        }
        _ => {}
    });
    landed(&whys, &s, (62, 735));
    assert_eq!((s.count(COINS), s.count(PASS)), (44, 0), "one pass bought and handed over");
    assert!(s.took.contains(&Cmd::Buy(PASS, 1)), "bought from the open shop: {:?}", s.took);
}

const DISCLAIMER: u16 = 1099;

/// The stone gate taken with a pass carried, as a declared crossing: the poster, its menu, and the guard's hand-over,
/// the pass taken three ticks after the guard asks for it and the gate passed nine after that, the guard's lines and
/// the player's between (ShantayPassNpcs.java:494-542). The pass gone, the crossing is not across yet, and is no
/// route at no tick.
#[test]
fn a_hosted_bot_hands_its_pass_over_at_the_shantay_gate_and_is_routed_on_through_it() {
    let mut gate = declared("SHANTAY_PASS_INTO_DESERT#pass", STONE_GATE as u32, (62, 733), (63, 732), (62, 735));
    gate.entries.insert(0, Entry { x: 62, y: 732, lx: 62, ly: 735 });
    gate.fares = vec![FareClause { when: vec![0], id: PASS as i32, count: 1 }];
    gate.consumes = true;
    if let Engage::Declared(spec) = &mut gate.engage {
        (spec.awaits, spec.dialog) = (true, vec![vec!["yeah".into()]]);
    }
    let realm = crossing_realm(
        (80, 760),
        &[((54, 722), &SHANTAY_STEPS)],
        vec![(gate, &[(PASS, 1)])],
        &[(STONE_GATE, 2, 2, 1)],
        "scenery\t916\t62\t733\t6\t2\t2\n",
    );
    let mut server = Server::new((61, 728), &[(PASS, 1)]);
    server.npcs = vec![(6, SHANTAY_PASS_GUARD, (63, 732))];
    let (whys, s) = cross(realm, &walk_to(62, 740), 200, server, |s, c| match *c {
        Cmd::Object(1, (62, 733)) if s.pos.1 < 735 && s.near((62, 733), 1) => {
            let poster = [
                "There is a large poster on the wall near the gateway. It reads..",
                "@gre@The Desert is a VERY Dangerous place...do not enter if you are scared of dying.",
                "@gre@Beware of high temperatures, sand storms, robbers, and slavers...",
                "@gre@No responsibility is taken by Shantay ",
                "@gre@If anything bad should happen to you in any circumstances whatsoever.",
                "That seems pretty scary! Are you sure you want to go through?",
            ];
            for (i, l) in poster.into_iter().enumerate() {
                s.after(3 * i as u32, move |s| s.say(l));
            }
            s.after(18, |s| {
                s.open_menu(&["Yeah, that poster doesn't scare me!", "No, I'm having serious second thoughts now."])
            });
        }
        Cmd::Answer(0) if s.count(PASS) > 0 => {
            s.npc_line = Some((6, "Can I see your Shantay Desert Pass please.".into()));
            s.after(3, |s| {
                s.say("You hand over a Shantay Pass.");
                s.remove(PASS, 1);
                s.own_line = Some("Sure, here you go!".into());
            });
            s.after(6, |s| s.npc_line = Some((6, "Here, have a disclaimer...".into())));
            s.after(9, |s| {
                s.npc_line = Some((6, "It means that Shantay isn't responsible if you die in the desert.".into()))
            });
            s.after(12, |s| {
                s.say("The guard gives you a disclaimer.");
                s.give(DISCLAIMER, 1, false);
                s.say("you go through the gate");
                s.teleport((62, 735));
            });
        }
        _ => {}
    });
    landed(&whys, &s, (62, 740));
    assert_eq!(s.count(PASS), 0, "the pass handed over");
}

const KALEB: u16 = 621;
const DORMITORY_LADDER: u16 = 776;

/// A night's rest bought from Kaleb and the dormitory ladder climbed with the ticket: Kaleb's menu's fourth option
/// (Kaleb.java:20-25, :52-60), the ladder taking the ticket (Ladders.java:158-173).
#[test]
fn a_hosted_bot_buys_a_dormitory_ticket_from_kaleb_and_climbs_the_ladder() {
    let around: Vec<(u32, u32)> =
        (1769..=1771).flat_map(|y| (394..=396).map(move |x| (x, y))).filter(|&t| t != (395, 1770)).collect();
    let realm = crossing_realm(
        (410, 2730),
        &[((388, 1762), &PARAMAYA_DOWN), ((388, 2706), &PARAMAYA_UP)],
        vec![(
            bespoke(
                "PARAMAYA_DORMITORY_LADDER_UP",
                "PARAMAYA_DORMITORY",
                &around,
                (395, 2713),
                &[(COINS, 35)],
                Some((395, 1770)),
            ),
            &[(COINS, 35)],
        )],
        &[(DORMITORY_LADDER, 1, 1, 1)],
        "scenery\t776\t395\t1770\t0\t1\t1\n",
    );
    let mut server = Server::new((396, 1768), &[(COINS, 100)]);
    server.npcs = vec![(5, KALEB, (395, 1766))];
    let (whys, s) = cross(realm, &walk_to(395, 2713), 200, server, |s, c| match *c {
        Cmd::Talk(5) if s.near((395, 1766), 1) => {
            s.npc_line = Some((5, "Hello Bwana,".into()));
            s.after(6, |s| {
                s.open_menu(&[
                    "Can you tell me a bit about this place?",
                    "Buy some wine : 1 Gold.",
                    "Buy some Beer: 2 Gold.",
                    "Buy a nights rest: 35 Gold",
                    "Buy a pack of 5 Dorm tickets: 175 Gold",
                ])
            });
        }
        Cmd::Answer(3) => {
            s.npc_line = Some((5, "Very good sir!".into()));
            s.after(3, |s| {
                s.remove(COINS, 35);
                s.give(TICKET, 1, false);
                s.say("You purchase a ticket to access the dormitory.");
            });
        }
        Cmd::Object(1, (395, 1770)) if s.count(TICKET) > 0 && s.beside((395, 1770), (1, 1)) => {
            s.remove(TICKET, 1);
            s.say("The barman takes your ticket and allows you up to");
            s.teleport((395, 2713));
        }
        _ => {}
    });
    landed(&whys, &s, (395, 2713));
    assert_eq!((s.count(COINS), s.count(TICKET)), (65, 0));
}

const ROPE_ATTACH: u16 = 662;
const ROPE_TIED: u16 = 663;

/// The rope tied to the tree and swung across to Grew's island: the rope taken and the tree roped (AgilityShortcuts
/// .java:800-809), the swing (:407-425).
#[test]
fn a_hosted_bot_ties_its_rope_to_the_tree_and_swings_across_to_grews_island() {
    let realm = crossing_realm(
        (690, 780),
        &[((652, 744), &GREW)],
        vec![(
            bespoke(
                "GREW_ISLAND_ROPE_SWING_TIE_ROPE_MAINLAND_ISLAND",
                "GREW_ISLAND_ROPE_SWING",
                &[(665, 753), (666, 753), (667, 753), (667, 754), (667, 755), (664, 756), (667, 756)],
                (664, 755),
                &[(ROPE, 1)],
                None,
            ),
            &[(ROPE, 1)],
        )],
        &[(ROPE_ATTACH, 2, 2, 1), (ROPE_TIED, 2, 2, 1)],
        "scenery\t662\t665\t754\t0\t2\t2\n",
    );
    let server = Server::new((670, 750), &[(COINS, 5), (ROPE, 1)]);
    let (whys, s) = cross(realm, &walk_to(664, 755), 200, server, |s, c| match *c {
        Cmd::UseOnObject((665, 754), slot) if s.slot_of(slot) == Some(ROPE) && s.beside((665, 754), (2, 2)) => {
            s.say("you tie the rope to the tree");
            s.remove(ROPE, 1);
            s.replace((665, 754), ROPE_TIED, ROPE_ATTACH, 94);
        }
        Cmd::Object(1, (665, 754)) if s.places.values().any(|p| p.now >> 3 == ROPE_TIED as i32) => {
            s.say("You grab the rope and try and swing across");
            s.after(2, |s| {
                s.teleport((664, 755));
                s.say("You skillfully swing across the stream");
            });
        }
        _ => {}
    });
    landed(&whys, &s, (664, 755));
    assert_eq!(s.count(ROPE), 0, "the rope stays on the tree");
}

const WALL_GRILL: u16 = 836;

/// A rope tied to the Underground Pass's east wall grill, then climbed across: tied from beside it, not from below
/// it, the rope kept (UndergroundPassMechanismMap2.java:36-46), climbed with it tied (UndergroundPassObstaclesMap2
/// .java:132-140).
#[test]
fn a_hosted_bot_ties_a_rope_to_the_east_wall_grill_and_climbs_across() {
    let realm = crossing_realm(
        (780, 3490),
        &[((754, 3452), &GRILL)],
        vec![(
            bespoke(
                "UNDERGROUND_PASS_WALL_GRILL_EAST_CLIMB_ACROSS",
                "UNDERGROUND_PASS_EAST_GRILL",
                &[(763, 3462), (763, 3463)],
                (762, 3472),
                &[],
                Some((762, 3463)),
            ),
            &[(ROPE, 1)],
        )],
        &[(WALL_GRILL, 1, 1, 1)],
        "scenery\t836\t762\t3463\t4\t1\t1\n",
    );
    let server = Server::new((764, 3461), &[(ROPE, 1)]);
    let tied = std::rc::Rc::new(Cell::new(false));
    let t = tied.clone();
    let (whys, s) = cross(realm, &walk_to(762, 3472), 200, server, move |s, c| match *c {
        Cmd::UseOnObject((762, 3463), slot) if s.slot_of(slot) == Some(ROPE) && s.near((762, 3463), 1) => {
            if s.pos == (763, 3463) {
                s.say("you can't reach the grill from here");
                return;
            }
            s.say("you tie the rope to the grill...");
            let t = t.clone();
            s.after(3, move |s| {
                s.say("..and poke it through to the otherside");
                t.set(true);
            });
        }
        Cmd::Object(1, (762, 3463)) if s.near((762, 3463), 1) => {
            if !t.get() {
                s.say("the wall grill is too high");
                return;
            }
            s.say("you use the rope tied to the grill to pull yourself up");
            s.after(3, |s| {
                s.say("you then climb across the grill to the otherside");
                s.teleport((762, 3472));
            });
        }
        _ => {}
    });
    landed(&whys, &s, (762, 3472));
    assert!(tied.get() && s.count(ROPE) == 1, "tied, and the rope kept");
}

const WOODEN_BEAM: u16 = 1156;
const ROPE_DOWN: u16 = 1157;

/// Down the rope at the Viyeldi beam, a rope round it already: the beam searched for it (LegendsQuestGameObjects
/// .java:257-266), the climb's menu answered (:210-255).
#[test]
fn a_hosted_bot_finds_its_rope_on_the_viyeldi_beam_and_climbs_down() {
    let entries = [(471, 3708), (470, 3707), (471, 3707), (470, 3708), (470, 3709), (471, 3709), (472, 3709)];
    let realm = crossing_realm(
        (490, 3720),
        &[((462, 3698), &VIYELDI), ((418, 3700), &VIYELDI_DOWN)],
        vec![(bespoke("LEGENDS_VIYELDI_ROPE_DOWN", "VIYELDI_ROPE_DOWN", &entries, (426, 3707), &[], None), &[])],
        &[(WOODEN_BEAM, 1, 1, 0), (ROPE_DOWN, 1, 1, 0)],
        "scenery\t1156\t471\t3708\t0\t1\t1\n",
    );
    let (whys, s) = cross(realm, &walk_to(426, 3707), 200, Server::new((467, 3708), &[]), |s, c| match *c {
        Cmd::Object(2, (471, 3708)) if s.places.is_empty() => {
            s.say("You search the wooden beam and find the rope you attached.");
            s.replace((471, 3708), ROPE_DOWN, WOODEN_BEAM, 8);
        }
        Cmd::Object(_, (471, 3708)) => {
            s.say("This rope climb looks pretty dangerous,");
            s.after(2, |s| s.say("Are you sure you want to go down?"));
            s.after(4, |s| s.open_menu(&["Yes,I'll go down the rope...", "No way do I want to go down there."]));
        }
        Cmd::Answer(0) => {
            s.say("You prepare to climb down the rope...");
            s.after(6, |s| s.say("And although fear stabs at your heart..."));
            s.after(8, |s| {
                s.say("You shimmey down the rope...");
                s.teleport((426, 3707));
            });
        }
        _ => {}
    });
    landed(&whys, &s, (426, 3707));
}

const KOFTIK: u16 = 627;
const DAMP_CLOTH: u16 = 989;
const WRAPPED_ARROW: u16 = 984;
const LIT_ARROW: u16 = 985;
const FIRE: u16 = 97;
const OLD_BRIDGE: u16 = 726;
const BRIDGE_DOWN: u16 = 727;
const ROCK_731: u16 = 731;
const LEDGE_732: u16 = 732;
const ROCK_737: u16 = 737;

/// Arrows wrapped in Koftik's cloth, lit at the fire and shot at the old bridge's rope until it falls: a cloth a talk
/// (UndergroundPassKoftik.java:152-165), wrapped round one arrow (UndergroundPassMechanismMap1.java:28-46), lit
/// (:59-63), shot from the ledge, which Koftik's floor reaches over a rock, a ledge and a rock
/// (UndergroundPassObstaclesMap1.java:130-131, :176-177), a miss first, then the bridge down and the player across (UndergroundPassMechanismMap1.java:64-101).
#[test]
fn a_hosted_bot_lights_three_arrows_and_shoots_the_old_bridge_down_and_crosses() {
    let realm = crossing_realm(
        (730, 3440),
        &[((690, 3410), &BRIDGE)],
        vec![
            (
                bespoke(
                    "UNDERGROUND_PASS_OLD_BRIDGE_726_LIT_ARROW",
                    "UNDERGROUND_PASS_OLD_BRIDGE",
                    &[(702, 3421)],
                    (709, 3420),
                    &[(ARROWS, 3)],
                    None,
                ),
                &[(SHORTBOW, 1), (ARROWS, 3)],
            ),
            (declared("UNDERGROUND_PASS_ROCK_731#highToLow", 731, (699, 3417), (699, 3418), (699, 3416)), &[]),
            (declared("UNDERGROUND_PASS_ROCK_731#lowToHigh", 731, (699, 3417), (699, 3416), (699, 3418)), &[]),
            (declared("UNDERGROUND_PASS_LEDGE_732#lowToHigh", 732, (700, 3415), (699, 3415), (701, 3415)), &[]),
            (declared("UNDERGROUND_PASS_LEDGE_732#highToLow", 732, (700, 3415), (701, 3415), (699, 3415)), &[]),
            (declared("UNDERGROUND_PASS_ROCK_737#701_3415", 737, (701, 3416), (701, 3415), (701, 3417)), &[]),
            (declared("UNDERGROUND_PASS_ROCK_737#701_3417", 737, (701, 3416), (701, 3417), (701, 3415)), &[]),
        ],
        &[
            (FIRE, 1, 1, 0),
            (OLD_BRIDGE, 3, 1, 1),
            (BRIDGE_DOWN, 3, 1, 1),
            (ROCK_731, 1, 1, 1),
            (LEDGE_732, 1, 1, 1),
            (ROCK_737, 1, 1, 1),
        ],
        "scenery\t97\t701\t3420\t0\t1\t1\nscenery\t726\t704\t3417\t2\t3\t1\n\
         scenery\t731\t699\t3417\t0\t1\t1\nscenery\t732\t700\t3415\t0\t1\t1\n\
         scenery\t737\t701\t3416\t0\t1\t1\n",
    );
    let mut server = Server::new((694, 3420), &[(SHORTBOW, 1), (ARROWS, 10)]);
    server.npcs = vec![(5, KOFTIK, (702, 3420))];
    let shots = std::rc::Rc::new(Cell::new(0));
    let fired = shots.clone();
    let (whys, s) = cross(realm, &walk_to(709, 3420), 400, server, move |s, c| match *c {
        Cmd::Talk(5) if s.near((702, 3420), 1) => {
            s.say("koftik, how can we cross the bridge?");
            s.after(3, |s| {
                s.npc_line = Some((5, "you could try burning the rope".into()));
                if s.count(DAMP_CLOTH) == 0 {
                    s.give(DAMP_CLOTH, 1, false);
                }
            });
            s.after(6, |s| s.open_menu(&["not to worry, probably just kid litter", "what does it say?"]));
        }
        Cmd::Answer(0) => s.say("not to worry, probably just kid litter"),
        Cmd::ItemOnItem { on, using } => {
            let (a, b) = (s.slot_of(on), s.slot_of(using));
            if [a, b].contains(&Some(DAMP_CLOTH)) && [a, b].contains(&Some(ARROWS)) {
                s.say("you wrap the damp cloth around the arrow head");
                s.remove(DAMP_CLOTH, 1);
                s.remove(ARROWS, 1);
                s.give(WRAPPED_ARROW, 1, false);
            }
        }
        Cmd::UseOnObject((701, 3420), slot) if s.slot_of(slot) == Some(WRAPPED_ARROW) && s.near((701, 3420), 1) => {
            s.say("you light the cloth wrapped arrow head");
            s.remove(WRAPPED_ARROW, 1);
            s.give(LIT_ARROW, 1, false);
        }
        Cmd::Object(1, at @ ((699, 3417) | (700, 3415) | (701, 3416))) if s.near(at, 1) => {
            // A rock or ledge puts the player down on its far side (UndergroundPassObstaclesMap1.java:295-325, :333-398).
            s.say(if at == (700, 3415) { "you climb the ledge" } else { "you climb onto the rock" });
            let (dx, dy) = (at.0 as i32 - s.pos.0 as i32, at.1 as i32 - s.pos.1 as i32);
            s.teleport(((at.0 as i32 + dx) as u16, (at.1 as i32 + dy) as u16));
        }
        Cmd::UseOnObject((704, 3417), slot) if s.slot_of(slot) == Some(LIT_ARROW) => {
            s.remove(LIT_ARROW, 1);
            assert_eq!(s.pos, (703, 3417), "shot from the ledge");
            s.say("you fire your arrow at the rope supporting the bridge");
            fired.set(fired.get() + 1);
            if fired.get() == 1 {
                s.after(3, |s| s.say("the arrow just misses the rope"));
                return;
            }
            s.after(3, |s| s.say("the arrow impales the wooden bridge, just below the rope support"));
            s.after(6, |s| s.say("the rope catches alight and begins to burn"));
            s.after(9, |s| {
                s.say("the bridge swings down creating a walkway");
                s.replace((704, 3417), BRIDGE_DOWN, OLD_BRIDGE, 16);
                s.teleport((702, 3420));
            });
            s.after(11, |s| s.teleport((706, 3420)));
            s.after(12, |s| {
                s.teleport((709, 3420));
                s.say("you rush across the bridge");
            });
        }
        _ => {}
    });
    landed(&whys, &s, (709, 3420));
    assert_eq!(shots.get(), 2, "a miss, then the shot that brought the bridge down");
    assert_eq!((s.count(ARROWS), s.count(LIT_ARROW)), (7, 1), "three arrows lit, two shot");
}

const GLARIALS_AMULET: u16 = 782;
const STATUE: u16 = 483;
/// Glarial's six stands about the statue, ids 473 to 478 (SceneryLocs).
const STANDS: [(u16, (u16, u16)); 6] = [
    (473, (664, 3271)),
    (474, (666, 3271)),
    (475, (662, 3273)),
    (476, (668, 3273)),
    (477, (664, 3276)),
    (478, (666, 3276)),
];

/// An air, a water and an earth rune laid on each of Glarial's six stands, then her amulet on the statue: each rune
/// once a stand (Waterfall_Quest.java:781-796), the amulet working with all eighteen laid, a deliberate deviation
/// (design §2, U184).
#[test]
fn a_hosted_bot_lays_its_runes_on_glarials_stands_and_the_amulet_on_her_statue() {
    let mut rows = "scenery\t483\t665\t3270\t0\t1\t1\n".to_owned();
    for (id, (x, y)) in STANDS {
        rows.push_str(&format!("scenery\t{id}\t{x}\t{y}\t0\t1\t1\n"));
    }
    let mut defs: Vec<(u16, u8, u8, u8)> = STANDS.iter().map(|s| (s.0, 1, 1, 1)).collect();
    defs.push((STATUE, 1, 1, 1));
    let entries = [(664, 3269), (664, 3270), (665, 3269), (665, 3271), (666, 3269), (666, 3270)];
    let realm = crossing_realm(
        (690, 3290),
        &[((656, 3260), &STATUE_STEPS), ((638, 3260), &STATUE_DOWN)],
        vec![(
            bespoke(
                "BAXTORIAN_STATUE_483_AMULET@665_3270",
                "BAXTORIAN_STATUE",
                &entries,
                (647, 3267),
                &[(AIR, 6), (WATER, 6), (EARTH, 6)],
                Some((665, 3270)),
            ),
            &[(GLARIALS_AMULET, 1), (AIR, 6), (WATER, 6), (EARTH, 6)],
        )],
        &defs,
        &rows,
    );
    let pack = [(GLARIALS_AMULET, 1), (AIR, 6), (WATER, 6), (EARTH, 6)];
    let laid = std::rc::Rc::new(RefCell::new(Vec::<(u16, u16)>::new()));
    let l = laid.clone();
    let (whys, s) = cross(realm, &walk_to(647, 3267), 600, Server::new((663, 3269), &pack), move |s, c| {
        let Cmd::UseOnObject(at, slot) = *c else { return };
        let Some(item) = s.slot_of(slot) else { return };
        if let Some(&(stand, _)) = STANDS.iter().find(|st| st.1 == at)
            && [AIR, WATER, EARTH].contains(&item)
            && s.near(at, 1)
        {
            let name = match item {
                AIR => "air-rune",
                WATER => "water-rune",
                _ => "earth-rune",
            };
            if l.borrow().contains(&(stand, item)) {
                s.say(&format!("you have already placed a{name} here"));
                return;
            }
            s.say(&format!("you place the {name} on the stand"));
            s.say("the rune stone crumbles into dust");
            s.remove(item, 1);
            l.borrow_mut().push((stand, item));
        } else if at == (665, 3270) && item == GLARIALS_AMULET && s.near(at, 1) {
            s.say("you place the amulet around the statue");
            if l.borrow().len() < 18 {
                s.after(3, |s| s.say("nothing happens"));
                return;
            }
            s.after(3, |s| s.say("you hear a loud rumble beneath you"));
            s.after(6, |s| s.say("the ground raises up before you"));
            s.after(9, |s| s.teleport((647, 3267)));
        }
    });
    landed(&whys, &s, (647, 3267));
    assert_eq!(laid.borrow().len(), 18, "each stand's three runes, once each");
    assert_eq!((s.count(AIR), s.count(WATER), s.count(EARTH), s.count(GLARIALS_AMULET)), (0, 0, 0, 1));
}

/// The Ernest basement's steps from (218, 3370) to (235, 3390), the lever doors shut, as the walk file has them.
const BASEMENT: [&str; 21] = [
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
    "00000000d0f868d0f868d0f8680000000000",
    "00000000d6ff6bd6ff6bd6ff6b0000000000",
    "00000000d6ff6b161f0b161f0b0000000000",
    "00000000d6ff6bd0f868d0f8680000000000",
    "00000000d6ff6bd6ff6bd6ff6b0000000000",
    "00000000161f0b161f0b161f0b0000000000",
    "00000000d0f8f8f8f868d0f8f8f8f8680000",
    "00000000d6ffffffff6bd6ffffffff6b0000",
    "00000000d6ffffffff6b161f1f1f1f0b0000",
    "00000000561fdfffff6b0000000000000000",
    "000000004200d6ffff6b0000000000000000",
    "0000000012181e1f1f0b0000000000000000",
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
    "000000000000000000000000000000000000",
];
// Its lever doors (`act::MAZE_DOORS`), and the open frame one stands as for 3 seconds (Functions.java:1691-1708).
use crate::walker::act::MAZE_DOORS;
const DOORFRAME: u16 = 11;
/// Levers A to F (SceneryLocs).
const LEVERS: [(u16, (u16, u16)); 6] = [
    (124, (225, 3386)),
    (125, (222, 3382)),
    (126, (222, 3378)),
    (127, (223, 3375)),
    (128, (229, 3375)),
    (129, (230, 3376)),
];
/// The maze's rooms, as hbj's walk file anchors its transports.
const ROOMS: [(u32, u32); 7] =
    [(224, 3376), (225, 3376), (226, 3378), (228, 3376), (228, 3382), (229, 3378), (223, 3381)];

/// Whether door `id` opens with the levers `down` (bit A first), as ErnestTheChicken.java:555-692 has them.
fn opens(id: u16, down: u8) -> bool {
    let d = |l: usize| down & (1 << l) != 0;
    let (a, b, c, dd, e, f) = (d(0), d(1), d(2), d(3), d(4), d(5));
    match id {
        25 => !a && !b && dd && e && f,
        26 => !b && dd && f,
        27 => a && b && dd,
        28 => dd,
        29 => !a && !b && c && dd && !e && f,
        30 => !e && f,
        31 => !b && dd && !f,
        32 => a && b && !c && !dd && !e && !f,
        33 => (!c && dd) || (!a && !b && c && dd && !e && f),
        _ => false,
    }
}

/// Through the Ernest basement maze from the room of its ladder to the room of door 29: levers pulled, each a line
/// (ErnestTheChicken.java:220-245), and doors opened where the levers let them, the player moved through (:534-694,
/// Functions.java:1710-1755), "The door is locked" where they do not.
#[test]
fn a_hosted_bot_pulls_the_ernest_levers_and_opens_its_doors_into_the_far_room() {
    let mut transports = Vec::new();
    for &to in &ROOMS {
        let from: Vec<(u32, u32)> = ROOMS.iter().copied().filter(|&r| r != to).collect();
        transports.push((
            bespoke(
                &format!("ERNEST_BASEMENT_MAZE#to_{}_{}", to.0, to.1),
                "ERNEST_BASEMENT_MAZE",
                &from,
                to,
                &[],
                None,
            ),
            &[][..],
        ));
    }
    let mut rows = String::new();
    for (id, (x, y)) in LEVERS {
        rows.push_str(&format!("scenery\t{id}\t{x}\t{y}\t0\t1\t1\n"));
    }
    for (id, x, y, dir) in MAZE_DOORS {
        rows.push_str(&format!("wall\t{id}\t{x}\t{y}\t{dir}\n"));
    }
    let defs: Vec<(u16, u8, u8, u8)> = LEVERS.iter().map(|l| (l.0, 1, 1, 0)).collect();
    let realm = crossing_realm((240, 3400), &[((218, 3370), &BASEMENT)], transports, &defs, &rows);
    let down = std::rc::Rc::new(Cell::new(0u8));
    let d = down.clone();
    let (whys, s) = cross(realm, &walk_to(228, 3382), 900, Server::new((224, 3383), &[]), move |s, c| match *c {
        Cmd::Object(1, at) => {
            let Some(l) = LEVERS.iter().position(|lv| lv.1 == at) else { return };
            if !s.near(at, 1) {
                return;
            }
            d.set(d.get() ^ (1 << l));
            let how = if d.get() & (1 << l) != 0 { "down" } else { "up" };
            s.say(&format!("You pull lever {} {how}", (b'A' + l as u8) as char));
            s.say("you hear a clunk");
        }
        Cmd::Wall(at, dir) => {
            let Some(&(id, ..)) = MAZE_DOORS.iter().find(|m| (m.1, m.2) == at && m.3 == dir) else { return };
            let (x, y) = (at.0, at.1);
            let flank = if dir == 0 { (x, y - 1) } else { (x - 1, y) };
            if s.pos != at && s.pos != flank {
                return;
            }
            if !opens(id, d.get()) {
                s.say("The door is locked");
                return;
            }
            s.replace_wall(at, dir, DOORFRAME, id, 5);
            let through = if s.pos == at { flank } else { at };
            s.after(1, move |s| s.teleport(through));
        }
        _ => {}
    });
    landed(&whys, &s, (228, 3382));
}

// The crossings' steps, as the walk file has them.

/// The steps from (54, 722) to (72, 744).
const SHANTAY_STEPS: [&str; 23] = [
    "00000000000000d6ffffff6b00000000000200",
    "00000000000000d6ffff7f0b00000000000000",
    "00000000000000d6ff7f0b0000000000000000",
    "00000000000000d6ff6b000000000000000000",
    "000000000000d0fefffb680000000000000000",
    "680000000000d6fffffffb68d0680000000000",
    "6b0000000000d6ffffffff6bd66b0000000000",
    "6b0000000010deffffffff6bd66b00000000d0",
    "6b0000000000d6ffffff7f0b160b00000000d6",
    "6b00000000d0feffffff6b000000000000d0fe",
    "6b00000000161f1f1f1f0b000000000000d6ff",
    "6b000000000000000000000000000000d0feff",
    "6b0000000000000000000000000000d0feffff",
    "fb68000000000000d068000000d0f8feffffff",
    "fffbf8f8f8f8f8f8fefbf8f8f8feffffffffff",
    "ffffffffffffff7f1fdfffffffffffffffffff",
    "ffffffffffffff6b00d6ffffffffffffffffff",
    "fffffffffffffffbf8feffffffffffffffffff",
    "ffffffffffffffffffffffffffffffffffffff",
    "ffffffffffffffffffffffffffffffffffffff",
    "ffffffffffffffffffffffffffffffffffffff",
    "ffffffffffffffffffffffffffffffffffffff",
    "ffffffffffffffffffffffffffffffffffffff",
];
/// The steps from (388, 1762) to (402, 1774).
const PARAMAYA_DOWN: [&str; 13] = [
    "000000000000000000000000000000",
    "000000000000000000000000000000",
    "000000000000000000000000000000",
    "000000000000000000000000000000",
    "000000000000001048000000000000",
    "0000000000000000d2680000000000",
    "000000001018d8f8fe7b0800000000",
    "000000000000561f1f4b0000000000",
    "000000000000426bd6420000000000",
    "0000000000001218184a0000000000",
    "000000000000000000520800000000",
    "000000000000000000020000000000",
    "000000000000000000000000000000",
];
/// The steps from (388, 2706) to (402, 2720).
const PARAMAYA_UP: [&str; 15] = [
    "000000000000000000000000000000",
    "000000000000000000000000000000",
    "000000000000000000000000000000",
    "000000000000000000000000000000",
    "000000000000000040000000000000",
    "0000000000400000d2680000000000",
    "00000000d0faf8f8fe7b0800000000",
    "000000101edf7f1fdf6b0000000000",
    "0000000000d66b00d66b0000000000",
    "0000000000d6fbf8fefb7808000000",
    "0000000010de7f1f1f5f0b00000000",
    "0000000000164b0000020000000000",
    "000000000000020000000000000000",
    "000000000000000000000000000000",
    "000000000000000000000000000000",
];
/// The steps from (652, 744) to (676, 762).
const GREW: [&str; 19] = [
    "ffffffffff6b00d66b00d0780a00d6ffffffff6b0000000000",
    "fffffffffffbf8fefbf8fe6b00d0feffffffff6b0000000000",
    "fffffffffffffffffffffffbf8feffffffffff6b0000000000",
    "ffffffffffffffffffffffffffffffffffffff6b0000000000",
    "ffffffffffffffffffffffffffffffffffffff6b0000000000",
    "ffffffffffffffffffffffffffffffffffffff6b0000000000",
    "ffffffffffffffffffffffffffffffffffffff6b0000000000",
    "7f1fdfffff7f1f1f1f1f1fdfffffffffffffff6b0000000000",
    "6b00d6ff7f0b0000000000161fdfffffffffff6b0000000000",
    "fbf8feff6b0000000000000000161fdfffffff6b0000000000",
    "ffffff7f0b00000000000000000000d6ffffff6b0000000000",
    "ffff7f0b00000000d0680000400010d6ffffff6b0000000000",
    "1fdf6b00000000101e1b185808000016dfffff6b0000000000",
    "00560b000000004000d0f86a0000000016dfff6b0000000000",
    "780a0000000000d2f8feff6b0000400000d6ff6b0000000000",
    "6b000000000000d6fffffffbf8780a0000d6ff6b0000000000",
    "6b0000000010d8feffff7f1fdf6b00000016df6b0000000000",
    "6b0000000000561f1f1f0b00560b00000000d66b0000000000",
    "6b00000000000200d07818580a0000000000d66b0000000000",
];
/// The steps from (754, 3452) to (772, 3480).
const GRILL: [&str; 29] = [
    "00000000000000000012181818184a00000000",
    "00000000000000000000000000004200000000",
    "00000000000000000000000000005218181818",
    "00000000000000000000000000004200000000",
    "00000000000000000000000000004200000000",
    "00000000000000104800000000004200000000",
    "0000000000004000d268000000004200000000",
    "0000d0f8f8781a181edb78080000d268000000",
    "00d07e1f1f0b000000d66b004000d66b000000",
    "181e0b000000000000d6fbf86a00d66b000000",
    "000000000000000000d6ffff6b00d66b000000",
    "000000000000004000161f1f0b00560b000000",
    "000000000000500a0000000000004200000000",
    "0000000050180a00d0f8f8f868004200000000",
    "0000000042000000d6ffffff6b000200000000",
    "000000500a000000d6ffffff6b000000000000",
    "0000500a00000000d6ffffff6b000000000000",
    "50180a0000000000d6ffffff6b000000000000",
    "0a00000000000000d6ffffff6b000000000000",
    "0000000000000000161f1f1f0b000000000000",
    "0000000000000000d0f8f86800000000000000",
    "0000000000000000d6ffff7b08000000000000",
    "6800000000d06800d6ff7f0b00000000000000",
    "1bd8f8f8f8fe7b18deff6b0000000000000000",
    "00161f1f1fdf6b00d67f0b0000000000000000",
    "0800000000165b18de6b000000000000000000",
    "0000000000000200164b000000000000000000",
    "00000000000000000012480000000000000000",
    "00000000000000000000420000000000000000",
];
/// The steps from (462, 3698) to (478, 3714).
const VIYELDI: [&str; 17] = [
    "0000000000400000004000000000000000",
    "0000000010daf8f8f86a00d0f868000000",
    "0000000000d6fffffffbf87e1fdb680000",
    "0040000000d6ffffffffff6b00d66b0000",
    "184a000000d6fffffffffffbf8fe6b0000",
    "0002000000d6fffffffffffffffffb6800",
    "0800000000d6ffffffffffffffffff6b00",
    "00000000501edfffffffffffffffff6b00",
    "000000004200d6ffff7f1f1fdfff7f0b00",
    "000000d0faf8feffff6b0000d6ff6b0000",
    "000000d6ffffffffff6b0000d6ff6b0000",
    "000000d6ff7f1fdffffbf8f8feff6b0000",
    "000000d6ff6b00d67f1fdfffffff6b0000",
    "0000d0fe7f1bd8fe6b00d6ffffff6b0000",
    "0010deff6b00d6fffbf8fefffffffb6800",
    "0000d6fffbf8feffffffff7f1fdfff6b00",
    "000016dfffffffff7f1f1f0bdf561f0b00",
];
/// The steps from (418, 3700) to (432, 3714).
const VIYELDI_DOWN: [&str; 15] = [
    "00000000000000000000164b000000",
    "000000000000000040000042000000",
    "000000000000000012080042000000",
    "000000000000000000000042000000",
    "0000001018d8680000000042000000",
    "0000000000d66b0000000042000000",
    "1048000000d66b00d0680042000000",
    "0002000000d66b00d66b0042000000",
    "0000000000d66b00160b0042000000",
    "f8f8f8f8f8fe6b0000000042000000",
    "fffffffffffffbf8f8f8f86a000000",
    "ffffffffffffffffffff7f0b000000",
    "ffffffffffffffffff7f0b00000000",
    "1f1f1f1f1f1f1f1f1f0b0000000000",
    "000000000000000000000000000000",
];
/// The steps from (690, 3410) to (718, 3428).
const BRIDGE: [&str; 19] = [
    "0000000000000000000000000000000000000000000000400040000000",
    "4800000000000000000000000000000000000000000000d2781ad86800",
    "1208001018480000000000000000000000000000000010de6b00d66b00",
    "000000000012080000000000000000000000000000000016dbf8fe7b08",
    "00000000000000000000000000000000000000000000000016df7f0b00",
    "00000040000040000040000000000000000000000000000000d66b0000",
    "400010da680002000002480040000000000000000000000000d66b0000",
    "1a0800d6fb680000000000101a080000000000000000000000160b0000",
    "000010defffbf8f8f87818d868000000000000d0680000000000000000",
    "000000d6ffff7f1fdf6b00d6fb6800000000d0fefbf8f8f86800000000",
    "0000d0feffff6b00d66b00d6ff6b00000000d6ffffffffff6b00000000",
    "0000d6fffffffbf8fefbf87e1f0b00000000161f5f1fdfff6b00000000",
    "0010deff7f1f1f1f1f1f1f0b00000000000000000200d67f1b48000000",
    "0000165f0b0000000000000000000000000000000010de6b0042000000",
    "00000002000000000010480000000000000000000000d6fbf86a000000",
    "00000000000040000000120800000000000000000000d6fffffb680000",
    "0000000000500a004000000000000000000000000000d6ffffff6b0000",
    "00000000500a0000d2f8f8680000000000000000d0f8feffff7f0b0000",
    "000000500a00000016df7f0b0000000000000010deffffffff6b000000",
];
/// The steps from (656, 3260) to (674, 3280).
const STATUE_STEPS: [&str; 21] = [
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "00000000000000000000000000000000000000",
    "000000000000d0f87818d8f868000000000000",
    "0000000000d0fe7f0b0016dffb680000000000",
    "00000000d0feff6b004000d6fffb6800000000",
    "00000000d67f1fdb781ad87e1fdf6b00000000",
    "00000000d66b00d66b00d66b00d66b00000000",
    "0000000016dbf8fefbf8fefbf87e0b00000000",
    "000000000016df7f1f5f1fdf7f0b0000000000",
    "000000000000d66b004200d66b000000000000",
    "000000000000d6fbf8faf8fe6b000000000000",
    "000000000000161f1f1f1fdf6b000000000000",
    "0000000000000000000000d66b000000000000",
    "0000000000000000000000160b000000000000",
];
/// The steps from (638, 3260) to (654, 3274).
const STATUE_DOWN: [&str; 15] = [
    "0000000000000000000000000000000000",
    "0000000000000000000000000000000000",
    "0000000000000000000000000000000000",
    "0000000000000000000000000000000000",
    "0000000000000000000000000000000000",
    "000000000000d0f87818d8f86800000000",
    "0000000000d0fe7f0b0016dffb68000000",
    "00000000d0feff6b004000d6fffb680000",
    "00000000d67f1fdb781ad87e1fdf6b0000",
    "00000000d66b00d66b00d66b00d66b0000",
    "0000000016dbf8fefbf8fefbf87e0b0000",
    "000000000016df7f1f5f1fdf7f0b000000",
    "000000000000d66b004200d66b00000000",
    "000000000000d6fbf8faf8fe6b00000000",
    "000000000000161f1f1f1f1f0b00000000",
];
