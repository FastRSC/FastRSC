//! A realm's walker inputs written as the bake writes them (`Input::parse` reads them back).

use crate::{
    Action, Bad, Cursor, Engage, Fact, Input, Item, Items, Opener, Refusal, Stand, Target, Transport, read_banks_and_rest,
    read_facts, read_transports,
};

struct Out(Vec<u8>);

impl Out {
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.i32(i32::try_from(v).expect("a count or place past an i32"));
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn bool(&mut self, v: bool) {
        self.0.push(v as u8);
    }
    fn len8(&mut self, n: usize) {
        self.u8(u8::try_from(n).expect("past a byte's count"));
    }
    fn str(&mut self, s: &str) {
        self.0.extend_from_slice(&u16::try_from(s.len()).expect("a string past 64 KiB").to_be_bytes());
        self.0.extend_from_slice(s.as_bytes());
    }
    fn ids(&mut self, ids: &[u32]) {
        for &i in ids {
            self.u32(i);
        }
    }
}

impl Input {
    /// The file's bytes: `RSCWALKA`, then the fields in `parse`'s order.
    pub fn write(&self) -> Vec<u8> {
        let mut o = Out(b"RSCWALKA".to_vec());
        for v in [self.width, self.height, self.floor_height, self.traits] {
            o.u32(v);
        }
        for b in [&self.steps, &self.reach, &self.mask, &self.loc_mask] {
            o.0.extend_from_slice(b);
        }
        o.u32(self.scenery.len() as u32);
        for s in &self.scenery {
            o.0.extend_from_slice(&[s.width, s.height, s.kind]);
        }
        o.u32(self.boundaries.len() as u32);
        o.0.extend_from_slice(&self.boundaries);
        write_facts(&mut o, &self.facts);
        o.u32(self.regions.len() as u32);
        for r in &self.regions {
            o.0.extend_from_slice(r);
        }
        o.u32(self.consumables.len() as u32);
        for k in &self.consumables {
            o.i32(k.id);
            if let Some(c) = &k.charge {
                o.u32(c.item);
                o.str(&c.uses_key);
                o.u32(c.per_item);
            }
        }
        write_transports(&mut o, &self.transports);
        write_banks_and_rest(&mut o, &self.banks, &self.openers, &self.refusals, &self.items);
        o.u32(self.ladder.len() as u32);
        o.ids(&self.ladder);
        o.u32(self.danger.len() as u32);
        for d in &self.danger {
            o.ids(&[d.x0, d.y0]);
            for k in 0..d.base.len() {
                o.u8(d.base[k]);
                o.0.extend_from_slice(&d.ceiling[k].to_be_bytes());
                o.0.extend_from_slice(&d.exposure[k].to_be_bytes());
            }
        }
        o.0
    }
}

fn write_facts(o: &mut Out, facts: &[Fact]) {
    o.u32(facts.len() as u32);
    for f in facts {
        o.u8(f.kind);
        o.str(&f.kind_name);
        o.i32(f.item);
        o.i32(f.skill);
        o.i32(f.threshold);
        o.str(&f.cache_key);
        o.bool(f.probe[0]);
        o.bool(f.probe[1]);
        o.bool(f.refuses_notes);
    }
}

fn write_transports(o: &mut Out, transports: &[Transport]) {
    o.u32(transports.len() as u32);
    for t in transports {
        o.str(&t.name);
        o.str(&t.kind);
        o.u32(t.cost);
        o.u32(t.price);
        o.u32(t.gate.len() as u32);
        for &g in &t.gate {
            o.i32(g);
        }
        o.bool(t.probe[0]);
        o.bool(t.probe[1]);
        o.len8(t.fares.len());
        for f in &t.fares {
            o.u32(f.when.len() as u32);
            for &w in &f.when {
                o.i32(w);
            }
            o.i32(f.id);
            o.u32(f.count);
        }
        for v in t.boundary.iter().chain(&t.scenery) {
            o.i32(*v);
        }
        o.i32(t.region.map_or(-1, |r| r as i32));
        let (lx, ly) = if t.region.is_some() { (t.landing.0 as i32, t.landing.1 as i32) } else { (-1, -1) };
        o.i32(lx);
        o.i32(ly);
        o.u32(t.entries.len() as u32);
        for e in &t.entries {
            o.ids(&[e.x, e.y, e.lx, e.ly]);
        }
        engage(o, &t.engage);
        o.len8(t.worn_apart.len());
        for &(a, b) in &t.worn_apart {
            o.i32(a as i32);
            o.i32(b as i32);
        }
    }
}

fn write_banks_and_rest(o: &mut Out, banks: &[(u32, u32)], openers: &[Opener], refusals: &[Refusal], items: &Items) {
    o.u32(banks.len() as u32);
    for (b, op) in banks.iter().zip(openers) {
        o.ids(&[b.0, b.1]);
        match op.chest {
            Some((x, y)) => o.ids(&[x, y]),
            None => {
                o.i32(-1);
                o.i32(-1);
            }
        }
        o.len8(op.staff.len());
        for &(i, id) in &op.staff {
            o.ids(&[i, id]);
        }
    }
    o.u32(refusals.len() as u32);
    for r in refusals {
        o.str(&r.kind_name);
        o.u32(r.banned.len() as u32);
        o.ids(&r.banned);
        o.u32(r.noted.len() as u32);
        o.ids(&r.noted);
    }
    o.u32(items.knife);
    o.u32(items.melee_weapons.len() as u32);
    o.ids(&items.melee_weapons);
    o.u32(items.meals.len() as u32);
    o.ids(&items.meals);
}

/// What of a realm's inputs a host reads beside its walker: the facts its gates read, the transports, the banks and
/// what opens each, the gear the gates refuse and the items they read, each section as the file has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sections {
    pub facts: Vec<Fact>,
    pub transports: Vec<Transport>,
    pub banks: Vec<(u32, u32)>,
    pub openers: Vec<Opener>,
    pub refusals: Vec<Refusal>,
    pub items: Items,
}

impl Sections {
    pub fn write(&self) -> Vec<u8> {
        let mut o = Out(Vec::new());
        write_facts(&mut o, &self.facts);
        write_transports(&mut o, &self.transports);
        write_banks_and_rest(&mut o, &self.banks, &self.openers, &self.refusals, &self.items);
        o.0
    }

    /// `write`'s bytes read back, its transports' places and fares taken as they are.
    pub fn parse(b: &[u8]) -> Result<Sections, Bad> {
        let mut c = Cursor { b, at: 0 };
        let facts = read_facts(&mut c)?;
        let transports = read_transports(&mut c, u32::MAX, u32::MAX, usize::MAX, None)?;
        let (banks, openers, refusals, items) = read_banks_and_rest(&mut c)?;
        if c.at != b.len() {
            return Err(Bad(format!("{} bytes past the sections", b.len() - c.at)));
        }
        Ok(Sections { facts, transports, banks, openers, refusals, items })
    }
}

fn engage(o: &mut Out, e: &Engage) {
    let s = match e {
        Engage::Own => return o.u8(0),
        Engage::Bespoke(name) => {
            o.u8(1);
            return o.str(name);
        }
        Engage::Declared(s) => s,
    };
    o.u8(2);
    match &s.target {
        Target::Scenery { id, x, y, also } => {
            o.u8(0);
            o.ids(&[*id, *x, *y]);
            o.len8(also.len());
            o.ids(also);
        }
        Target::Boundary { id, x, y, dir } => {
            o.u8(1);
            o.ids(&[*id, *x, *y]);
            o.i32(*dir);
        }
        Target::Npcs { spawns, ids } => {
            o.u8(2);
            o.len8(spawns.len());
            o.ids(spawns);
            o.len8(ids.len());
            o.ids(ids);
        }
        Target::Own => o.u8(3),
    }
    let item = |o: &mut Out, i: Item| match i {
        Item::BestCutter => o.i32(-1),
        Item::Fixed(v) => o.u32(v),
    };
    match s.action {
        Action::Interact(c) => o.0.extend_from_slice(&[0, c]),
        Action::NpcCommand(c) => o.0.extend_from_slice(&[1, c]),
        Action::UseItem(i) => {
            o.u8(2);
            item(o, i);
        }
        Action::ItemCommand(i) => {
            o.u8(3);
            item(o, i);
        }
        Action::Cast(spell) => {
            o.u8(4);
            o.u32(spell);
        }
    }
    o.u8(match s.stand {
        Stand::OnEntry => 0,
        Stand::InReach => 1,
        Stand::InView => 2,
    });
    o.bool(s.awaits);
    o.bool(s.sequenced);
    o.len8(s.dialog.len());
    for menu in &s.dialog {
        o.len8(menu.len());
        for k in menu {
            o.str(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// Every kind of field, written, read back and written again to the same bytes.
    #[test]
    fn an_input_reads_back_as_written() {
        let (w, h) = (64u32, 128u32);
        let tiles = (w * h) as usize;
        let ramp = |k: usize| (0..k).map(|i| (i * 7 % 251) as u8).collect::<Vec<u8>>();
        let spec = |target, action, stand| {
            Engage::Declared(Spec {
                target,
                action,
                stand,
                awaits: true,
                sequenced: false,
                dialog: vec![vec!["yes".into(), "ok".into()], vec![]],
            })
        };
        let transport = |name: &str, engage, region| Transport {
            name: name.into(),
            kind: "Ladder".into(),
            cost: 3,
            price: 20,
            gate: vec![2, 0, -1],
            probe: [true, false],
            consumes: true,
            fares: vec![FareClause { when: vec![1, 2], id: -4, count: 2 }, FareClause { when: vec![], id: 10, count: 1 }],
            boundary: [1, 2, 3, -1],
            scenery: [5, -1],
            region,
            landing: if region.is_some() { (3, 70) } else { (0, 0) },
            entries: vec![Entry { x: 1, y: 2, lx: 3, ly: 4 }],
            engage,
            worn_apart: vec![(1, 2)],
        };
        let input = Input {
            width: w,
            height: h,
            floor_height: 64,
            traits: TRAIT_BATCHING,
            steps: ramp(tiles),
            reach: ramp(REACH_FLAGS.len() * tiles),
            mask: vec![0xff; tiles],
            loc_mask: ramp(tiles),
            scenery: vec![SceneryDef { width: 2, height: 1, kind: 2 }],
            boundaries: vec![0, 1],
            facts: vec![Fact {
                kind: 1,
                kind_name: "CARRIED_AT_LEAST".into(),
                item: 10,
                skill: -1,
                threshold: 1,
                cache_key: "k".into(),
                probe: [false, true],
                refuses_notes: true,
            }],
            regions: vec![ramp(tiles.div_ceil(8))],
            consumables: vec![
                Consumable { id: -4, charge: Some(ChargeDef { item: 9, uses_key: "uses".into(), per_item: 5 }) },
                Consumable { id: 10, charge: None },
            ],
            transports: vec![
                transport("own", Engage::Own, Some(0)),
                transport("bespoke", Engage::Bespoke("routine".into()), None),
                transport(
                    "scenery",
                    spec(
                        Target::Scenery { id: 1, x: 2, y: 3, also: vec![4] },
                        Action::Interact(2),
                        Stand::OnEntry,
                    ),
                    None,
                ),
                transport(
                    "boundary",
                    spec(Target::Boundary { id: 1, x: 2, y: 3, dir: -1 }, Action::UseItem(Item::BestCutter), Stand::InReach),
                    None,
                ),
                transport(
                    "npcs",
                    spec(Target::Npcs { spawns: vec![1], ids: vec![2, 3] }, Action::NpcCommand(1), Stand::InView),
                    None,
                ),
                transport("own item", spec(Target::Own, Action::ItemCommand(Item::Fixed(7)), Stand::OnEntry), None),
                transport("cast", spec(Target::Own, Action::Cast(12), Stand::OnEntry), None),
            ],
            banks: vec![(10, 10), (20, 20)],
            openers: vec![Opener { chest: Some((11, 10)), staff: vec![] }, Opener { chest: None, staff: vec![(1, 95)] }],
            refusals: vec![Refusal { kind_name: "Ferry".into(), banned: vec![1, 2], noted: vec![3] }],
            items: Items { knife: 13, melee_weapons: vec![1, 2], meals: vec![3] },
            ladder: vec![10, 20],
            danger: vec![DangerPlane {
                x0: 0,
                y0: 64,
                base: ramp(4096),
                ceiling: vec![10; 4096],
                exposure: vec![ANY_LEVEL; 4096],
            }],
        };
        let bytes = input.write();
        let back = Input::parse(&bytes).unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(back.write(), bytes);
        assert_eq!(back.transports, input.transports);
        assert_eq!(back.facts, input.facts);
        let sections = Sections {
            facts: input.facts,
            transports: input.transports,
            banks: input.banks,
            openers: input.openers,
            refusals: input.refusals,
            items: input.items,
        };
        assert_eq!(Sections::parse(&sections.write()).unwrap_or_else(|e| panic!("{}", e.0)), sections);
    }
}
