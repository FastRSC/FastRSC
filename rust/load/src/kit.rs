//! `Kit`: what each bench account holds for its activity, as a long-played account would: levels to do it (and the
//! rest of its skills spread out), its tools, worn gear and food, coins, a bank of 40 to 160 stacks, a dozen quests
//! done, twenty cache keys and kill counts. Made from a seed, so the stores upstream and fastrsc are seeded with hold
//! the same rows.

use crate::atlas::Kind;
use crate::grid;
use crate::mix::Plan;
use crate::props;
use fastrsc_java::SplittableRandom;
use fastrsc_java::string::{is_blank, to_lower_case};
use fastrsc_server::login::skill_table::{self, SkillTable};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_row::{Appearance, CacheMap, CharacterRow, Counts, JavaKey, Settings, Slot};
use fastrsc_world::defs::Definitions;
use std::collections::HashSet;

pub const COINS: i32 = 10;
pub const BONES: i32 = 20;
pub const BIG_BONES: i32 = 413;
pub const LOBSTER: i32 = 373;
pub const SWORDFISH: i32 = 370;
pub const SHARK: i32 = 546;
pub const CAKE: i32 = 330;
pub const BREAD: i32 = 138;
pub const RUNE_PICKAXE: i32 = 1262;
pub const BRONZE_PICKAXE: i32 = 156;
pub const RUNE_AXE: i32 = 405;
pub const BRONZE_AXE: i32 = 87;
pub const NET: i32 = 376;
pub const LOBSTER_POT: i32 = 375;
pub const HARPOON: i32 = 379;
pub const FLY_FISHING_ROD: i32 = 378;
pub const FISHING_ROD: i32 = 377;
pub const FISHING_BAIT: i32 = 380;
pub const FEATHER: i32 = 381;
pub const BIG_NET: i32 = 548;
pub const SLEEPING_BAG: i32 = 1263;

/// Worn by a fighter, by its defence: helmet, body, legs, shield; by its attack: the scimitar.
const ARMOUR: [[i32; 4]; 3] = [[110, 119, 122, 130], [111, 120, 123, 131], [112, 120, 123, 404]];
const SCIMITARS: [i32; 3] = [85, 86, 398];

pub const FOOD: [i32; 18] =
    [LOBSTER, SWORDFISH, SHARK, CAKE, BREAD, 332, 333, 335, 336, 350, 352, 355, 357, 359, 362, 364, 367, 132];

/// What a gatherer keeps at the bank: its tools and bait.
pub const TOOLS: [i32; 14] = [
    RUNE_PICKAXE,
    BRONZE_PICKAXE,
    RUNE_AXE,
    BRONZE_AXE,
    NET,
    LOBSTER_POT,
    HARPOON,
    FLY_FISHING_ROD,
    FISHING_ROD,
    FISHING_BAIT,
    FEATHER,
    BIG_NET,
    SLEEPING_BAG,
    COINS,
];

pub fn is_food(id: i32) -> bool {
    FOOD.contains(&id)
}

pub fn is_tool(id: i32) -> bool {
    TOOLS.contains(&id)
}

pub struct Kit {
    items: Vec<(bool, bool)>,
    skills: SkillTable,
    equipment_tab: bool,
    fatigue: bool,
    bankable: Vec<i32>,
}

impl Kit {
    pub fn new(defs: &Definitions, skills: SkillTable, equipment_tab: bool, fatigue: bool) -> Kit {
        let mut bankable = Vec::new();
        for i in 0..defs.items.len().min(1290) {
            let d = &defs.items[i];
            if !d.is_untradable
                && d.name.as_deref().is_some_and(|n| !is_blank(n) && !to_lower_case(n).contains("quest"))
            {
                bankable.push(i as i32);
            }
        }
        let items = defs.items.iter().map(|d| (d.is_stackable, d.is_noteable)).collect();
        Kit { items, skills, equipment_tab, fatigue, bankable }
    }

    pub fn skills(&self) -> &SkillTable {
        &self.skills
    }

    /// The skill's level an activity is done at, which the plan reads to pick what it can work.
    pub fn level_of(&self, row: &CharacterRow, skill: &str) -> i32 {
        let i = self.skills.index(skill);
        if i < 0 { 1 } else { row.max_level[i as usize] }
    }

    pub fn row(&self, name: &str, hash: &str, plan: &Plan, seed: i64) -> CharacterRow {
        let mut r = SplittableRandom::new(seed);
        let n = self.skills.count();
        let mut level = vec![0i32; n];
        for (i, l) in level.iter_mut().enumerate() {
            *l = self.skills.min_levels[i].max(r.next_int_range(1, 45));
        }
        let v = 30 + r.next_int_bound(40);
        self.set(&mut level, "Hits", v);
        match plan.kind {
            Kind::Mine => {
                let v = 30 + r.next_int_bound(70);
                self.set(&mut level, "Mining", v);
            }
            Kind::Chop => {
                let v = 30 + r.next_int_bound(70);
                self.set(&mut level, "Woodcutting", v);
            }
            Kind::Fish => {
                let v = 40 + r.next_int_bound(60);
                self.set(&mut level, "Fishing", v);
            }
            Kind::Stall | Kind::Pickpocket => {
                let v = 40 + r.next_int_bound(60);
                self.set(&mut level, "Thieving", v);
            }
            Kind::Fight => {
                let c = 35 + r.next_int_bound(50);
                self.set(&mut level, "Attack", c);
                let v = c + r.next_int_range(-5, 6);
                self.set(&mut level, "Defense", v);
                let v = c + r.next_int_range(-5, 6);
                self.set(&mut level, "Strength", v);
                let v = c + r.next_int_range(0, 10);
                self.set(&mut level, "Hits", v);
            }
            _ => {}
        }
        let mut xp = vec![0i64; n];
        for i in 0..n {
            xp[i] = i64::from(skill_table::experience_for_level(level[i]).wrapping_add(r.next_int_range(0, 400)));
        }
        let mut inv: Vec<Slot> = Vec::new();
        let mut worn: Vec<Slot> = Vec::new();
        match plan.kind {
            Kind::Mine => {
                add(&mut inv, if self.level(&level, "Mining") >= 41 { RUNE_PICKAXE } else { BRONZE_PICKAXE }, 1)
            }
            Kind::Chop => add(&mut inv, if self.level(&level, "Woodcutting") >= 41 { RUNE_AXE } else { BRONZE_AXE }, 1),
            Kind::Fish => {
                add(&mut inv, NET, 1);
                add(&mut inv, LOBSTER_POT, 1);
                add(&mut inv, HARPOON, 1);
                add(&mut inv, BIG_NET, 1);
                add(&mut inv, FLY_FISHING_ROD, 1);
                add(&mut inv, FISHING_ROD, 1);
                add(&mut inv, FEATHER, 2000);
                add(&mut inv, FISHING_BAIT, 2000);
            }
            Kind::Fight => {
                let tier = 2.min((self.level(&level, "Defense") - 20) / 20);
                for id in ARMOUR[0.max(tier) as usize] {
                    self.wear(&mut inv, &mut worn, id);
                }
                let s = 0.max(2.min((self.level(&level, "Attack") - 20) / 20));
                self.wear(&mut inv, &mut worn, SCIMITARS[s as usize]);
                let food = if tier >= 2 {
                    SHARK
                } else if tier == 1 {
                    SWORDFISH
                } else {
                    LOBSTER
                };
                for _ in 0..14 {
                    add(&mut inv, food, 1);
                }
            }
            Kind::Stall | Kind::Pickpocket => {
                for _ in 0..6 {
                    add(&mut inv, LOBSTER, 1);
                }
            }
            _ => {
                for _ in 0..4 {
                    add(&mut inv, LOBSTER, 1);
                }
                let k = r.next_int_range(3, 8);
                for _ in 0..k {
                    let id = self.bankable[r.next_int_bound(self.bankable.len() as i32) as usize];
                    add(&mut inv, id, 1);
                }
            }
        }
        // A check of the banking (-Dload.prefill): gatherers start nearly full.
        if props::get_boolean("load.prefill") && matches!(plan.kind, Kind::Mine | Kind::Chop | Kind::Fish) {
            while inv.len() < 27 {
                add(&mut inv, 150, 1);
            }
        }
        if self.fatigue && plan.kind != Kind::Fight {
            add(&mut inv, SLEEPING_BAG, 1);
        }
        let coins = 5000 + r.next_int_bound(100_000);
        add(&mut inv, COINS, coins);
        let mut bank: Vec<Slot> = Vec::new();
        let mut banked: HashSet<i32> = HashSet::new();
        let k = r.next_int_range(40, 161);
        for _ in 0..k {
            let id = self.bankable[r.next_int_bound(self.bankable.len() as i32) as usize];
            if banked.insert(id) {
                let bound = if r.next_boolean() { 5 } else { 2000 };
                let amount = 1 + r.next_int_bound(bound);
                bank.push(Slot { slot: bank.len() as i32, id, amount, noted: false, wielded: false });
            }
        }
        let mut cache = CacheMap::new();
        for i in 0..20 {
            cache.insert(JavaKey(format!("bench_note_{i}")), CacheValue::Int(r.next_int_bound(1000)));
        }
        // A LinkedHashMap: a repeated quest keeps its place and takes the later stage.
        let mut quests: Vec<(i32, i32)> = Vec::new();
        let k = r.next_int_range(6, 18);
        for _ in 0..k {
            let q = r.next_int_range(0, 50);
            let stage = if r.next_int_bound(4) == 0 { r.next_int_range(1, 5) } else { -1 };
            match quests.iter_mut().find(|e| e.0 == q) {
                Some(e) => e.1 = stage,
                None => quests.push((q, stage)),
            }
        }
        let qp = quests.iter().map(|&(_, v)| if v == -1 { 2 } else { 0 }).sum();
        // A TreeMap: by NPC id.
        let mut kills: std::collections::BTreeMap<i32, i32> = std::collections::BTreeMap::new();
        let k = r.next_int_range(3, 12);
        for _ in 0..k {
            let npc = r.next_int_range(0, 300);
            let count = r.next_int_range(1, 500);
            kills.insert(npc, count);
        }
        let x = grid::x(plan.site.start);
        let y = grid::y(plan.site.start);
        let combat_style = r.next_int_bound(4);
        let appearance = Appearance {
            hair_colour: r.next_int_bound(10),
            top_colour: r.next_int_bound(15),
            trouser_colour: r.next_int_bound(15),
            skin_colour: r.next_int_bound(5),
            head_sprite: 1,
            body_sprite: 2,
            male: true,
        };
        let counts = Counts { pk_kills: 0, pk_deaths: 0, npc_kills: r.next_int_bound(5000) };
        CharacterRow {
            id: 0,
            username: name.to_string(),
            password: hash.to_string(),
            group_id: 10,
            x,
            y,
            created_at: 0,
            last_login: 1,
            last_ip: "127.0.0.1".to_string(),
            fatigue: 0,
            combat_style,
            quest_points: qp,
            max_level: level.clone(),
            level,
            xp,
            inventory: reslot(&inv),
            equipment: reslot(&worn),
            bank,
            cache,
            quests,
            kills: kills.into_iter().collect(),
            appearance,
            counts,
            settings: Settings::DEFAULT,
            iron_man: None,
            friends: Vec::new(),
            ignores: Vec::new(),
            presets: None,
            exp_caps: None,
            account_version: 0,
            account_banned: 0,
            user_flags: fastrsc_server::persist::character_store::UserFlags::NONE,
            recovery_change_set: 0,
            socials: Default::default(),
        }
    }

    fn level(&self, level: &[i32], skill: &str) -> i32 {
        let i = self.skills.index(skill);
        if i < 0 { 1 } else { level[i as usize] }
    }

    fn set(&self, level: &mut [i32], skill: &str, v: i32) {
        let i = self.skills.index(skill);
        if i >= 0 {
            level[i as usize] = 1.max(99.min(v));
        }
    }

    /// A worn item: in the inventory marked wielded, or on the equipment tab where the world has one.
    fn wear(&self, inv: &mut Vec<Slot>, worn: &mut Vec<Slot>, id: i32) {
        if self.equipment_tab {
            worn.push(Slot { slot: worn.len() as i32, id, amount: 1, noted: false, wielded: true });
        } else if inv.len() < 30 {
            inv.push(Slot { slot: inv.len() as i32, id, amount: 1, noted: false, wielded: true });
        }
    }

    pub fn stackable(&self) -> Vec<bool> {
        self.items.iter().map(|&(s, _)| s).collect()
    }
}

fn add(inv: &mut Vec<Slot>, id: i32, amount: i32) {
    if inv.len() < 30 {
        inv.push(Slot { slot: inv.len() as i32, id, amount, noted: false, wielded: false });
    }
}

fn reslot(s: &[Slot]) -> Vec<Slot> {
    s.iter().enumerate().map(|(i, s)| Slot { slot: i as i32, ..*s }).collect()
}
