//! A bot's account as a host plans for it: the gates' facts it passes, read off its character (the lab's walker.ts
//! `holds`, after EligibilityInputs.Fact.test), and its profile made of them with its pack as the purse, one for each
//! key of what decides its plans (`Walk::plan_key`).

use crate::INV;
use crate::data::{Defs, HITS};
use bot_view::{Item, Worn};
use std::collections::HashMap;
use crate::realm::Realm;
use crate::walker::{Keys, Map, PlanKey, Profile, Walk};

/// What of a character decides its routes: what it carries and wears, its levels, its bank and its quests (their
/// stages, -1 complete; and its quest points).
#[derive(Clone, Copy)]
pub struct Account<'a> {
    pub inv: &'a [Item],
    pub worn: &'a [Worn],
    pub cur: &'a [u8; 20],
    pub base: &'a [u8; 20],
    pub bank: &'a [(u16, u32)],
    pub quests: &'a [(u16, i32)],
    pub quest_points: u32,
}

impl<'a> Account<'a> {
    /// The pack and the worn items as (id, amount).
    fn carried(&self) -> impl Iterator<Item = (u16, u32)> + 'a {
        self.inv.iter().map(|i| (i.id, i.amount)).chain(self.worn.iter().map(|w| (w.id, w.amount)))
    }
}

/// Whether the account passes each of the world's gate facts, into `out` (walker.ts `holds`). No notes are tracked;
/// the player cache, which the host is not sent, is read as one that never held a key (`bot_inputs::Fact::unset`);
/// teleports are not allowed.
pub fn truth(world: &Map, defs: &Defs, a: &Account, out: &mut Vec<bool>) {
    let count = |id: i32| -> u64 { a.carried().filter(|&(i, _)| i as i32 == id).map(|(_, n)| n as u64).sum() };
    let carries_any = |ids: &[u32]| a.carried().any(|(i, _)| ids.contains(&(i as u32)));
    let refused = |kind: &str| world.refusals.iter().find(|r| r.kind_name == kind).map_or(&[][..], |r| &r.banned);
    let stage = |q: i32| a.quests.iter().find(|&&(id, _)| id as i32 == q).map_or(0, |&(_, s)| s);
    out.clear();
    for f in &world.facts {
        let skill = |levels: &[u8; 20]| if f.skill < 0 { 0 } else { levels[f.skill as usize] as i32 };
        out.push(match f.kind_name.as_str() {
            "CARRIED_AT_LEAST" => count(f.item) >= f.threshold.max(0) as u64,
            "NOT_CARRYING" => count(f.item) <= f.threshold.max(0) as u64,
            "ROOM_FOR" => {
                let stacks = f.item >= 0 && defs.items[f.item as usize].stackable && count(f.item) > 0;
                stacks || INV - a.inv.len() >= f.threshold.max(1) as usize
            }
            "WEARING" => count(f.item) >= 1,
            "SKILL_AT_LEAST" => {
                skill(a.cur) >= f.threshold
                    || (f.skill == HITS as i32 && skill(a.base) >= f.threshold && carries_any(&world.items.meals))
            }
            "BASE_SKILL_AT_LEAST" => skill(a.base) >= f.threshold,
            "QUEST_AT_LEAST" => stage(f.item) < 0 || stage(f.item) >= f.threshold,
            "QUEST_COMPLETE" => stage(f.item) < 0,
            "QUEST_EQUALS" => stage(f.item) == f.threshold,
            "CARRYING_MELEE_WEAPON" => carries_any(&world.items.melee_weapons),
            "NOT_CARRYING_COMBAT_GEAR" | "NOT_CARRYING_MAGE_ARENA_BANNED" => !carries_any(refused(&f.kind_name)),
            // What is worn off the pack the tomb lets in: the pack's items alone.
            "NOT_CARRYING_TOMB_BANNED" => {
                let banned = refused(&f.kind_name);
                !a.inv.iter().any(|i| banned.contains(&(i.id as u32)))
            }
            "CACHE_BOOL" | "CACHE_INT_AT_LEAST" | "CACHE_INT_EQUALS" => f.unset().expect("a cache fact"),
            "OWNED_AT_LEAST" => {
                let banked: u64 = a.bank.iter().filter(|&&(i, _)| i as i32 == f.item).map(|&(_, n)| n as u64).sum();
                count(f.item) + banked >= f.threshold.max(0) as u64
            }
            "QUEST_POINTS_AT_LEAST" => a.quest_points as i32 >= f.threshold,
            "TOTAL_LEVEL_AT_LEAST" => a.base.iter().map(|&l| l as i32).sum::<i32>() >= f.threshold,
            "TELEPORT_SPELLS_ALLOWED" | "TELEPORT_JEWELLERY_ALLOWED" => false,
            k => panic!("a gate's fact of kind {k}"),
        });
    }
}

/// The pack `Funds` reads: every item carried, worn ones too.
fn pack(a: &Account) -> Vec<(u32, u32)> {
    a.carried().map(|(i, n)| (i as u32, n)).collect()
}

/// Every account's profile, made once for each key (`walker::PlanKey`: what decides its plans), and found again
/// by the character's state. A thread's own (`runner::Shard`), made anew with it: its keys name its profiles alone,
/// so a bot's navigators know its profiles by the bot's own names of them (`ProfileIds`).
pub struct Profiles {
    keys: Keys,
    /// By what the facts and the purse read of a character, whole (`state`): the profile's index.
    by_state: HashMap<Box<[u32]>, usize>,
    /// The words of the states kept.
    state_words: usize,
    /// The state of the character last asked about.
    state: Vec<u32>,
    /// By key: the profile's index.
    by_key: HashMap<PlanKey, usize>,
    made: Vec<Profile>,
    /// Each profile's key.
    made_of: Vec<PlanKey>,
    /// The keys of the profiles made before the last start again: a key is never another profile's.
    before: u64,
    truth: Vec<bool>,
    /// Profiles made, and characters' states read anew.
    pub built: u64,
    pub read: u64,
    /// This one among the process's, for a bot's last answer (`ProfileIds::last`).
    serial: u64,
}

/// Past this many kept, the profiles start again; past `STATE_WORDS` words of states, those.
const KEPT: usize = 1 << 16;
const STATE_WORDS: usize = 1 << 22;

static SERIALS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Profiles {
    /// For the host's bots, which may take every transport of `world`.
    pub fn new(walk: &dyn Walk) -> Profiles {
        Profiles {
            keys: walk.keys(),
            by_state: HashMap::new(),
            state_words: 0,
            state: Vec::new(),
            by_key: HashMap::new(),
            made: Vec::new(),
            made_of: Vec::new(),
            before: 0,
            truth: Vec::new(),
            built: 0,
            serial: SERIALS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            read: 0,
        }
    }

    /// The profile of the account and its key among this thread's (`get`, `key`).
    pub fn of(&mut self, realm: &Realm, a: &Account) -> (&Profile, u64) {
        self.state_of(a);
        let i = self.index(realm, a);
        (&self.made[i], self.before + i as u64 + 1)
    }

    /// The profile of the account, its key among this thread's, and the bot's name of it (`ProfileIds::id`). An
    /// account in the state the bot was last asked of is answered as then, its name unchanged: `id` of the profile
    /// it last named changes nothing.
    pub fn named(&mut self, ids: &mut ProfileIds, realm: &Realm, a: &Account) -> (&Profile, u64, u64) {
        self.state_of(a);
        if let Some(l) = &ids.last
            && l.serial == self.serial
            && l.before == self.before
            && l.state == self.state
        {
            return (&self.made[l.i], self.before + l.i as u64 + 1, l.id);
        }
        let i = self.index(realm, a);
        let id = ids.id(&*realm.walk, &self.made[i]);
        let last = ids.last.get_or_insert_with(Default::default);
        last.state.clear();
        last.state.extend_from_slice(&self.state);
        (last.serial, last.before, last.i, last.id) = (self.serial, self.before, i, id);
        (&self.made[i], self.before + i as u64 + 1, id)
    }

    /// The character's state, into `state`: each list behind its length, so that two states are one only where every
    /// part is.
    fn state_of(&mut self, a: &Account) {
        let s = &mut self.state;
        s.clear();
        s.push(a.inv.len() as u32);
        s.extend(a.inv.iter().flat_map(|i| [i.id as u32, i.amount]));
        s.push(a.worn.len() as u32);
        s.extend(a.worn.iter().flat_map(|w| [w.id as u32, w.amount]));
        s.extend(a.cur.iter().chain(a.base).map(|&l| l as u32));
        s.push(a.bank.len() as u32);
        s.extend(a.bank.iter().flat_map(|&(i, n)| [i as u32, n]));
        s.push(a.quests.len() as u32);
        s.extend(a.quests.iter().flat_map(|&(q, stage)| [q as u32, stage as u32]));
        s.push(a.quest_points);
    }

    /// The index in `made` of the profile of the account whose state `state` holds.
    fn index(&mut self, realm: &Realm, a: &Account) -> usize {
        if let Some(&i) = self.by_state.get(self.state.as_slice()) {
            return i;
        }
        if self.made.len() >= KEPT {
            self.before += self.made.len() as u64;
            self.by_state.clear();
            self.state_words = 0;
            self.by_key.clear();
            self.made.clear();
            self.made_of.clear();
        }
        if self.state_words + self.state.len() > STATE_WORDS {
            self.by_state.clear();
            self.state_words = 0;
        }
        self.read += 1;
        truth(&realm.map, &realm.defs, a, &mut self.truth);
        let walk = &*realm.walk;
        let key = walk.plan_key(&mut self.keys, &self.truth, &pack(a));
        let i = match self.by_key.get(&key) {
            Some(&i) => i,
            None => {
                self.built += 1;
                let p = walk.profile(&self.keys, &key).expect("the key just made");
                if let Some(why) = walk.refuses(&p) {
                    panic!("a profile of an account's facts the hosted world refuses: {why}");
                }
                self.made.push(p);
                self.made_of.push(key.clone());
                self.by_key.insert(key, self.made.len() - 1);
                self.made.len() - 1
            }
        };
        self.state_words += self.state.len();
        self.by_state.insert(self.state.as_slice().into(), i);
        i
    }

    /// The profile of `key`, while it is kept.
    pub fn get(&self, key: u64) -> Option<&Profile> {
        key.checked_sub(self.before + 1).and_then(|i| self.made.get(i as usize))
    }

    /// What decides the plans of the profile of `key` (its transports and its purse as fares tell it apart), while it
    /// is kept.
    pub fn key(&self, key: u64) -> Option<&PlanKey> {
        key.checked_sub(self.before + 1).and_then(|i| self.made_of.get(i as usize))
    }
}

/// A bot's names of its profiles, as its navigators know them (`Walk::step`'s key): one for each of
/// the last `IDS_KEPT` profiles it had, each compared whole (its transports, the ways it fails, its fares and purse);
/// one let go and had again is named anew. A name is never another profile's, and depends on the bot's own profiles
/// alone: not on its thread's (`Profiles`, made anew with its shard), nor on what other bots had.
#[derive(Default)]
pub struct ProfileIds {
    /// The most recent first.
    kept: std::collections::VecDeque<(Profile, u64)>,
    next: u64,
    /// The state it was last asked of (`Profiles::named`), and its answer.
    last: Option<Last>,
}

#[derive(Default)]
struct Last {
    state: Vec<u32>,
    serial: u64,
    before: u64,
    i: usize,
    id: u64,
}

const IDS_KEPT: usize = 8;

impl ProfileIds {
    /// The bot's name of profile `p`.
    pub fn id(&mut self, walk: &dyn Walk, p: &Profile) -> u64 {
        if let Some(i) = self.kept.iter().position(|(k, _)| walk.same_profile(k, p)) {
            let (k, id) = self.kept.remove(i).expect("found");
            // The thread's own kept, so that the next look finds its funds alike by their address.
            self.kept.push_front((if walk.same_funds(&k, p) { k } else { p.clone() }, id));
            return id;
        }
        self.next += 1;
        self.kept.truncate(IDS_KEPT - 1);
        self.kept.push_front((p.clone(), self.next));
        self.next
    }
}

#[cfg(all(test, feature = "native-walker"))]
mod tests {
    use super::*;
    use crate::walker::native::{Native, profile};
    use bot_inputs::{Engage, Entry, Fact, Input, Transport};
    use walk::World;

    /// The items the test world's transports are gated on, one each.
    const GATED: [u16; 4] = [10, 20, 30, 40];

    /// An open 32 by 32 map with a transport for each of `GATED`, gated on carrying it.
    fn world() -> World {
        let (w, h) = (32u32, 32u32);
        let mut steps = vec![0u8; (w * h) as usize];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                for d in 0..8 {
                    let (nx, ny) = (x + crate::walker::world::DX[d], y + crate::walker::world::DY[d]);
                    if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                        steps[(y as u32 * w + x as u32) as usize] |= 1 << d;
                    }
                }
            }
        }
        let fact = |item| Fact {
            kind: 0,
            kind_name: "CARRIED_AT_LEAST".into(),
            item,
            skill: -1,
            threshold: 1,
            cache_key: String::new(),
            probe: [false, true],
            refuses_notes: false,
        };
        // A gate of one fact (gate.rs's OP_FACT).
        let transport = |f: i32, x: u32| Transport {
            name: format!("gated on {f}"),
            kind: "Test".into(),
            cost: 10,
            price: 0,
            gate: vec![2, f],
            probe: [false, true],
            entries: vec![Entry { x, y: 2, lx: x, ly: 28 }],
            landing: (0, 0),
            boundary: [-1; 4],
            scenery: [-1; 2],
            region: None,
            consumes: false,
            fares: Vec::new(),
            engage: Engage::Own,
            worn_apart: Vec::new(),
        };
        World::load(
            Input {
                width: w,
                height: h,
                floor_height: h,
                steps: steps.clone(),
                reach: steps.repeat(3),
                mask: vec![0; steps.len()],
                loc_mask: vec![0; steps.len()],
                facts: GATED.iter().map(|&i| fact(i as i32)).collect(),
                transports: (0..GATED.len()).map(|f| transport(f as i32, 4 + 4 * f as u32)).collect(),
                ..Default::default()
            },
            16,
        )
    }

    fn defs() -> Defs {
        Defs::load(include_str!("../../../web/frontend/src/lab/bots/gamedata/defs.ts"), false)
    }

    /// An account carrying one of each of `items`.
    fn carrying(items: &[u16]) -> (Vec<Item>, [u8; 20]) {
        (items.iter().map(|&id| Item { id, amount: 1, bits: 0 }).collect(), [1; 20])
    }

    fn account<'a>(c: &'a (Vec<Item>, [u8; 20])) -> Account<'a> {
        Account { inv: &c.0, worn: &[], cur: &c.1, base: &c.1, bank: &[], quests: &[], quest_points: 0 }
    }

    /// The realm of `world`'s map.
    fn realm(w: &World) -> Realm<'_> {
        let place = crate::data::Placement::parse("version\t3\nrules\t640\t1\t0\t0\t0\t120\t648\t500\t1\t0\n")
            .expect("a placement");
        Realm::new(Box::new(Native::new(w)), defs(), place)
    }

    /// A bot's name of its profile (`ProfileIds`) names it across a start of its thread's profiles again (a shard
    /// made anew): the same profile the same name, whatever another bot asked first; another profile another name.
    #[test]
    fn a_bots_profile_key_names_its_profile_across_a_shard_made_anew() {
        let w = world();
        let r = realm(&w);
        let walk = &*r.walk;
        let (a, b) = (carrying(&[10]), carrying(&[20]));
        let (mut bot, mut other) = (ProfileIds::default(), ProfileIds::default());
        let mut shard = Profiles::new(walk);
        let pa = shard.of(&r, &account(&a)).0;
        assert!(profile(pa).can(0) && !profile(pa).can(1));
        let ka = bot.id(walk, pa);
        // The shard made anew; another bot, carrying the other item, runs first.
        let mut shard = Profiles::new(walk);
        let pb = shard.of(&r, &account(&b)).0;
        assert!(profile(pb).can(1) && !profile(pb).can(0));
        other.id(walk, pb);
        let again = bot.id(walk, shard.of(&r, &account(&a)).0);
        assert_eq!(again, ka, "the bot's key of the same profile");
        // The shard made anew; the bot's own account now carries the other item.
        let mut shard = Profiles::new(walk);
        let kb = bot.id(walk, shard.of(&r, &account(&b)).0);
        assert_ne!(kb, ka, "the bot's key of another profile");
        // Its first profile again, on the shard of the second.
        assert_eq!(bot.id(walk, shard.of(&r, &account(&a)).0), ka, "the bot's key of its first profile");
    }

    /// A bot's names of its profiles, as it goes through more of them than it keeps over and over: a profile had
    /// within the last `IDS_KEPT` keeps its name, and no name is ever two profiles'.
    #[test]
    fn a_bots_profile_names_are_never_another_profiles() {
        let w = world();
        let r = realm(&w);
        let walk = &*r.walk;
        let mut shard = Profiles::new(walk);
        let mut bot = ProfileIds::default();
        let mut named: Vec<(Profile, u64)> = Vec::new();
        let subsets = 1usize << GATED.len();
        assert!(subsets > IDS_KEPT);
        for round in 0..3 {
            for m in (0..subsets).chain((0..IDS_KEPT).rev()) {
                let items: Vec<u16> = (0..GATED.len()).filter(|&i| m >> i & 1 != 0).map(|i| GATED[i]).collect();
                let c = carrying(&items);
                let p = shard.of(&r, &account(&c)).0.clone();
                let id = bot.id(walk, &p);
                for (q, k) in &named {
                    assert!(*k != id || profile(q) == profile(&p), "round {round}: name {id} of two profiles");
                }
                let recent = named.iter().rev().take(IDS_KEPT - 1).find(|(q, _)| profile(q) == profile(&p));
                if let Some(&(_, k)) = recent {
                    assert_eq!(id, k, "round {round}: a profile had within the last {IDS_KEPT}");
                }
                named.push((p, id));
            }
        }
    }
}
