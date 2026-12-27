//! The words a call into the walker's module carries its data in, and its answers back: u32s, little-endian in the
//! module's memory. One codec, which the module's exports and the host that runs it both use.

use crate::cross::{Act as CrossAct, Item, Note, Why};
use crate::act::GroundAct;
use crate::engage::Rule;
use crate::live::{Blocking, NpcFact, Npcs};
use crate::step::{Act, Click, Commands, Doors, Engage, MobReach, Out, ReachedMob, Target};

/// Words that did not read: where, and what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bad(pub usize, pub &'static str);

/// Reads words in order.
pub struct Words<'a> {
    w: &'a [u32],
    at: usize,
}

impl<'a> Words<'a> {
    pub fn new(w: &'a [u32]) -> Words<'a> {
        Words { w, at: 0 }
    }

    pub fn u32(&mut self) -> Result<u32, Bad> {
        let v = *self.w.get(self.at).ok_or(Bad(self.at, "too few words"))?;
        self.at += 1;
        Ok(v)
    }

    pub fn u16(&mut self) -> Result<u16, Bad> {
        let at = self.at;
        u16::try_from(self.u32()?).map_err(|_| Bad(at, "past a u16"))
    }

    pub fn u8(&mut self) -> Result<u8, Bad> {
        let at = self.at;
        u8::try_from(self.u32()?).map_err(|_| Bad(at, "past a u8"))
    }

    pub fn bool(&mut self) -> Result<bool, Bad> {
        let at = self.at;
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Bad(at, "not a bool")),
        }
    }

    pub fn u64(&mut self) -> Result<u64, Bad> {
        let lo = self.u32()? as u64;
        Ok(lo | (self.u32()? as u64) << 32)
    }

    pub fn slice(&mut self, n: usize) -> Result<&'a [u32], Bad> {
        let s = self.w.get(self.at..self.at + n).ok_or(Bad(self.at, "too few words"))?;
        self.at += n;
        Ok(s)
    }

    pub fn at(&self) -> usize {
        self.at
    }

    pub fn done(&self) -> bool {
        self.at == self.w.len()
    }
}

pub fn put_u64(out: &mut Vec<u32>, v: u64) {
    out.push(v as u32);
    out.push((v >> 32) as u32);
}

fn put_item(out: &mut Vec<u32>, i: Item) {
    match i {
        Item::Slot(k) => out.extend([0, k as u32]),
        Item::Worn(k) => out.extend([1, k as u32]),
    }
}

fn item(r: &mut Words) -> Result<Item, Bad> {
    let at = r.at();
    match r.u32()? {
        0 => Ok(Item::Slot(r.u8()?)),
        1 => Ok(Item::Worn(r.u8()?)),
        _ => Err(Bad(at, "an item's kind")),
    }
}

/// A crossing's act: its kind, then its fields in order.
pub fn put_cross(out: &mut Vec<u32>, a: CrossAct) {
    match a {
        CrossAct::Wall { x, y, dir, second } => out.extend([0, x as u32, y as u32, dir as u32, second as u32]),
        CrossAct::Scenery { x, y, second } => out.extend([1, x as u32, y as u32, second as u32]),
        CrossAct::UseOnWall { item: i, x, y, dir } => {
            out.push(2);
            put_item(out, i);
            out.extend([x as u32, y as u32, dir as u32]);
        }
        CrossAct::UseOnScenery { item: i, x, y } => {
            out.push(3);
            put_item(out, i);
            out.extend([x as u32, y as u32]);
        }
        CrossAct::UseOnNpc { item: i, npc } => {
            out.push(4);
            put_item(out, i);
            out.push(npc as u32);
        }
        CrossAct::NpcCommand { npc, second } => out.extend([5, npc as u32, second as u32]),
        CrossAct::Talk { npc } => out.extend([6, npc as u32]),
        CrossAct::CastOnSelf { spell } => out.extend([7, spell as u32]),
        CrossAct::CastOnScenery { spell, x, y } => out.extend([8, spell as u32, x as u32, y as u32]),
        CrossAct::ItemCommand { item: i } => {
            out.push(9);
            put_item(out, i);
        }
        CrossAct::Answer { option } => out.extend([10, option as u32]),
        CrossAct::Wear { slot } => out.extend([11, slot as u32]),
        CrossAct::Unwear { item: i } => {
            out.push(12);
            put_item(out, i);
        }
        CrossAct::Buy { id, count } => out.extend([13, id as u32, count as u32]),
        CrossAct::UseOnItem { item: i, on } => {
            out.push(14);
            put_item(out, i);
            put_item(out, on);
        }
    }
}

pub fn cross(r: &mut Words) -> Result<CrossAct, Bad> {
    let at = r.at();
    Ok(match r.u32()? {
        0 => CrossAct::Wall { x: r.u16()?, y: r.u16()?, dir: r.u8()?, second: r.bool()? },
        1 => CrossAct::Scenery { x: r.u16()?, y: r.u16()?, second: r.bool()? },
        2 => CrossAct::UseOnWall { item: item(r)?, x: r.u16()?, y: r.u16()?, dir: r.u8()? },
        3 => CrossAct::UseOnScenery { item: item(r)?, x: r.u16()?, y: r.u16()? },
        4 => CrossAct::UseOnNpc { item: item(r)?, npc: r.u16()? },
        5 => CrossAct::NpcCommand { npc: r.u16()?, second: r.bool()? },
        6 => CrossAct::Talk { npc: r.u16()? },
        7 => CrossAct::CastOnSelf { spell: r.u16()? },
        8 => CrossAct::CastOnScenery { spell: r.u16()?, x: r.u16()?, y: r.u16()? },
        9 => CrossAct::ItemCommand { item: item(r)? },
        10 => CrossAct::Answer { option: r.u8()? },
        11 => CrossAct::Wear { slot: r.u8()? },
        12 => CrossAct::Unwear { item: item(r)? },
        13 => CrossAct::Buy { id: r.u16()?, count: r.u16()? },
        14 => CrossAct::UseOnItem { item: item(r)?, on: item(r)? },
        _ => return Err(Bad(at, "a crossing act's kind")),
    })
}

const WHYS: [Why; 6] = [Why::NoItem, Why::Unreachable, Why::Worn, Why::Refused, Why::Unanswered, Why::Unfinished];
const NOTES: [Note; 11] = [
    Note::None,
    Note::PackFull,
    Note::Coins,
    Note::OutOfStock,
    Note::NotInView,
    Note::ShotRefused,
    Note::Stalled,
    Note::NoMove,
    Note::NoWay,
    Note::NoRune,
    Note::ClimbRefused,
];

/// A tick's commands: their count, each its kind and fields; then the walk's tiles, their count first.
pub fn put_commands(out: &mut Vec<u32>, c: &Commands) {
    out.push(c.outs.len() as u32);
    for o in &c.outs {
        match *o {
            Out::Walk => out.push(0),
            Out::Click(Click::Wall { x, y, dir }) => out.extend([1, 0, x as u32, y as u32, dir as u32]),
            Out::Click(Click::Scenery { x, y }) => out.extend([1, 1, x as u32, y as u32, 0]),
            Out::Fire => out.push(2),
            Out::Take { transport, landing } => out.extend([3, transport, landing]),
            Out::Cross(a) => {
                out.push(4);
                put_cross(out, a);
            }
            Out::Stuck { transport, why, note } => {
                let w = WHYS.iter().position(|&x| x == why).expect("a why") as u32;
                let n = NOTES.iter().position(|&x| x == note).expect("a note") as u32;
                out.extend([5, transport, w, n]);
            }
            Out::Bank { at } => out.extend([6, at]),
            Out::NpcBlocking { npc, id } => out.extend([7, npc as u32, id as u32]),
            Out::Wait => out.push(8),
            Out::Arrived => out.push(9),
            Out::NoRoute => out.push(10),
        }
    }
    out.push(c.tiles.len() as u32);
    out.extend_from_slice(&c.tiles);
}

pub fn commands(r: &mut Words, c: &mut Commands) -> Result<(), Bad> {
    c.clear();
    let n = r.u32()?;
    for _ in 0..n {
        let at = r.at();
        let o = match r.u32()? {
            0 => Out::Walk,
            1 => {
                let kind = r.u32()?;
                let (x, y, dir) = (r.u16()?, r.u16()?, r.u8()?);
                Out::Click(if kind == 0 { Click::Wall { x, y, dir } } else { Click::Scenery { x, y } })
            }
            2 => Out::Fire,
            3 => Out::Take { transport: r.u32()?, landing: r.u32()? },
            4 => Out::Cross(cross(r)?),
            5 => {
                let transport = r.u32()?;
                let why = *WHYS.get(r.u32()? as usize).ok_or(Bad(at, "a why"))?;
                let note = *NOTES.get(r.u32()? as usize).ok_or(Bad(at, "a note"))?;
                Out::Stuck { transport, why, note }
            }
            6 => Out::Bank { at: r.u32()? },
            7 => Out::NpcBlocking { npc: r.u16()?, id: r.u16()? },
            8 => Out::Wait,
            9 => Out::Arrived,
            10 => Out::NoRoute,
            _ => return Err(Bad(at, "a command's kind")),
        };
        c.outs.push(o);
    }
    let n = r.u32()? as usize;
    c.tiles.extend_from_slice(r.slice(n)?);
    Ok(())
}

fn put_rule(out: &mut Vec<u32>, rule: Rule) {
    match rule {
        Rule::Melee => out.extend([0, 0]),
        Rule::Range(r) => out.extend([1, r]),
        Rule::Trade(r) => out.extend([2, r]),
    }
}

fn rule(r: &mut Words) -> Result<Rule, Bad> {
    let at = r.at();
    Ok(match (r.u32()?, r.u32()?) {
        (0, _) => Rule::Melee,
        (1, k) => Rule::Range(k),
        (2, k) => Rule::Trade(k),
        _ => return Err(Bad(at, "a rule")),
    })
}

/// An action on a target: the target's kind and fields (5 words), the act's kind and fields (3), `breaks_off`.
pub fn put_engage(out: &mut Vec<u32>, e: &Engage) {
    match e.target {
        Target::Npc(i) => out.extend([0, i as u32, 0, 0, 0]),
        Target::Player(i) => out.extend([1, i as u32, 0, 0, 0]),
        Target::Scenery { x, y, id, dir } => out.extend([2, x as u32, y as u32, id as u32, dir as u32]),
        Target::Wall { x, y, id, dir } => out.extend([3, x as u32, y as u32, id as u32, dir as u32]),
        Target::Ground { x, y, id } => out.extend([4, x as u32, y as u32, id as u32, 0]),
    }
    match e.act {
        Act::Mob(r) => {
            out.push(0);
            put_rule(out, r);
        }
        Act::Cast => out.extend([1, 0, 0]),
        Act::Object => out.extend([2, 0, 0]),
        Act::CastOnScenery => out.extend([3, 0, 0]),
        Act::Ground(GroundAct::Take { widened }) => out.extend([4, 0, widened as u32]),
        Act::Ground(GroundAct::Use) => out.extend([4, 1, 0]),
        Act::Ground(GroundAct::Tinderbox) => out.extend([4, 2, 0]),
    }
    out.push(e.breaks_off as u32);
}

/// Words an action takes (`put_engage`).
pub const ENGAGE_WORDS: usize = 9;

pub fn engage(r: &mut Words) -> Result<Engage, Bad> {
    let at = r.at();
    let (kind, a, b, c, d) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
    let n16 = |v: u32| u16::try_from(v).map_err(|_| Bad(at, "a target's field"));
    let n8 = |v: u32| u8::try_from(v).map_err(|_| Bad(at, "a target's field"));
    let target = match kind {
        0 => Target::Npc(n16(a)?),
        1 => Target::Player(n16(a)?),
        2 => Target::Scenery { x: n16(a)?, y: n16(b)?, id: n16(c)?, dir: n8(d)? },
        3 => Target::Wall { x: n16(a)?, y: n16(b)?, id: n16(c)?, dir: n8(d)? },
        4 => Target::Ground { x: n16(a)?, y: n16(b)?, id: n16(c)? },
        _ => return Err(Bad(at, "a target's kind")),
    };
    let at = r.at();
    let act = match r.u32()? {
        0 => Act::Mob(rule(r)?),
        k => {
            let (x, y) = (r.u32()?, r.u32()?);
            match (k, x, y) {
                (1, ..) => Act::Cast,
                (2, ..) => Act::Object,
                (3, ..) => Act::CastOnScenery,
                (4, 0, w) => Act::Ground(GroundAct::Take { widened: w != 0 }),
                (4, 1, _) => Act::Ground(GroundAct::Use),
                (4, 2, _) => Act::Ground(GroundAct::Tinderbox),
                _ => return Err(Bad(at, "an act")),
            }
        }
    };
    Ok(Engage { target, act, breaks_off: r.bool()? })
}

/// A mob `reached_mobs` is asked of: x, y, then its reach: 0 for melee, else 1, the radius, `square`, `both`.
pub fn put_reached(out: &mut Vec<u32>, m: &ReachedMob) {
    out.extend([m.x as u32, m.y as u32]);
    match m.reach {
        MobReach::Melee => out.extend([0, 0, 0, 0]),
        MobReach::Line { radius, square, both } => out.extend([1, radius, square as u32, both as u32]),
    }
}

pub const REACHED_WORDS: usize = 6;

pub fn reached(r: &mut Words) -> Result<ReachedMob, Bad> {
    let (x, y) = (r.u16()?, r.u16()?);
    let at = r.at();
    let reach = match (r.u32()?, r.u32()?, r.bool()?, r.bool()?) {
        (0, ..) => MobReach::Melee,
        (1, radius, square, both) => MobReach::Line { radius, square, both },
        _ => return Err(Bad(at, "a reach")),
    };
    Ok(ReachedMob { x, y, reach })
}

/// A navigator as its host reads it after each call: its plans, its last step's price and plan work, whether a plan
/// waits, its bytes, what it lacks (0 for none, else 1 + the way), its crossing (0 for none, else 1, the transport,
/// the landing), the work its last call spent, then its held stretch: serial, place, the tile count and the tiles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavSeen {
    pub plans: u32,
    pub priced: u64,
    pub plan_work: u64,
    pub pending: bool,
    pub bytes: usize,
    pub lacking: Option<u32>,
    pub crossing: Option<(u32, u32)>,
    pub spent: u64,
    pub held_serial: u32,
    pub held_at: usize,
    pub held: Vec<u32>,
}

pub fn put_nav(out: &mut Vec<u32>, n: &NavSeen) {
    out.push(n.plans);
    put_u64(out, n.priced);
    put_u64(out, n.plan_work);
    out.push(n.pending as u32);
    put_u64(out, n.bytes as u64);
    match n.lacking {
        Some(t) => out.extend([1, t]),
        None => out.extend([0, 0]),
    }
    match n.crossing {
        Some((t, l)) => out.extend([1, t, l]),
        None => out.extend([0, 0, 0]),
    }
    put_u64(out, n.spent);
    out.extend([n.held_serial, n.held_at as u32, n.held.len() as u32]);
    out.extend_from_slice(&n.held);
}

pub fn nav(r: &mut Words, n: &mut NavSeen) -> Result<(), Bad> {
    n.plans = r.u32()?;
    n.priced = r.u64()?;
    n.plan_work = r.u64()?;
    n.pending = r.bool()?;
    n.bytes = r.u64()? as usize;
    let (has, t) = (r.bool()?, r.u32()?);
    n.lacking = has.then_some(t);
    let (has, t, l) = (r.bool()?, r.u32()?, r.u32()?);
    n.crossing = has.then_some((t, l));
    n.spent = r.u64()?;
    n.held_serial = r.u32()?;
    n.held_at = r.u32()? as usize;
    let k = r.u32()? as usize;
    n.held.clear();
    n.held.extend_from_slice(r.slice(k)?);
    Ok(())
}

/// The doors any player opens and the NPCs' facts (`Walk::rules`): the walls' count and ids, the gates' count and each
/// packed `id | width << 16 | height << 24`, the blocking mode, the reach, the facts' count and each 0 for an id of
/// none, else 1 with 2 for attackable, 4 for aggressive and the level at bit 16.
pub fn put_rules(out: &mut Vec<u32>, doors: &Doors, npcs: &Npcs) {
    out.push(doors.walls.len() as u32);
    out.extend(doors.walls.iter().map(|&w| w as u32));
    out.push(doors.gates.len() as u32);
    out.extend(doors.gates.iter().map(|&(id, w, h)| id as u32 | (w as u32) << 16 | (h as u32) << 24));
    out.extend([npcs.blocking.mode(), npcs.reach, npcs.facts().len() as u32]);
    out.extend(npcs.facts().iter().map(|f| {
        f.map_or(0, |f| 1 | (f.attackable as u32) << 1 | (f.aggressive as u32) << 2 | (f.level as u32) << 16)
    }));
}

pub fn rules(r: &mut Words) -> Result<(Doors, Npcs), Bad> {
    let n = r.u32()? as usize;
    let walls = (0..n).map(|_| r.u16()).collect::<Result<_, _>>()?;
    let n = r.u32()? as usize;
    let gates = r.slice(n)?.iter().map(|&g| (g as u16, (g >> 16) as u8, (g >> 24) as u8)).collect();
    let (mode, reach, n) = (r.u32()?, r.u32()?, r.u32()? as usize);
    let facts = r
        .slice(n)?
        .iter()
        .map(|&f| {
            (f & 1 != 0).then_some(NpcFact { attackable: f & 2 != 0, aggressive: f & 4 != 0, level: (f >> 16) as u16 })
        })
        .collect();
    let mut npcs = Npcs::new(facts, Blocking::of_mode(mode));
    npcs.reach = reach;
    Ok((Doors { walls, gates }, npcs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_reads_back_as_written() {
        let acts = [
            CrossAct::Wall { x: 1, y: 2, dir: 3, second: true },
            CrossAct::Scenery { x: 4, y: 5, second: false },
            CrossAct::UseOnWall { item: Item::Worn(2), x: 6, y: 7, dir: 1 },
            CrossAct::UseOnScenery { item: Item::Slot(9), x: 8, y: 9 },
            CrossAct::UseOnNpc { item: Item::Slot(0), npc: 300 },
            CrossAct::NpcCommand { npc: 12, second: true },
            CrossAct::Talk { npc: 13 },
            CrossAct::CastOnSelf { spell: 14 },
            CrossAct::CastOnScenery { spell: 15, x: 16, y: 17 },
            CrossAct::ItemCommand { item: Item::Worn(4) },
            CrossAct::Answer { option: 2 },
            CrossAct::Wear { slot: 29 },
            CrossAct::Unwear { item: Item::Worn(1) },
            CrossAct::Buy { id: 1000, count: 5 },
            CrossAct::UseOnItem { item: Item::Slot(1), on: Item::Slot(2) },
        ];
        let mut outs = vec![
            Out::Walk,
            Out::Click(Click::Wall { x: 1, y: 2, dir: 3 }),
            Out::Click(Click::Scenery { x: 4, y: 5 }),
            Out::Fire,
            Out::Take { transport: 7, landing: 9999 },
            Out::Bank { at: 12 },
            Out::NpcBlocking { npc: 5, id: 6 },
            Out::Wait,
            Out::Arrived,
            Out::NoRoute,
        ];
        outs.extend(acts.iter().map(|&a| Out::Cross(a)));
        for why in WHYS {
            for note in NOTES {
                outs.push(Out::Stuck { transport: 3, why, note });
            }
        }
        for o in outs {
            let c = Commands { outs: vec![o], tiles: vec![1, 2, 3] };
            let mut w = Vec::new();
            put_commands(&mut w, &c);
            let mut back = Commands::default();
            let mut r = Words::new(&w);
            commands(&mut r, &mut back).unwrap();
            assert!(r.done());
            assert_eq!(back, c);
        }
    }

    #[test]
    fn every_action_reads_back_as_written() {
        let targets = [
            Target::Npc(4),
            Target::Player(5),
            Target::Scenery { x: 1, y: 2, id: 3, dir: 4 },
            Target::Wall { x: 5, y: 6, id: 7, dir: 2 },
            Target::Ground { x: 8, y: 9, id: 10 },
        ];
        let acts = [
            Act::Mob(Rule::Melee),
            Act::Mob(Rule::Range(5)),
            Act::Mob(Rule::Trade(4)),
            Act::Cast,
            Act::Object,
            Act::CastOnScenery,
            Act::Ground(GroundAct::Take { widened: true }),
            Act::Ground(GroundAct::Take { widened: false }),
            Act::Ground(GroundAct::Use),
            Act::Ground(GroundAct::Tinderbox),
        ];
        for target in targets {
            for act in acts {
                for breaks_off in [false, true] {
                    let e = Engage { target, act, breaks_off };
                    let mut w = Vec::new();
                    put_engage(&mut w, &e);
                    assert_eq!(w.len(), ENGAGE_WORDS);
                    assert_eq!(engage(&mut Words::new(&w)).unwrap(), e);
                }
            }
        }
        for reach in [MobReach::Melee, MobReach::Line { radius: 5, square: true, both: false }] {
            let m = ReachedMob { x: 3, y: 4, reach };
            let mut w = Vec::new();
            put_reached(&mut w, &m);
            assert_eq!(w.len(), REACHED_WORDS);
            assert_eq!(reached(&mut Words::new(&w)).unwrap(), m);
        }
        let n = NavSeen {
            plans: 3,
            priced: 8000,
            plan_work: 1 << 40,
            pending: true,
            bytes: 999,
            lacking: Some(4),
            crossing: Some((5, 6)),
            spent: 77,
            held_serial: 9,
            held_at: 2,
            held: vec![10, 11, 12],
        };
        let mut w = Vec::new();
        put_nav(&mut w, &n);
        let mut back = NavSeen::default();
        nav(&mut Words::new(&w), &mut back).unwrap();
        assert_eq!(back, n);
        let doors = Doors { walls: vec![2, 3], gates: vec![(60, 2, 1)] };
        let fact = NpcFact { attackable: true, aggressive: false, level: 300 };
        let mut npcs = Npcs::new(vec![None, Some(fact)], Blocking::Attackable);
        npcs.reach = 9;
        let mut w = Vec::new();
        put_rules(&mut w, &doors, &npcs);
        let (d, n) = rules(&mut Words::new(&w)).unwrap();
        assert_eq!((d.walls, d.gates), (doors.walls, doors.gates));
        assert_eq!((n.facts(), n.blocking, n.reach), (npcs.facts(), npcs.blocking, npcs.reach));
    }
}
