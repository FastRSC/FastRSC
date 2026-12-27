//! `bot.openBank(bank?)` and `bot.ensureLoadout(loadout)`: the bank opened, and what the bot carries made so.
//!
//! `bot.openBank` opens one of the banks (those listed, or every bank a banker or a chest opens): inside one, where the
//! bot stands (`walk::bank_tiles`, `World::bank_at`); elsewhere at the end of one route to all of them (`route_to` of
//! `banks_goal`, trip.rs), which ends at the one the bot's own trip reaches cheapest, its transports and fares counted
//! (`walk::step::Navigator::cheapest_goal`). A banker standing inside a bank opens it, by its `Bank` command where the
//! realm takes it, else talked to and its menu answered; a chest by its command. It is done once the bank is open.
//! `bot.ensureLoadout`'s trip is the same.
//!
//! `bot.ensureLoadout(loadout)`: what the bot carries, made so. A loadout names its bands, each an item or a list of
//! items counted together with a `min`, a `max` or a `target`; a `fill` item for the room they leave; the banks; and
//! whether a full pack goes to the bank. A band below its `min` or above its `max`, a fill below its `min`, or a full
//! pack holding something no band names, sends the bot on a trip to the banks: one route to all of them (`route_to`
//! of `banks_goal`), which ends at the one its trip reaches cheapest; unless the bank, as last seen open, would settle
//! nothing (a full pack takes nothing from it), when it warns. At the open bank each band settles to its target, one
//! without a target to the bound it broke, and is otherwise left as it is, its worn items banked only from an
//! equipment tab; what no band names is banked, but for what is worn; the fill takes the room left; and what is worn
//! is worn. Done when there is nothing to do, so that `bot.ensureLoadout(l) ?? next` goes on.
//!
//! The bank's deposits and withdrawals are the server's own at once, each in turn as it comes (BankHandler.java:53-90,
//! Player.java:2473-2536): a tick sends as many as the cap of commands takes. Wearing goes through a plugin, one a
//! tick (ItemEquip.java:80, PluginHandler.java:276-293, GameTickEventStore.java:50-58), and wearing from the pack
//! closes the bank (ItemEquip.java:28-30): it comes last.

use super::*;
use bot_lang::api::{LOADOUT_BAND, LOADOUT_BANK, LOADOUT_ITEM, LOADOUT_REF, MAX_COMMANDS, VIEW_ITEM};

/// The most banks a set of them holds: one bit each of a goal's tile (`banks_goal`).
const MOST_BANKS: usize = 31;

/// The goal tile of a set of the world's banks, by their bits: past the map, x's top bit set.
pub(super) fn banks_goal(set: u32) -> (u16, u16) {
    (0x8000 | (set >> 16) as u16, set as u16)
}

/// The set of banks a goal tile stands for; None for a tile of the map.
pub(super) fn banks_of_goal((x, y): (u16, u16)) -> Option<u32> {
    (x & 0x8000 != 0).then_some(((x & 0x7fff) as u32) << 16 | y as u32)
}

/// A band: its items, counted together, and its bounds.
struct Band {
    ids: Vec<u16>,
    min: Option<u32>,
    target: Option<u32>,
    max: Option<u32>,
    equip: bool,
}

/// The fill: its item, its min and whether it is worn.
#[derive(Clone, Copy)]
struct Fill {
    id: u16,
    min: Option<u32>,
    equip: bool,
}

/// A loadout as the host reads it.
struct Loadout {
    bands: Vec<Band>,
    fill: Option<Fill>,
    banks: u32,
    when_full: bool,
    /// Every item its bands and fill name, by id.
    named: Vec<u16>,
}

impl Loadout {
    fn names(&self, id: u16) -> bool {
        self.named.binary_search(&id).is_ok()
    }
}

/// What the bot carries unworn, what it wears and what the bank holds as last seen, each item's amount by id: read
/// once a call, so that each count a band asks for is a lookup.
struct Counts {
    carried: Vec<(u16, u32)>,
    worn: Vec<(u16, u32)>,
    banked: Vec<(u16, u32)>,
}

fn tally(mut v: Vec<(u16, u32)>) -> Vec<(u16, u32)> {
    v.sort_unstable_by_key(|e| e.0);
    v.dedup_by(|e, kept| {
        let same = e.0 == kept.0;
        if same {
            kept.1 = kept.1.saturating_add(e.1);
        }
        same
    });
    v
}

fn amount(v: &[(u16, u32)], id: u16) -> u32 {
    v.binary_search_by_key(&id, |e| e.0).map_or(0, |k| v[k].1)
}

impl Counts {
    fn of(view: &View) -> Counts {
        let worn = view.inventory.iter().filter(|i| i.bits & ITEM_WORN != 0).map(|i| (i.id, i.amount));
        Counts {
            carried: tally(
                view.inventory.iter().filter(|i| i.bits & ITEM_WORN == 0).map(|i| (i.id, i.amount)).collect(),
            ),
            worn: tally(worn.chain(view.worn.iter().map(|w| (w.id, w.amount))).collect()),
            banked: Vec::new(),
        }
    }

    /// How many of `ids` the bot holds: carried and worn.
    fn held(&self, ids: &[u16]) -> u32 {
        ids.iter()
            .map(|&id| amount(&self.carried, id).saturating_add(amount(&self.worn, id)))
            .fold(0, u32::saturating_add)
    }

    fn unworn(&self, id: u16) -> u32 {
        amount(&self.carried, id)
    }

    fn wearing_any(&self, ids: &[u16]) -> bool {
        ids.iter().any(|&id| amount(&self.worn, id) > 0)
    }

    fn banked_of(&self, id: u16) -> u32 {
        amount(&self.banked, id)
    }
}

/// A bound: a whole number, or none; `what` names it where it is not one.
fn whole(cx: &Cx<Packet>, v: Option<V>, what: impl FnOnce() -> String) -> Result<Option<u32>, String> {
    match v {
        None | Some(Value::Undef) => Ok(None),
        Some(Value::Num(n)) if n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64 => Ok(Some(n as u32)),
        Some(other) => Err(match cx.str(&other) {
            Some(s) => format!("{} is a whole number, 0 or more, not \"{s}\"", what()),
            None => format!("{} is a whole number, 0 or more", what()),
        }),
    }
}

impl<S: Seat> Host<'_, '_, S> {
    /// The banks a call goes to when it names none: those a banker or a chest opens.
    fn any_bank(&self) -> u32 {
        let world = &self.realm.map;
        let mut set = 0;
        for (b, o) in world.openers.iter().enumerate().take(MOST_BANKS) {
            if o.chest.is_some() || !o.staff.is_empty() {
                set |= 1 << b;
            }
        }
        set
    }

    /// An item a loadout names: a def, an item carried or worn, or a name.
    fn item_ref(&mut self, cx: &mut Cx<Packet>, v: &V) -> Result<u16, String> {
        cx.charge(LOADOUT_REF);
        let defs = &self.realm.defs;
        let view = self.view;
        match v {
            Value::Def { kind: ITEM, id } if *id >= 0 => {
                if !defs.has(ITEM, *id) {
                    return Err(format!("{} exists only on Kimchi; check bot.realm first", defs.name(ITEM, *id)));
                }
                Ok(*id as u16)
            }
            Value::Handle { kind: SLOT, id, .. } => {
                view.inventory.get(*id as usize).map(|i| i.id).ok_or_else(|| "an item no longer carried".to_owned())
            }
            Value::Handle { kind: WORN, id, .. } => view
                .worn
                .iter()
                .find(|w| w.slot as u64 == *id)
                .map(|w| w.id)
                .ok_or_else(|| "an item no longer worn".to_owned()),
            _ => match cx.str(v) {
                Some(name) => match defs.named(ITEM, name) {
                    [id] => Ok(*id as u16),
                    [] => Err(format!("no item is named \"{name}\"")),
                    ids => Err(format!("{} items are named \"{name}\": name one by its ItemId", ids.len())),
                },
                None => Err("an item is an ItemDef, an item carried or worn, or an item's name".to_owned()),
            },
        }
    }

    /// The banks a call names, as a set of the world's: one of `Bank`'s, a list of them, or every bank a banker or a
    /// chest opens.
    fn read_banks(&mut self, cx: &mut Cx<Packet>, v: Option<V>) -> Result<u32, String> {
        let (world, walk) = (&self.realm.map, &*self.realm.walk);
        let kimchi = self.realm.defs.kimchi;
        let one = |cx: &mut Cx<Packet>, x: &V| -> Result<u32, String> {
            cx.charge(LOADOUT_BANK);
            let (Some(Value::Num(bx)), Some(Value::Num(by))) = (cx.vals().field(x, "x"), cx.vals().field(x, "y"))
            else {
                return Err("a bank is one of Bank's".to_owned());
            };
            let at = (bx as u32, by as u32);
            match world.banks.iter().take(MOST_BANKS).position(|&t| t == at) {
                Some(k) if world.openers[k].staff.is_empty() && world.openers[k].chest.is_none() => {
                    Err(format!("the bank at ({bx}, {by}) has no banker"))
                }
                Some(k) => Ok(1 << k),
                // One of the library's banks Kimchi alone has (`KimchiBanks`), reached other than by its name, which
                // the compiler refuses on Radium.
                None if !kimchi && walk.kimchi_only_bank(at.0, at.1) => {
                    Err(format!("the bank at ({bx}, {by}) exists only on Kimchi; check bot.realm first"))
                }
                None => Err(format!("no bank stands at ({bx}, {by})")),
            }
        };
        let banks = match v {
            None | Some(Value::Undef) => self.any_bank(),
            Some(b) => match cx.len(&b) {
                Some(k) => {
                    let mut set = 0;
                    for j in 0..k {
                        let x = cx.item(&b, j);
                        set |= one(cx, &x)?;
                    }
                    set
                }
                None => one(cx, &b)?,
            },
        };
        if banks == 0 {
            return Err("no bank to go to".to_owned());
        }
        Ok(banks)
    }

    fn read_loadout(&mut self, cx: &mut Cx<Packet>, v: &V) -> Result<Loadout, String> {
        let items = cx.vals().field(v, "items").ok_or("its items are a list of bands")?;
        let n = cx.len(&items).ok_or("its items are a list of bands")?;
        let mut bands = Vec::with_capacity(n);
        // Each item named, with its band's number (the fill's past the bands').
        let mut named: Vec<(u16, usize)> = Vec::new();
        for i in 0..n {
            cx.charge(LOADOUT_BAND);
            let b = cx.item(&items, i);
            let item = cx.vals().field(&b, "item").ok_or_else(|| format!("band {} names no item", i + 1))?;
            let mut ids = Vec::new();
            match cx.len(&item) {
                Some(k) => {
                    for j in 0..k {
                        let r = cx.item(&item, j);
                        ids.push(self.item_ref(cx, &r)?);
                    }
                }
                None => ids.push(self.item_ref(cx, &item)?),
            }
            let Some(&first) = ids.first() else { return Err(format!("band {} names no item", i + 1)) };
            let defs = &self.realm.defs;
            let name = || defs.name(ITEM, first as i32);
            let min = whole(cx, cx.vals().field(&b, "min"), || format!("{}'s min", name()))?;
            let target = whole(cx, cx.vals().field(&b, "target"), || format!("{}'s target", name()))?;
            let max = whole(cx, cx.vals().field(&b, "max"), || format!("{}'s max", name()))?;
            if min.is_none() && target.is_none() && max.is_none() {
                return Err(format!("{}'s band has no min, target or max", name()));
            }
            let (lo, hi) = (min.unwrap_or(0), max.unwrap_or(u32::MAX));
            if lo > hi || target.is_some_and(|t| t < lo || t > hi) {
                return Err(format!("{}'s band is not min ≤ target ≤ max", name()));
            }
            named.extend(ids.iter().map(|&id| (id, i)));
            let equip = matches!(cx.vals().field(&b, "equip"), Some(Value::Bool(true)));
            bands.push(Band { ids, min, target, max, equip });
        }
        let fill = match cx.vals().field(v, "fill") {
            None | Some(Value::Undef) => None,
            Some(f) => {
                let item = cx.vals().field(&f, "item").ok_or("the fill names no item")?;
                if cx.len(&item).is_some() {
                    return Err("the fill is one item, not a list".to_owned());
                }
                let id = self.item_ref(cx, &item)?;
                named.push((id, n));
                let min = whole(cx, cx.vals().field(&f, "min"), || "the fill's min".to_owned())?;
                Some(Fill { id, min, equip: matches!(cx.vals().field(&f, "equip"), Some(Value::Bool(true))) })
            }
        };
        let banks = self.read_banks(cx, cx.vals().field(v, "bank"))?;
        named.sort_unstable();
        if let Some(w) = named.windows(2).find(|w| w[0].0 == w[1].0) {
            let item = self.realm.defs.name(ITEM, w[0].0 as i32);
            return Err(if w[0].1 == w[1].1 {
                format!("{item} is named twice in its band")
            } else if w[1].1 == n {
                format!("{item} is in a band and the fill")
            } else {
                format!("{item} is in two bands")
            });
        }
        let mut named: Vec<u16> = named.into_iter().map(|e| e.0).collect();
        named.dedup();
        let when_full = !matches!(cx.vals().field(v, "bankWhenFull"), Some(Value::Bool(false)));
        Ok(Loadout { bands, fill, banks, when_full, named })
    }

    /// The first band or fill to wear that is carried and not worn: its slot.
    fn to_wear(&self, l: &Loadout, c: &Counts) -> Option<u8> {
        let v = self.view;
        let worn = l.bands.iter().filter(|b| b.equip).map(|b| &b.ids[..]);
        let fill = l.fill.iter().filter(|f| f.equip).map(|f| std::slice::from_ref(&f.id));
        for ids in worn.chain(fill) {
            if c.wearing_any(ids) {
                continue;
            }
            if let Some(&id) = ids.iter().find(|&&id| c.unworn(id) > 0) {
                return v.inventory.iter().position(|i| i.id == id && i.bits & ITEM_WORN == 0).map(|k| k as u8);
            }
        }
        None
    }

    fn wear(&mut self, cx: &mut Cx<Packet>, slot: u8) -> Made<Packet> {
        let id = self.view.inventory[slot as usize].id;
        let name = self.realm.defs.name(ITEM, id as i32).to_owned();
        self.made(cx, Packet::Equip { slot }, |s| s.push_str(&name))
    }

    pub(super) fn ensure_loadout(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> Made<Packet> {
        let Some(v) = a.first() else { return Made::Fault(cx.text("bot.ensureLoadout takes a loadout")) };
        let l = match self.read_loadout(cx, v) {
            Ok(l) => l,
            Err(why) => return Made::Fault(cx.text(&format!("bot.ensureLoadout: {why}."))),
        };
        let view = self.view;
        cx.charge(LOADOUT_ITEM * (view.inventory.len() + view.worn.len()) as u32);
        let mut c = Counts::of(view);
        // The bank as seen is read where it decides: open, or a min broken.
        let short = |c: &Counts, ids: &[u16], min: Option<u32>| min.is_some_and(|m| c.held(ids) < m);
        if view.flags & FLAG_BANK != 0
            || view.bank_seen
                && (l.bands.iter().any(|b| short(&c, &b.ids, b.min))
                    || l.fill.is_some_and(|f| short(&c, &[f.id], f.min)))
        {
            cx.charge(LOADOUT_ITEM * view.bank.len() as u32);
            c.banked = tally(view.bank.clone());
        }
        if view.flags & FLAG_BANK != 0 {
            return self.settle(cx, &l, &c);
        }
        if let Some(slot) = self.to_wear(&l, &c) {
            return self.wear(cx, slot);
        }
        // A min broken goes to the bank unless the bank, as last seen open, has none of its items.
        let mut lacking = None;
        let mut go = false;
        let fill = l.fill.as_ref().map(|f| (std::slice::from_ref(&f.id), f.min));
        for (ids, min) in l.bands.iter().map(|b| (&b.ids[..], b.min)).chain(fill) {
            if short(&c, ids, min) {
                if !view.bank_seen || ids.iter().any(|&id| c.banked_of(id) > 0) {
                    go = true;
                } else if lacking.is_none() {
                    lacking = ids.first().copied();
                }
            }
        }
        // A max broken goes when some of it is carried unworn, or worn in an equipment tab, which the bank takes.
        let tab = self.realm.place.rules.equipment_tab;
        go =
            go || l.bands.iter().any(|b| {
                b.max.is_some_and(|m| c.held(&b.ids) > m)
                    && b.ids.iter().any(|&id| c.unworn(id) > 0 || tab && view.worn.iter().any(|w| w.id == id))
            }) || l.when_full
                && view.inventory.len() >= INV
                && view.inventory.iter().any(|i| i.bits & ITEM_WORN == 0 && !l.names(i.id));
        // A trip the bank as last seen would settle nothing of is not made: a full pack takes nothing from it.
        if go && view.bank_seen {
            if c.banked.is_empty() {
                cx.charge(LOADOUT_ITEM * view.bank.len() as u32);
                c.banked = tally(view.bank.clone());
            }
            let (sends, short) = self.plan(&l, &c);
            if sends.is_empty() {
                go = false;
                if let Some(id) = short {
                    return self.short_of(cx, id);
                }
            }
        }
        if go {
            return self.bank_trip(cx, l.banks);
        }
        match lacking {
            Some(id) => Made::Warn(cx.text(&format!("No {} held or banked", self.realm.defs.name(ITEM, id as i32)))),
            None => Made::Done,
        }
    }

    pub(super) fn open_bank(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> Made<Packet> {
        let banks = match self.read_banks(cx, a.first().cloned()) {
            Ok(b) => b,
            Err(why) => return Made::Fault(cx.text(&format!("bot.openBank: {why}."))),
        };
        if self.view.flags & FLAG_BANK != 0 {
            return Made::Done;
        }
        self.bank_trip(cx, banks)
    }

    /// On the way to the bank, and into it: inside one of `banks`, it opens there (`open_here`); elsewhere the route to
    /// them a step (`trip_step`), whose walk near a bank is the walker's bank tables' (`walk::bank_tiles`); and the
    /// banker's menu answered (`trip_talk`).
    fn bank_trip(&mut self, cx: &mut Cx<Packet>, banks: u32) -> Made<Packet> {
        let realm = self.realm;
        if let Some(m) = self.trip_talk(cx, |d| d.bank.as_ref(), None, &realm.defs.bank_answers) {
            return m;
        }
        let (view, walk) = (self.view, &*self.realm.walk);
        self.note(bit(part::TILE));
        if let Some(b) = walk.bank_at(view.x as u32, view.y as u32).filter(|&b| b < MOST_BANKS && banks >> b & 1 != 0)
        {
            return self.open_here(cx, b);
        }
        self.trip_step(cx, banks_goal(banks), "a bank").unwrap_or_else(|| self.idle(cx, "on the way"))
    }

    /// Opens bank `b` from inside it: its chest's command (ShantayPassNpcs.java:448-488); or the nearest of its kind of
    /// banker standing inside a bank, as one outside does not open it (Bankers.java:73-77), by its `Bank` command where
    /// the realm takes it (Bankers.java:158-174, `right_click_bank`), else talked to, its menu answered with the options
    /// Bankers opens the bank by on the realm (`NpcDef::bank`, gamedata/openers.json; `trip_talk`).
    fn open_here(&mut self, cx: &mut Cx<Packet>, b: usize) -> Made<Packet> {
        let (view, world, walk) = (self.view, &self.realm.map, &*self.realm.walk);
        // A deposit takes an item's last slots first (Bank.java:548, :639): on a world that wears in the pack,
        // an item worn is worn from its first slot, so that the deposit of the rest leaves it out.
        if !self.realm.place.rules.equipment_tab {
            for (k, w) in view.inventory.iter().enumerate() {
                if w.bits & ITEM_WORN == 0 {
                    continue;
                }
                if let Some(first) = view.inventory[..k].iter().position(|i| i.id == w.id && i.bits & ITEM_WORN == 0) {
                    return self.wear(cx, first as u8);
                }
            }
        }
        let opener = &world.openers[b];
        if let Some((x, y)) = opener.chest {
            return self
                .trip_made(cx, Packet::Scenery { x: x as u16, y: y as u16, op: 1 }, |s| s.push_str("the bank chest"));
        }
        self.note(bit(part::NPCS));
        cx.charge(VIEW_ITEM * view.npcs.len() as u32);
        let best = view
            .npcs
            .iter()
            .filter(|n| {
                opener.staff.iter().any(|&(_, id)| n.id as u32 == id) && walk.in_bank_area(n.x as u32, n.y as u32)
            })
            .min_by_key(|n| (chebyshev(n.x, n.y, view.x, view.y), n.index))
            .map(|n| (n.index, n.id as i32));
        let Some((npc, id)) = best else { return self.idle(cx, "no banker in view") };
        let name = self.realm.defs.name(NPC, id).to_owned();
        let packet = if self.realm.place.rules.right_click_bank {
            Packet::NpcCommand { npc, op: 1 }
        } else if self.realm.defs.npcs[id as usize].bank.is_some() {
            Packet::Talk { npc }
        } else {
            return Made::Warn(cx.text(&format!("{name} opens no bank")));
        };
        self.trip_made(cx, packet, |s| s.push_str(&name))
    }

    /// Settles a band's `ids` to `goal`: deposits past it, the last of the list first and never one worn, or
    /// withdrawals up to it in the list's order, as the room `free` takes; a worn band's first from Kimchi's bank to
    /// the equipment tab, one a tick. Whether it falls short.
    #[allow(clippy::too_many_arguments)]
    fn settle_band(
        &self,
        c: &Counts,
        ids: &[u16],
        goal: u32,
        equip: bool,
        sends: &mut Vec<(Packet, u32, u16)>,
        free: &mut i64,
        wore: &mut bool,
    ) -> bool {
        let defs = &self.realm.defs;
        let held = c.held(ids);
        if held > goal {
            let mut extra = held - goal;
            for &id in ids.iter().rev() {
                let n = extra.min(c.unworn(id));
                if n > 0 {
                    sends.push((Packet::Deposit { item: id, amount: n }, n, id));
                    extra -= n;
                    if !defs.items[id as usize].stackable {
                        *free += n as i64;
                    }
                }
            }
            // The equipment tab's item goes to the bank whole, through a plugin as wearing does: one a tick
            // (ItemUnequip.java:63-89, Equipment.java:233-255).
            if extra > 0 && self.realm.place.rules.equipment_tab && !*wore {
                let worn =
                    ids.iter().rev().find_map(|&id| self.view.worn.iter().find(|w| w.id == id && w.amount <= extra));
                if let Some(w) = worn {
                    sends.push((Packet::DepositWorn { slot: Some(w.slot) }, w.amount, w.id));
                    *wore = true;
                }
            }
            return false;
        }
        let mut need = goal - held;
        let mut from = None;
        if need > 0
            && equip
            && self.realm.place.rules.equipment_tab
            && !*wore
            && !c.wearing_any(ids)
            && let Some(&id) = ids.iter().find(|&&id| c.banked_of(id) > 0)
        {
            sends.push((Packet::EquipFromBank { item: id }, 1, id));
            need -= 1;
            *wore = true;
            from = Some(id);
        }
        for &id in ids {
            if need == 0 {
                break;
            }
            let banked = c.banked_of(id) - u32::from(from == Some(id));
            let mut n = need.min(banked);
            if defs.items[id as usize].stackable {
                if c.held(&[id]) == 0 && n > 0 {
                    if *free <= 0 {
                        n = 0;
                    } else {
                        *free -= 1;
                    }
                }
            } else {
                n = n.min((*free).max(0) as u32);
                *free -= n as i64;
            }
            if n > 0 {
                sends.push((Packet::Withdraw { item: id, amount: n }, n, id));
                need -= n;
            }
        }
        need > 0
    }

    /// At the open bank: the deposits and withdrawals that settle the loadout, as many as a tick sends; once none is
    /// left, what is to be worn is worn, and the loadout is done.
    fn settle(&mut self, cx: &mut Cx<Packet>, l: &Loadout, c: &Counts) -> Made<Packet> {
        let (sends, short) = self.plan(l, c);
        if !sends.is_empty() {
            let mut out = Vec::with_capacity(sends.len().min(MAX_COMMANDS));
            for (p, n, id) in sends.into_iter().take(MAX_COMMANDS) {
                let name = self.realm.defs.name(ITEM, id as i32);
                let why = match p {
                    Packet::EquipFromBank { .. } | Packet::DepositWorn { .. } => name.to_owned(),
                    _ => format!("{n} {name}"),
                };
                self.trip_packet(cx, &mut out, p, why);
            }
            return Made::Packets(out);
        }
        if let Some(slot) = self.to_wear(l, c) {
            return self.wear(cx, slot);
        }
        match short {
            Some(id) => self.short_of(cx, id),
            None => Made::Done,
        }
    }

    fn short_of(&self, cx: &mut Cx<Packet>, id: u16) -> Made<Packet> {
        Made::Warn(cx.text(&format!("Short of {}", self.realm.defs.name(ITEM, id as i32))))
    }

    /// What the bank `c.banked` holds settles of the loadout from the pack as it is: the deposits and withdrawals, and
    /// the first band or fill it leaves short.
    fn plan(&self, l: &Loadout, c: &Counts) -> (Vec<(Packet, u32, u16)>, Option<u16>) {
        let view = self.view;
        let mut free = (INV - view.inventory.len().min(INV)) as i64;
        let mut sends: Vec<(Packet, u32, u16)> = Vec::new();
        let mut seen: Vec<u16> = Vec::new();
        for i in &view.inventory {
            if seen.contains(&i.id) || l.names(i.id) {
                continue;
            }
            seen.push(i.id);
            let n = c.unworn(i.id);
            if n > 0 {
                sends.push((Packet::Deposit { item: i.id, amount: n }, n, i.id));
                free += if self.realm.defs.items[i.id as usize].stackable { 1 } else { n as i64 };
            }
        }
        let mut short: Option<u16> = None;
        let mut wore = false;
        for b in &l.bands {
            let held = c.held(&b.ids);
            let goal = b.target.or(if b.min.is_some_and(|m| held < m) {
                b.min
            } else if b.max.is_some_and(|m| held > m) {
                b.max
            } else {
                None
            });
            if let Some(goal) = goal
                && self.settle_band(c, &b.ids, goal, b.equip, &mut sends, &mut free, &mut wore)
                && short.is_none()
            {
                short = b.ids.first().copied();
            }
        }
        if let Some(f) = l.fill {
            let held = c.held(&[f.id]);
            let banked = c.banked_of(f.id);
            let room = if self.realm.defs.items[f.id as usize].stackable {
                if held > 0 || free > 0 { banked } else { 0 }
            } else {
                (free.max(0) as u32).min(banked)
            };
            self.settle_band(c, &[f.id], held + room, f.equip, &mut sends, &mut free, &mut wore);
            if f.min.is_some_and(|m| held + room < m) && short.is_none() {
                short = Some(f.id);
            }
        }
        (sends, short)
    }
}
