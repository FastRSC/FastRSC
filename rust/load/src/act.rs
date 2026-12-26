//! `Act`: a client's activity: a small state machine run once a tick on what its view holds. Each sends at most a
//! packet or two a tick, as a player clicking would: gathering at a site and banking or dropping what it gathered,
//! fighting a camp's NPCs (eating, looting, burying), pickpocketing or stealing from stalls, talking through dialogue
//! menus, trading with its partner, walking between towns, or standing about a town. Routes are the atlas's, shared;
//! nothing plans per client. A player that dies, or loses its route, stands about where it is from then on.

use crate::atlas::{Site, Target};
use crate::client::Ctx;
use crate::grid;
use crate::kit;
use crate::mix::{Activity, Plan};
use crate::wire;
use fastrsc_java::string::to_lower_case;
use std::collections::HashSet;
use std::io;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub const LINES: [&str; 14] = [
    "hello",
    "selling lobsters",
    "anyone for a duel",
    "buying iron ore",
    "lol",
    "where is the bank",
    "nice weather",
    "level up!",
    "trade me",
    "brb",
    "gf",
    "how do i get to varrock",
    "free stuff at the bank",
    "ty",
];

/// What every activity holds: its site, its cooldown, the route it walks and its banking.
struct Common {
    site: Arc<Site>,
    cooldown: i32,
    move_asked: bool,
    route: Option<Vec<i32>>,
    leg_end: i32,
    last_tile: i32,
    still: i32,
    resends: i32,
    bank_tries: i32,
    bank_wait: i32,
    /// Whether this bank visit's withdrawal went.
    withdrawn: bool,
}

pub struct Act {
    c: Common,
    kind: Kind,
}

enum Kind {
    Gather(Gather),
    Fight(Fight),
    Thieve(Thieve),
    Talk(Talk),
    Trade(Box<Trade>),
    Wander(Box<Wander>),
    Idle(Idle),
    Process(Box<Process>),
    Spam(Box<Spam>),
}

fn here(ctx: &Ctx) -> i32 {
    grid::pack(ctx.view.x, ctx.view.y)
}

fn did(ctx: &Ctx, action: &str) {
    ctx.pop.did(action);
}

impl Common {
    fn new(ctx: &Ctx) -> Common {
        Common {
            site: ctx.plan.site.clone(),
            cooldown: 0,
            move_asked: false,
            route: None,
            leg_end: -1,
            last_tile: -1,
            still: 0,
            resends: 0,
            bank_tries: 0,
            bank_wait: 0,
            withdrawn: false,
        }
    }

    // ---- walking a route ----

    fn follow(&mut self, waypoints: Option<&Vec<i32>>) {
        self.route = waypoints.cloned();
        self.leg_end = -1;
        self.still = 0;
        self.resends = 0;
    }

    /// One tick along the route: true once at its end (or lost on the way).
    fn walk(&mut self, ctx: &mut Ctx) -> io::Result<bool> {
        let Some(route) = self.route.as_ref() else {
            return Ok(true);
        };
        let here = here(ctx);
        let end = route[route.len() - 1];
        if grid::chebyshev(here, end) <= 1 {
            self.route = None;
            return Ok(true);
        }
        if here == self.last_tile {
            self.still += 1;
        } else {
            self.still = 0;
            self.last_tile = here;
        }
        let leg_done = self.leg_end >= 0 && grid::chebyshev(here, route[self.leg_end as usize]) <= 1;
        if self.leg_end >= 0 && !leg_done && self.still < 5 {
            return Ok(false);
        }
        if self.still >= 5 && {
            self.resends += 1;
            self.resends > 6
        } {
            did(ctx, "route lost");
            self.route = None;
            lost(ctx);
            return Ok(true);
        }
        let mut nearest = 0;
        for i in 0..route.len() {
            if grid::chebyshev(here, route[i]) <= grid::chebyshev(here, route[nearest]) {
                nearest = i;
            }
        }
        let from = (nearest + 1).min(route.len() - 1);
        let mut steps = grid::chebyshev(here, route[from]);
        let mut to = from + 1;
        while to < route.len()
            && steps + grid::chebyshev(route[to - 1], route[to]) <= grid::MAX_LEG
            && grid::chebyshev(route[from], route[to]) <= 120
        {
            steps += grid::chebyshev(route[to - 1], route[to]);
            to += 1;
        }
        let walk = wire::walk(route, from, to);
        ctx.send(wire::WALK, &walk)?;
        did(ctx, "walk leg");
        self.leg_end = to as i32 - 1;
        self.still = 0;
        Ok(false)
    }

    fn eat_if_hurt(&mut self, ctx: &mut Ctx) -> io::Result<bool> {
        let v = &ctx.view;
        if v.max_hits == 0 || v.hits * 2 >= v.max_hits {
            return Ok(false);
        }
        for i in 0..v.inv_count {
            if kit::is_food(ctx.view.inv_id[i as usize]) {
                ctx.send(wire::ITEM_COMMAND, &wire::item_command(i, 0))?;
                did(ctx, "eat");
                self.cooldown = 2;
                return Ok(true);
            }
        }
        Ok(false)
    }

    // ---- banking ----

    /// One tick at the bank: the nearest banker asked (right-click "Bank" where the world has it, else a talk and its
    /// menu's first option, "I'd like to access my bank account please"), then everything but the kept items
    /// deposited a stack a tick, then the bank closed. True once done or given up.
    fn bank(&mut self, ctx: &mut Ctx, keep: impl Fn(i32) -> bool) -> io::Result<bool> {
        self.bank_then(ctx, keep, None)
    }

    /// [`Common::bank`], with `withdraw`'s item and amount taken out after the deposits, before the bank closes.
    fn bank_then(
        &mut self,
        ctx: &mut Ctx,
        keep: impl Fn(i32) -> bool,
        withdraw: Option<(i32, i32)>,
    ) -> io::Result<bool> {
        if ctx.view.bank_open {
            for i in 0..ctx.view.inv_count as usize {
                if !ctx.view.inv_wielded[i] && !keep(ctx.view.inv_id[i]) {
                    if ctx.pop.rules.custom_banks && ctx.r.next_int_bound(3) == 0 {
                        ctx.send(wire::BANK_DEPOSIT_ALL, &[])?;
                    } else {
                        let id = ctx.view.inv_id[i];
                        let d = wire::deposit(id, ctx.view.amount_of(id), false);
                        ctx.send(wire::BANK_DEPOSIT, &d)?;
                    }
                    did(ctx, "deposit");
                    return Ok(false);
                }
            }
            if let Some((id, amount)) = withdraw
                && !self.withdrawn
            {
                ctx.send(wire::BANK_WITHDRAW, &wire::withdraw(id, amount, false))?;
                did(ctx, "withdraw");
                self.withdrawn = true;
                return Ok(false);
            }
            ctx.send(wire::BANK_CLOSE, &[])?;
            ctx.view.bank_open = false;
            self.withdrawn = false;
            self.bank_tries = 0;
            did(ctx, "banked");
            return Ok(true);
        }
        if ctx.view.menu_options > 0 {
            ctx.send(wire::MENU_REPLY, &[0])?;
            did(ctx, "bank menu");
            ctx.view.menu_options = 0;
            self.bank_wait = 8;
            return Ok(false);
        }
        if self.bank_wait > 0 {
            self.bank_wait -= 1;
            return Ok(false);
        }
        self.bank_tries += 1;
        if self.bank_tries > 30 {
            self.bank_tries = 0;
            did(ctx, "bank given up");
            return Ok(true);
        }
        let bankers = &ctx.pop.rules.atlas.bankers;
        let b = nearest_npc_to(ctx, |id| bankers.contains(&id), here(ctx), 12);
        if b < 0 {
            let w = wire::walk_to(grid::x(self.site.bank_tile), grid::y(self.site.bank_tile));
            ctx.send(wire::WALK, &w)?;
            did(ctx, "bank walk");
            self.bank_wait = 4;
            return Ok(false);
        }
        // A talk reaches a banker only from next to it (WalkToMobAction's radius 1); bankers roam their room, so a
        // player waits for one to come near and steps up to it, as a player at a bank does.
        let b = b as usize;
        let bx = ctx.view.npc_x[b];
        let by = ctx.view.npc_y[b];
        let sx = grid::x(self.site.bank_tile);
        let sy = grid::y(self.site.bank_tile);
        if (bx - ctx.view.x).abs().max((by - ctx.view.y).abs()) > 1 {
            if (by - sy).abs() == 1 && (bx - sx).abs() <= 8 {
                ctx.send(wire::WALK, &wire::walk_to(bx, sy))?;
                self.bank_wait = 2;
            } else if (bx - sx).abs() == 1 && (by - sy).abs() <= 8 {
                ctx.send(wire::WALK, &wire::walk_to(sx, by))?;
                self.bank_wait = 2;
            } else {
                self.bank_wait = 1;
            }
            return Ok(false);
        }
        let command = ctx.pop.rules.banker_command;
        let index = ctx.view.npc_index[b];
        if ctx.pop.rules.right_click_bank && command > 0 {
            ctx.send(if command == 1 { wire::NPC_COMMAND1 } else { wire::NPC_COMMAND2 }, &wire::short_payload(index))?;
        } else {
            ctx.send(wire::TALK, &wire::short_payload(index))?;
        }
        did(ctx, "bank ask");
        self.bank_wait = 8;
        Ok(false)
    }
}

/// From now on the client stands about where it is.
fn lost(ctx: &mut Ctx) {
    if !ctx.act_is_idle {
        let home = here(ctx);
        let idle = Act::idle(ctx, home, 6);
        ctx.replacement = Some(idle);
        ctx.act_is_idle = true;
        if ctx.traced() {
            ctx.label = to_lower_case(ctx.plan.activity.name());
        }
    }
}

// ---- what is in view ----

/// The nearest NPC in view of an id the test accepts, not fighting, within `range`; -1 for none.
fn nearest_npc(ctx: &Ctx, id: impl Fn(i32) -> bool, range: i32) -> i32 {
    let v = &ctx.view;
    let mut best = -1;
    let mut best_d = i32::MAX;
    for i in 0..v.npc_count as usize {
        if !id(v.npc_id[i]) || v.npc_sprite[i] >= 8 {
            continue;
        }
        let d = (v.npc_x[i] - v.x).abs().max((v.npc_y[i] - v.y).abs());
        if d <= range && d < best_d {
            best = i as i32;
            best_d = d;
        }
    }
    best
}

/// The NPC in view of an id the test accepts nearest `tile`, within `range` of it; -1 for none.
fn nearest_npc_to(ctx: &Ctx, id: impl Fn(i32) -> bool, tile: i32, range: i32) -> i32 {
    let v = &ctx.view;
    let mut best = -1;
    let mut best_d = i32::MAX;
    for i in 0..v.npc_count as usize {
        if !id(v.npc_id[i]) {
            continue;
        }
        let d = (v.npc_x[i] - grid::x(tile)).abs().max((v.npc_y[i] - grid::y(tile)).abs());
        if d <= range && d < best_d {
            best = i as i32;
            best_d = d;
        }
    }
    best
}

/// Drops the first item that is not kept; false when none is left.
fn drop_one(ctx: &mut Ctx, keep: impl Fn(i32) -> bool) -> io::Result<bool> {
    let mut i = ctx.view.inv_count - 1;
    while i >= 0 {
        let k = i as usize;
        if !ctx.view.inv_wielded[k] && !keep(ctx.view.inv_id[k]) {
            let d = wire::drop(i, ctx.view.inv_amount[k], ctx.pop.rules.drop_x);
            ctx.send(wire::DROP, &d)?;
            did(ctx, "drop");
            return Ok(true);
        }
        i -= 1;
    }
    Ok(false)
}

fn object_command(t: &Target) -> i32 {
    if t.command == 2 { wire::OBJECT_COMMAND2 } else { wire::OBJECT_COMMAND1 }
}

impl Act {
    pub fn of(ctx: &mut Ctx) -> Act {
        let plan: &Plan = ctx.plan;
        match plan.activity {
            Activity::Mine | Activity::Chop | Activity::Fish => Act::gather(ctx),
            Activity::Fight => {
                let c = Common::new(ctx);
                let ids = c.site.targets.iter().map(|t| t.id).collect();
                Act { c, kind: Kind::Fight(Fight { ids }) }
            }
            Activity::Pickpocket | Activity::Stall => {
                let c = Common::new(ctx);
                Act { c, kind: Kind::Thieve(Thieve { level: ctx.level("Thieving") }) }
            }
            Activity::Talk => {
                let c = Common::new(ctx);
                let ids = c.site.targets.iter().map(|t| t.id).collect();
                Act { c, kind: Kind::Talk(Talk { ids, menu_delay: -1, shop_ticks: 0 }) }
            }
            Activity::Trade => Act::trade(ctx),
            Activity::Wander => Act::wander(ctx),
            Activity::Idle => {
                let start = plan.site.start;
                Act::idle(ctx, start, 6)
            }
        }
    }

    fn idle(ctx: &mut Ctx, home: i32, radius: i32) -> Act {
        let mut c = Common::new(ctx);
        c.cooldown = ctx.r.next_int_bound(10);
        Act { c, kind: Kind::Idle(Idle { home, radius }) }
    }

    fn gather(ctx: &mut Ctx) -> Act {
        let c = Common::new(ctx);
        let skill = match ctx.plan.activity {
            Activity::Mine => "Mining",
            Activity::Chop => "Woodcutting",
            _ => "Fishing",
        };
        let g = Gather {
            state: GatherState::Work,
            level: ctx.level(skill),
            batching: ctx.pop.rules.batching,
            last_changes: 0,
            since_click: 100,
            since_progress: 0,
            patience: 0,
            tired: false,
        };
        Act { c, kind: Kind::Gather(g) }
    }

    fn trade(ctx: &mut Ctx) -> Act {
        let mut c = Common::new(ctx);
        let leader = ctx.number < ctx.plan.partner;
        // A trade needs the two within four tiles (PlayerTradeHandler.java:107-110).
        let idle = Act::idle(ctx, c.site.start, 1);
        c.cooldown = 20 + ctx.r.next_int_bound(100);
        let t = Trade { leader, asked: false, offered: false, accepted: false, confirmed: false, in_trade: 0, idle };
        Act { c, kind: Kind::Trade(Box::new(t)) }
    }

    fn wander(ctx: &mut Ctx) -> Act {
        let c = Common::new(ctx);
        let town = ctx.pop.rules.atlas.towns.iter().position(|t| **t == *c.site).map_or(-1, |i| i as i32);
        let idle = Act::idle(ctx, c.site.start, 6);
        let stay = 20 + ctx.r.next_int_bound(80);
        Act { c, kind: Kind::Wander(Box::new(Wander { town, going: false, idle, stay })) }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.kind, Kind::Idle(_))
    }

    /// What the client is doing, for the sampled messages.
    pub fn label(&self, plan: &Plan) -> String {
        let base = to_lower_case(plan.activity.name());
        match &self.kind {
            Kind::Gather(g) => format!("{base}.{}", g.state.name()),
            _ => base,
        }
    }

    /// Once a tick.
    pub fn tick(&mut self, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.dead {
            ctx.view.dead = false;
            did(ctx, "death");
            lost(ctx);
            return Ok(());
        }
        if self.c.cooldown > 0 {
            self.c.cooldown -= 1;
        }
        let v = &ctx.view;
        if self.c.move_asked && !v.fighting() && !v.bank_open && v.trade_with < 0 {
            // A step aside and back, as a player told to move does: the idle timer counts from the last step
            // (GameStateUpdater.java:101-139), and a player still unmoved a minute after the warning is logged out.
            self.c.move_asked = false;
            let dx = ctx.r.next_int_range(-1, 2);
            let dy = if ctx.r.next_boolean() { 1 } else { -1 };
            let w = wire::walk_to(ctx.view.x + dx, ctx.view.y + dy);
            ctx.send(wire::WALK, &w)?;
            did(ctx, "moved when told");
            return Ok(());
        }
        self.act(ctx)
    }

    /// The idle warning, which every activity answers the same way.
    pub fn heard(&mut self, ctx: &mut Ctx, m: &str) {
        if m.ends_with("Please move to a new area") {
            self.c.move_asked = true;
        }
        self.message(ctx, m);
    }

    /// Run inside another activity: its own cooldown, then its act.
    fn nested(&mut self, ctx: &mut Ctx) -> io::Result<()> {
        if self.c.cooldown > 0 {
            self.c.cooldown -= 1;
        }
        self.act(ctx)
    }

    /// A server message, as it arrives.
    fn message(&mut self, ctx: &Ctx, m: &str) {
        match &mut self.kind {
            Kind::Gather(g) => {
                if m.contains("too tired") {
                    g.tired = true;
                }
                if m.starts_with("There is currently no")
                    || m.contains("no ore")
                    || m.contains("You need")
                    || m.contains("has fallen")
                {
                    g.since_click = 100;
                }
            }
            // A trade request comes as a message of type 6 from the asker, with no text
            // (PlayerTradeHandler.java:175-179).
            Kind::Trade(t) if ctx.view.message_type == 6 && m.is_empty() => {
                t.asked = true;
            }
            _ => {}
        }
    }

    fn act(&mut self, ctx: &mut Ctx) -> io::Result<()> {
        let c = &mut self.c;
        match &mut self.kind {
            Kind::Gather(g) => g.act(c, ctx),
            Kind::Fight(f) => f.act(c, ctx),
            Kind::Thieve(t) => t.act(c, ctx),
            Kind::Talk(t) => t.act(c, ctx),
            Kind::Trade(t) => t.act(c, ctx),
            Kind::Wander(w) => w.act(c, ctx),
            Kind::Idle(i) => i.act(c, ctx),
            Kind::Process(p) => p.act(c, ctx),
            Kind::Spam(sp) => sp.act(c, ctx),
        }
    }

    /// The stress client's activities: a fixed job's, of its plan's site, as [`Act::of`] makes them, or, with a
    /// recipe, processing at a station, or, with a stressor, raw packets as many a tick as its knob says.
    pub fn stress(ctx: &mut Ctx, job: &Job) -> Act {
        match job {
            Job::Plan => Act::of(ctx),
            Job::Idle(radius) => {
                let start = ctx.plan.site.start;
                Act::idle(ctx, start, *radius)
            }
            Job::Process(recipe) => {
                let c = Common::new(ctx);
                let p = Process {
                    recipe: recipe.clone(),
                    state: GatherState::Work,
                    last_changes: 0,
                    since_click: 100,
                    since_progress: 100,
                    menu_step: 0,
                };
                Act { c, kind: Kind::Process(Box::new(p)) }
            }
            Job::Spam(kind, knob) => {
                let c = Common::new(ctx);
                let sp = Spam { kind: *kind, knob: knob.clone(), sent: 0, ignores: Vec::new(), draining: false };
                Act { c, kind: Kind::Spam(Box::new(sp)) }
            }
        }
    }
}

/// A stress job's activity beside its plan (see [`Act::stress`]).
#[derive(Clone)]
pub enum Job {
    /// The plan's activity, as [`Act::of`] makes it.
    Plan,
    /// Standing about the site's start, within the radius.
    Idle(i32),
    Process(Arc<Recipe>),
    /// A stressor and its live intensity, packets a tick.
    Spam(Stressor, Arc<std::sync::atomic::AtomicI32>),
}

/// A station's recipe: the station's scenery tile, the input used on it (`per_pack` withdrawn a bank visit), the items
/// kept at the bank, and the menu options answered after a use, by turns, each the first option naming it.
pub struct Recipe {
    pub station: i32,
    pub input: i32,
    pub per_pack: i32,
    pub keep: Vec<i32>,
    pub menu: Vec<String>,
}

/// Processing at a station: the input used on it until none is left, each menu answered, then a bank visit that
/// deposits the products and withdraws the input again.
struct Process {
    recipe: Arc<Recipe>,
    state: GatherState,
    last_changes: i32,
    since_click: i32,
    since_progress: i32,
    menu_step: usize,
}

impl Process {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        match self.state {
            GatherState::Work | GatherState::Drop => self.work(c, ctx),
            GatherState::ToBank => {
                if c.walk(ctx)? {
                    self.state = GatherState::Bank;
                }
                Ok(())
            }
            GatherState::Bank => {
                let r = self.recipe.clone();
                if c.bank_then(ctx, |id| r.keep.contains(&id), Some((r.input, r.per_pack)))? {
                    let back = c.site.from_bank.clone();
                    c.follow(back.as_ref());
                    self.state = GatherState::Back;
                }
                Ok(())
            }
            GatherState::Back => {
                if c.walk(ctx)? {
                    self.state = GatherState::Work;
                    self.since_click = 100;
                }
                Ok(())
            }
        }
    }

    fn work(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.menu_options > 0 {
            let want = self.recipe.menu.get(self.menu_step).map(|m| to_lower_case(m));
            let pick = want.and_then(|w| ctx.view.menu.iter().position(|o| to_lower_case(o).contains(&w))).unwrap_or(0);
            ctx.send(wire::MENU_REPLY, &[pick as u8])?;
            did(ctx, "menu reply");
            ctx.view.menu_options = 0;
            self.menu_step += 1;
            return Ok(());
        }
        if ctx.view.bank_open {
            ctx.send(wire::BANK_CLOSE, &[])?;
            ctx.view.bank_open = false;
            return Ok(());
        }
        if ctx.view.inv_changes != self.last_changes {
            self.last_changes = ctx.view.inv_changes;
            self.since_progress = 0;
            did(ctx, "processed");
        } else {
            self.since_progress += 1;
        }
        self.since_click += 1;
        let slot = ctx.view.slot_of(self.recipe.input);
        if slot < 0 {
            if self.since_progress < 3 {
                return Ok(());
            }
            if c.site.to_bank.is_some() {
                let to = c.site.to_bank.clone();
                c.follow(to.as_ref());
                self.state = GatherState::ToBank;
            } else if c.cooldown == 0 {
                did(ctx, "no input");
                c.cooldown = 30;
            }
            return Ok(());
        }
        if ctx.view.fighting() || !(self.since_click >= 10 && self.since_progress >= 6) {
            return Ok(());
        }
        let t = self.recipe.station;
        ctx.send(wire::USE_ITEM_ON_OBJECT, &wire::use_on_object(grid::x(t), grid::y(t), slot))?;
        did(ctx, "use on station");
        self.since_click = 0;
        self.menu_step = 0;
        Ok(())
    }
}

/// The stressors: each a cost the server pays for packets any player may send.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stressor {
    /// Delayed ignores added to the list's cap, then all but ten removed, over and over.
    DelayedIgnore,
    /// The sleeping bag used, then a sleep word a packet.
    Sleep,
    /// The sleeping bag used a packet.
    SleepBag,
    /// Feathers sold to the general store and bought back, by turns, its keeper traded with while the shop is shut.
    Shop,
    /// Chat lines of the knob's length (`<knob>-len`).
    Chat,
    /// `::uniqueonline` a packet.
    UniqueOnline,
}

const SHOPKEEPER: i32 = 55;
const MAX_SHOP_AMOUNT: i32 = 65_535;

struct Spam {
    kind: Stressor,
    knob: Arc<std::sync::atomic::AtomicI32>,
    sent: u64,
    ignores: Vec<String>,
    draining: bool,
}

impl Spam {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.menu_options > 0 {
            ctx.send(wire::MENU_REPLY, &[0])?;
            ctx.view.menu_options = 0;
            return Ok(());
        }
        let k = self.knob.load(Ordering::Relaxed);
        for i in 0..k.max(0) {
            if !self.one(c, ctx, i)? {
                break;
            }
            self.sent += 1;
        }
        Ok(())
    }

    /// The tick's `i`-th packet; false when the stressor sends nothing more this tick.
    fn one(&mut self, _c: &mut Common, ctx: &mut Ctx, i: i32) -> io::Result<bool> {
        match self.kind {
            Stressor::DelayedIgnore => {
                if !self.draining && self.ignores.len() >= 100 {
                    self.draining = true;
                }
                if self.draining {
                    if self.ignores.len() > 10 {
                        let name = self.ignores.pop().expect("a name");
                        ctx.send(wire::REMOVE_IGNORE, &wire::line(&name))?;
                        return Ok(true);
                    }
                    self.draining = false;
                }
                let name = format!("zq{}", radix36(self.sent));
                ctx.send(wire::ADD_DELAYED_IGNORE, &wire::line(&name))?;
                self.ignores.push(name);
                did(ctx, "delayed ignore");
                Ok(true)
            }
            Stressor::Sleep | Stressor::SleepBag => {
                if self.kind == Stressor::SleepBag || (i == 0 && !ctx.view.sleeping) {
                    let bag = ctx.view.slot_of(kit::SLEEPING_BAG);
                    if bag < 0 {
                        return Ok(false);
                    }
                    ctx.send(wire::ITEM_COMMAND, &wire::item_command(bag, 0))?;
                    did(ctx, "sleeping bag");
                    return Ok(true);
                }
                ctx.send(wire::SLEEPWORD, &wire::line("-null-"))?;
                did(ctx, "sleep word");
                Ok(true)
            }
            Stressor::Shop => {
                if ctx.view.shop_open {
                    let stock = ctx.view.shop.iter().find(|s| s.0 == kit::FEATHER).map_or(0, |s| s.1);
                    let op = if i % 2 == 0 { wire::SHOP_SELL } else { wire::SHOP_BUY };
                    ctx.send(op, &wire::shop_trade(kit::FEATHER, stock, MAX_SHOP_AMOUNT))?;
                    did(ctx, "shop trade");
                    return Ok(true);
                }
                if i > 0 || ctx.view.tick % 4 != 0 {
                    return Ok(false);
                }
                let n = nearest_npc(ctx, |id| id == SHOPKEEPER, 15);
                if n < 0 {
                    return Ok(false);
                }
                ctx.send(wire::NPC_COMMAND1, &wire::short_payload(ctx.view.npc_index[n as usize]))?;
                did(ctx, "shop open");
                Ok(false)
            }
            Stressor::Chat => {
                let text = stress_line(self.sent, 80);
                let chat = fastrsc_server::protocol::chat_cipher::encode(&text).expect("a line the cipher encodes");
                ctx.send(wire::CHAT, &chat)?;
                did(ctx, "chat");
                Ok(true)
            }
            Stressor::UniqueOnline => {
                ctx.send(wire::COMMAND, &wire::line("uniqueonline"))?;
                did(ctx, "uniqueonline");
                Ok(true)
            }
        }
    }
}

fn radix36(mut n: u64) -> String {
    const D: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut b = Vec::new();
    while n > 0 {
        b.push(D[(n % 36) as usize]);
        n /= 36;
    }
    b.reverse();
    String::from_utf8(b).expect("ascii")
}

/// A line of `length` letters and spaces that differs by `n`, so no filter or cache sees repeats.
fn stress_line(n: u64, length: usize) -> String {
    let head = format!("{} ", radix36(n));
    let mut s = String::with_capacity(length + 16);
    while s.len() < length {
        s.push_str(&head);
        s.push_str("stress line ");
    }
    s.truncate(length.max(1));
    s
}

// ---- the activities ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum GatherState {
    Work,
    ToBank,
    Bank,
    Back,
    Drop,
}

impl GatherState {
    fn name(self) -> &'static str {
        match self {
            GatherState::Work => "work",
            GatherState::ToBank => "to_bank",
            GatherState::Bank => "bank",
            GatherState::Back => "back",
            GatherState::Drop => "drop",
        }
    }
}

/// Mining, woodcutting or fishing at a site: work its targets, bank (or drop) a full inventory, go back.
struct Gather {
    state: GatherState,
    level: i32,
    batching: bool,
    last_changes: i32,
    since_click: i32,
    since_progress: i32,
    patience: i32,
    tired: bool,
}

impl Gather {
    fn set(&mut self, ctx: &mut Ctx, state: GatherState) {
        self.state = state;
        if ctx.traced() && ctx.replacement.is_none() {
            ctx.label = format!("{}.{}", to_lower_case(ctx.plan.activity.name()), state.name());
        }
    }

    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        match self.state {
            GatherState::Work => self.work(c, ctx)?,
            GatherState::ToBank => {
                if c.walk(ctx)? {
                    self.set(ctx, GatherState::Bank);
                }
            }
            GatherState::Bank => {
                if c.bank(ctx, kit::is_tool)? {
                    let back = c.site.from_bank.clone();
                    c.follow(back.as_ref());
                    self.set(ctx, GatherState::Back);
                }
            }
            GatherState::Back => {
                if c.walk(ctx)? {
                    self.set(ctx, GatherState::Work);
                }
            }
            GatherState::Drop => {
                if !drop_one(ctx, kit::is_tool)? {
                    self.set(ctx, GatherState::Work);
                }
            }
        }
        Ok(())
    }

    fn work(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.full() {
            if c.site.to_bank.is_some() && ctx.r.next_int_bound(4) != 0 {
                let to = c.site.to_bank.clone();
                c.follow(to.as_ref());
                self.set(ctx, GatherState::ToBank);
            } else {
                self.set(ctx, GatherState::Drop);
            }
            return Ok(());
        }
        if self.tired {
            self.tired = false;
            did(ctx, "tired");
        }
        if ctx.view.inv_changes != self.last_changes {
            self.last_changes = ctx.view.inv_changes;
            self.since_progress = 0;
            did(ctx, "gathered");
        } else {
            self.since_progress += 1;
        }
        self.since_click += 1;
        if ctx.view.fighting() {
            return Ok(());
        }
        let again = if self.batching {
            self.since_progress >= 12 && self.since_click >= 12
        } else {
            self.since_click >= self.patience || self.since_progress == 0 && self.since_click >= 2
        };
        if !again {
            return Ok(());
        }
        let Some(t) = self.pick(c, ctx) else {
            return Ok(());
        };
        ctx.send(object_command(&t), &wire::tile(grid::x(t.tile), grid::y(t.tile)))?;
        did(ctx, &format!("click {}", to_lower_case(ctx.plan.activity.name())));
        self.since_click = 0;
        self.patience = 5 + ctx.r.next_int_bound(4);
        Ok(())
    }

    /// A target within reach of the level, nearer ones likelier.
    fn pick(&self, c: &Common, ctx: &mut Ctx) -> Option<Target> {
        let ts = &c.site.targets;
        let mut best = None;
        let mut best_score = i32::MAX;
        for _ in 0..4 {
            let t = ts[ctx.r.next_int_bound(ts.len() as i32) as usize];
            if t.level > self.level {
                continue;
            }
            let score = grid::chebyshev(here(ctx), t.tile) + ctx.r.next_int_bound(6);
            if score < best_score {
                best = Some(t);
                best_score = score;
            }
        }
        best
    }
}

/// Fighting a camp's NPCs: attack one not already fighting, eat when hurt, take bones and coins, bury the bones.
struct Fight {
    ids: HashSet<i32>,
}

impl Fight {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if c.eat_if_hurt(ctx)? {
            return Ok(());
        }
        if ctx.view.fighting() || c.cooldown > 0 {
            return Ok(());
        }
        for i in 0..ctx.view.item_count as usize {
            let v = &ctx.view;
            let id = v.item_id[i];
            if (id == kit::BONES || id == kit::BIG_BONES || id == kit::COINS)
                && !v.full()
                && (v.item_x[i] - v.x).abs().max((v.item_y[i] - v.y).abs()) <= 3
            {
                let t = wire::take(v.item_x[i], v.item_y[i], id);
                ctx.send(wire::TAKE, &t)?;
                did(ctx, "take");
                c.cooldown = 3;
                return Ok(());
            }
        }
        let bones = if ctx.view.slot_of(kit::BONES) >= 0 {
            ctx.view.slot_of(kit::BONES)
        } else {
            ctx.view.slot_of(kit::BIG_BONES)
        };
        if bones >= 0 {
            ctx.send(wire::ITEM_COMMAND, &wire::item_command(bones, 0))?;
            did(ctx, "bury");
            c.cooldown = 2;
            return Ok(());
        }
        if ctx.view.full() {
            drop_one(ctx, |id| kit::is_food(id) || id == kit::COINS)?;
            c.cooldown = 1;
            return Ok(());
        }
        let n = nearest_npc(ctx, |id| self.ids.contains(&id), 10);
        if n >= 0 {
            ctx.send(wire::ATTACK_NPC, &wire::short_payload(ctx.view.npc_index[n as usize]))?;
            did(ctx, "attack");
            c.cooldown = 6 + ctx.r.next_int_bound(5);
        } else if grid::chebyshev(here(ctx), c.site.start) > 6 {
            ctx.send(wire::WALK, &wire::walk_to(grid::x(c.site.start), grid::y(c.site.start)))?;
            c.cooldown = 6;
        } else {
            c.cooldown = 3;
        }
        Ok(())
    }
}

/// Pickpocketing a site's marks, or stealing from its stalls; eating when hurt, dropping loot once full.
struct Thieve {
    level: i32,
}

impl Thieve {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if c.eat_if_hurt(ctx)? || ctx.view.fighting() || c.cooldown > 0 {
            return Ok(());
        }
        if ctx.view.full() {
            drop_one(ctx, |id| kit::is_food(id) && id != kit::CAKE || id == kit::COINS || kit::is_tool(id))?;
            c.cooldown = 1;
            return Ok(());
        }
        if ctx.plan.activity == Activity::Stall {
            let t = c.site.targets[ctx.r.next_int_bound(c.site.targets.len() as i32) as usize];
            ctx.send(object_command(&t), &wire::tile(grid::x(t.tile), grid::y(t.tile)))?;
            did(ctx, "steal");
            c.cooldown = 4 + ctx.r.next_int_bound(4);
            return Ok(());
        }
        let mut mark = None;
        let mut n = -1;
        for t in &c.site.targets {
            if t.level <= self.level {
                let at = nearest_npc(ctx, |id| id == t.id, 10);
                if at >= 0 {
                    mark = Some(*t);
                    n = at;
                    break;
                }
            }
        }
        if let Some(mark) = mark {
            let op = if mark.command == 2 { wire::NPC_COMMAND2 } else { wire::NPC_COMMAND1 };
            ctx.send(op, &wire::short_payload(ctx.view.npc_index[n as usize]))?;
            did(ctx, "pickpocket");
            c.cooldown = 3 + ctx.r.next_int_bound(4);
        } else if grid::chebyshev(here(ctx), c.site.start) > 6 {
            ctx.send(wire::WALK, &wire::walk_to(grid::x(c.site.start), grid::y(c.site.start)))?;
            c.cooldown = 6;
        } else {
            c.cooldown = 4;
        }
        Ok(())
    }
}

/// Talking to the site's NPCs: a talk, each menu answered at random after a pause, then a while before the next.
struct Talk {
    ids: HashSet<i32>,
    menu_delay: i32,
    shop_ticks: i32,
}

impl Talk {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.menu_options > 0 {
            if self.menu_delay < 0 {
                self.menu_delay = 1 + ctx.r.next_int_bound(4);
            } else {
                let was = self.menu_delay;
                self.menu_delay -= 1;
                if was == 0 {
                    let reply = ctx.r.next_int_bound(ctx.view.menu_options) as u8;
                    ctx.send(wire::MENU_REPLY, &[reply])?;
                    did(ctx, "menu reply");
                    ctx.view.menu_options = 0;
                    self.menu_delay = -1;
                }
            }
            return Ok(());
        }
        if ctx.view.bank_open {
            ctx.send(wire::BANK_CLOSE, &[])?;
            ctx.view.bank_open = false;
            return Ok(());
        }
        if ctx.view.shop_open {
            self.shop_ticks += 1;
            if self.shop_ticks > 4 {
                ctx.send(wire::SHOP_CLOSE, &[])?;
                ctx.view.shop_open = false;
                self.shop_ticks = 0;
            }
            return Ok(());
        }
        if c.cooldown > 0 {
            return Ok(());
        }
        let n = nearest_npc(ctx, |id| self.ids.contains(&id), 12);
        if n >= 0 {
            ctx.send(wire::TALK, &wire::short_payload(ctx.view.npc_index[n as usize]))?;
            did(ctx, "talk");
            c.cooldown = 15 + ctx.r.next_int_bound(40);
        } else {
            let x = grid::x(c.site.start) + ctx.r.next_int_range(-5, 6);
            let y = grid::y(c.site.start) + ctx.r.next_int_range(-5, 6);
            ctx.send(wire::WALK, &wire::walk_to(x, y))?;
            c.cooldown = 8;
        }
        Ok(())
    }
}

/// Trading with its partner at their bank: the lower-numbered one asks every one to three minutes, the other answers
/// the request with its own; each offers a stack of coins and an item, accepts, and confirms. A trade that stalls is
/// declined.
struct Trade {
    leader: bool,
    asked: bool,
    offered: bool,
    accepted: bool,
    confirmed: bool,
    in_trade: i32,
    idle: Act,
}

impl Trade {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.trade_with >= 0 {
            self.in_trade += 1;
            if !self.offered {
                let v = &ctx.view;
                let mut item = -1;
                for i in 0..v.inv_count as usize {
                    if !v.inv_wielded[i] && v.inv_id[i] != kit::COINS {
                        item = i as i32;
                        break;
                    }
                }
                let have = ctx.view.amount_of(kit::COINS);
                let coins = have.min(10 + ctx.r.next_int_bound(500));
                let mut ids = [0i32; 2];
                let mut amounts = [0i32; 2];
                let mut k = 0;
                if coins > 0 {
                    ids[k] = kit::COINS;
                    amounts[k] = coins;
                    k += 1;
                }
                if item >= 0 {
                    ids[k] = ctx.view.inv_id[item as usize];
                    amounts[k] = 1;
                    k += 1;
                }
                ctx.send(wire::TRADE_OFFER, &wire::offer(&ids, &amounts, k))?;
                self.offered = true;
                return Ok(());
            }
            if ctx.view.trade_confirm && !self.confirmed {
                ctx.send(wire::TRADE_CONFIRM, &[])?;
                self.confirmed = true;
            } else if !self.accepted && self.in_trade > 3 && ctx.view.trade_offered {
                ctx.send(wire::TRADE_ACCEPT, &[])?;
                self.accepted = true;
            } else if self.in_trade > 40 {
                ctx.send(wire::TRADE_DECLINE, &[])?;
                did(ctx, "trade declined");
                self.in_trade = 0;
            }
            return Ok(());
        }
        if self.in_trade > 0 {
            did(ctx, if self.confirmed { "trade done" } else { "trade closed" });
            self.in_trade = 0;
            c.cooldown = if self.leader { 90 + ctx.r.next_int_bound(200) } else { 0 };
        }
        self.offered = false;
        self.accepted = false;
        self.confirmed = false;
        let partner = ctx.pop.client(ctx.plan.partner);
        let index = partner.map_or(-1, |p| p.server_index.load(Ordering::SeqCst));
        if self.asked && index >= 0 {
            self.asked = false;
            ctx.send(wire::TRADE_REQUEST, &wire::short_payload(index))?;
            return Ok(());
        }
        if self.leader && c.cooldown == 0 && index >= 0 {
            ctx.send(wire::TRADE_REQUEST, &wire::short_payload(index))?;
            did(ctx, "trade request");
            c.cooldown = 30;
            return Ok(());
        }
        self.idle.nested(ctx)
    }
}

/// Walking from town to town by the atlas's routes, a minute or so in each.
struct Wander {
    town: i32,
    going: bool,
    idle: Act,
    stay: i32,
}

impl Wander {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if self.going {
            if c.walk(ctx)? {
                self.going = false;
                self.stay = 30 + ctx.r.next_int_bound(100);
                did(ctx, "arrived");
            }
            return Ok(());
        }
        let staying = self.stay > 0;
        self.stay -= 1;
        if staying || self.town < 0 {
            return self.idle.nested(ctx);
        }
        let atlas = ctx.pop.rules.atlas.clone();
        let next = &atlas.routes[self.town as usize];
        if next.is_empty() {
            self.stay = 1000;
            return Ok(());
        }
        let options: Vec<i32> = next.keys().copied().collect();
        let to = options[ctx.r.next_int_bound(options.len() as i32) as usize];
        c.follow(next.get(&to));
        self.town = to;
        self.going = true;
        Ok(())
    }
}

/// Standing about: a short walk near its tile every few seconds.
struct Idle {
    home: i32,
    radius: i32,
}

impl Idle {
    fn act(&mut self, c: &mut Common, ctx: &mut Ctx) -> io::Result<()> {
        if ctx.view.menu_options > 0 {
            let reply = ctx.r.next_int_bound(ctx.view.menu_options) as u8;
            ctx.send(wire::MENU_REPLY, &[reply])?;
            ctx.view.menu_options = 0;
            return Ok(());
        }
        if c.cooldown > 0 {
            return Ok(());
        }
        let x = grid::x(self.home) + ctx.r.next_int_range(-self.radius, self.radius + 1);
        let y = grid::y(self.home) + ctx.r.next_int_range(-self.radius, self.radius + 1);
        ctx.send(wire::WALK, &wire::walk_to(x, y))?;
        c.cooldown = 5 + ctx.r.next_int_bound(8);
        Ok(())
    }
}
