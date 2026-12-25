//! `SettleCases`: seeded stops for property tests: a pack the game could hold, a bank, a loadout, the room to keep.

use std::fmt;
use std::sync::Arc;

use fastrsc_account_data::container::{Bank, BankSlot, Inventory, InventorySlot, bank, inventory};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_java::random::{Lcg, Random};
use fastrsc_nav::loadout_spec::{self, Item, LoadoutSpec, Pack, Pool, Requirement};

const FOOD: [i32; 5] = [item_id::SHARK, item_id::CAKE, item_id::PARTIAL_CAKE, item_id::SLICE_OF_CAKE, item_id::LOBSTER];
const KIT: [i32; 5] = [item_id::ROPE, item_id::KNIFE, item_id::HAMMER, item_id::BONES, item_id::LOGS];
const STACKS: [i32; 6] = [
    item_id::COINS,
    item_id::AIR_RUNE,
    item_id::FIRE_RUNE,
    item_id::LAW_RUNE,
    item_id::BRONZE_ARROWS,
    item_id::FEATHER,
];
const ORES: [i32; 2] = [item_id::IRON_ORE, item_id::COAL];
const SWORD: i32 = item_id::DRAGON_SWORD;
const SHIELD: i32 = item_id::STEEL_KITE_SHIELD;
const TWO_HANDER: i32 = item_id::RUNE_2_HANDED_SWORD;
const AMULET: i32 = item_id::CHARGED_DRAGONSTONE_AMULET;
const BODY: i32 = item_id::RUNE_PLATE_MAIL_BODY;
const GEAR: [i32; 5] = [SWORD, SHIELD, TWO_HANDER, AMULET, BODY];

pub struct SettleCases {
    pub spec: LoadoutSpec,
    pub pack: Pack<'static>,
    pub bank: Arc<dyn Bank>,
    pub keep_free: i32,
    tab: bool,
}

pub fn generate(seed: i64, defs: &ServerData) -> SettleCases {
    let mut rnd = Lcg::new(seed);
    let spec = spec(&mut rnd, defs);
    let pack = pack(&mut rnd, defs);
    let bank = bank(&mut rnd);
    let keep_free = if rnd.next_int_bound(4) == 0 { rnd.next_int_bound(4) } else { 0 };
    SettleCases { spec, pack, bank, keep_free, tab: defs.world().rules().equipment_tab }
}

fn pack(rnd: &mut Lcg, defs: &ServerData) -> Pack<'static> {
    let mut slots: Vec<InventorySlot> = Vec::new();
    let tab = defs.world().rules().equipment_tab;
    let mut worn: Vec<i32> = Vec::new();
    match rnd.next_int_bound(5) {
        1 => worn.push(SWORD),
        2 => worn.push(SHIELD),
        3 => {
            worn.push(SWORD);
            worn.push(SHIELD);
        }
        4 => worn.push(TWO_HANDER),
        _ => {}
    }
    if rnd.next_boolean() {
        worn.push(AMULET);
    }
    if rnd.next_boolean() {
        worn.push(BODY);
    }
    for w in &worn {
        slots.push(InventorySlot::new(slots.len() as i32, *w, 1, true, false));
    }
    let loose = rnd.next_int_bound(31 - if tab { 0 } else { worn.len() as i32 });
    let mut stacked: Vec<i32> = Vec::new();
    for _ in 0..loose {
        let pick = rnd.next_int_bound(10);
        let at = slots.len() as i32;
        if pick < 4 {
            slots.push(InventorySlot::new(at, FOOD[rnd.next_int_bound(FOOD.len() as i32) as usize], 1, false, false));
        } else if pick < 6 {
            slots.push(InventorySlot::new(at, KIT[rnd.next_int_bound(KIT.len() as i32) as usize], 1, false, false));
        } else if pick < 8 {
            let id = STACKS[rnd.next_int_bound(STACKS.len() as i32) as usize];
            if !stacked.contains(&id) {
                stacked.push(id);
                slots.push(InventorySlot::new(at, id, 1 + rnd.next_int_bound(500), false, false));
            }
        } else if pick < 9 {
            slots.push(InventorySlot::new(at, GEAR[rnd.next_int_bound(GEAR.len() as i32) as usize], 1, false, false));
        } else {
            let ore = ORES[rnd.next_int_bound(ORES.len() as i32) as usize];
            // Java's `&&` draws the boolean only for an ore that rides as notes, and adds the key only after it.
            if defs.rides_as_notes(ore) && rnd.next_boolean() && !stacked.contains(&!ore) {
                stacked.push(!ore);
                slots.push(InventorySlot::new(at, ore, 1 + rnd.next_int_bound(200), false, true));
            } else {
                slots.push(InventorySlot::new(at, ore, 1, false, false));
            }
        }
    }
    let arc: Arc<dyn Inventory> = inventory::of_worn_off_pack(&slots, tab);
    Held::Shared(arc)
}

fn bank(rnd: &mut Lcg) -> Arc<dyn Bank> {
    let mut slots: Vec<BankSlot> = Vec::new();
    let all = FOOD.iter().chain(&KIT).chain(&STACKS).chain(&ORES).chain(&GEAR);
    for &id in all {
        if rnd.next_int_bound(3) > 0 {
            let bound = if rnd.next_boolean() { 5 } else { 400 };
            slots.push(BankSlot::new(slots.len() as i32, id, 1 + rnd.next_int_bound(bound)));
        }
    }
    let capacity = if rnd.next_int_bound(4) == 0 { slots.len() as i32 + rnd.next_int_bound(3) } else { bank::CAPACITY };
    bank::of_capacity(capacity, &slots)
}

fn spec(rnd: &mut Lcg, defs: &ServerData) -> LoadoutSpec {
    let mut reqs: Vec<Requirement> = Vec::new();
    let bands = 1 + rnd.next_int_bound(6);
    let mut remaining = false;
    let notes = defs.world().rules().bank_notes;
    for _ in 0..bands {
        if rnd.next_int_bound(3) == 0 {
            let mut members: Vec<i32> = Vec::new();
            let from: &[i32] = if rnd.next_int_bound(5) == 0 {
                &STACKS
            } else if rnd.next_boolean() {
                &FOOD
            } else {
                &KIT
            };
            let size = 1 + rnd.next_int_bound(3);
            for _ in 0..size {
                let id = from[rnd.next_int_bound(from.len() as i32) as usize];
                if !members.contains(&id) {
                    members.push(id);
                }
            }
            let min = if rnd.next_int_bound(8) == 0 { rnd.next_int_bound(25) } else { rnd.next_int_bound(3) };
            let target =
                min + if rnd.next_int_bound(6) == 0 { rnd.next_int_bound(30 - min) } else { rnd.next_int_bound(8) };
            let max = if !remaining && rnd.next_int_bound(5) == 0 {
                loadout_spec::REMAINING
            } else if rnd.next_int_bound(6) == 0 {
                loadout_spec::ROOM
            } else {
                target + rnd.next_int_bound(4)
            };
            remaining |= max == loadout_spec::REMAINING;
            reqs.push(Requirement::Pool(Pool::new(members, min, target, max)));
            continue;
        }
        let kind = rnd.next_int_bound(10);
        let id = if kind < 3 {
            FOOD[rnd.next_int_bound(FOOD.len() as i32) as usize]
        } else if kind < 5 {
            KIT[rnd.next_int_bound(KIT.len() as i32) as usize]
        } else if kind < 7 {
            STACKS[rnd.next_int_bound(STACKS.len() as i32) as usize]
        } else if kind < 9 {
            GEAR[rnd.next_int_bound(GEAR.len() as i32) as usize]
        } else {
            ORES[rnd.next_int_bound(ORES.len() as i32) as usize]
        };
        let stack = defs.is_stackable(id);
        let noted = notes && defs.rides_as_notes(id) && rnd.next_int_bound(3) == 0;
        let mut worn = !noted && GEAR.contains(&id) && rnd.next_boolean();
        let mut min: i64 = if stack || noted {
            if rnd.next_int_bound(4) == 0 { 0 } else { rnd.next_int_bound(60) as i64 }
        } else {
            rnd.next_int_bound(3) as i64
        };
        let mut target = min + if stack || noted { rnd.next_int_bound(300) } else { rnd.next_int_bound(6) } as i64;
        let mut max = if rnd.next_int_bound(4) == 0 {
            i64::MAX
        } else {
            target + if stack || noted { rnd.next_int_bound(200) } else { rnd.next_int_bound(3) } as i64
        };
        if worn {
            min = min.min(1);
            target = target.max(min).min(1);
            max = target.max(max.min(1));
            if worn_twice(&reqs, id) {
                worn = false;
            }
        }
        reqs.push(Requirement::Item(Item::noted(id, min, target, max, worn, noted)));
    }
    if !remaining && rnd.next_int_bound(4) == 0 {
        let b = rnd.next_int_bound(reqs.len() as i32) as usize;
        match &reqs[b] {
            Requirement::Item(it) if !it.noted => {
                reqs[b] = Requirement::Item(Item::full(it.item, it.min, it.target, it.max, it.worn, false, true));
            }
            Requirement::Pool(p) if p.max != loadout_spec::ROOM => {
                reqs[b] = Requirement::Pool(Pool::full(p.items.clone(), p.min, p.target, p.max, true));
            }
            _ => {}
        }
    }
    let bank_when_full = rnd.next_int_bound(10) < 3;
    let anything = rnd.next_int_bound(10) < 3;
    let reserve = if rnd.next_int_bound(5) == 0 { 1 + rnd.next_int_bound(2) } else { 0 };
    LoadoutSpec::new(reqs, bank_when_full, anything, reserve, false)
}

fn worn_twice(reqs: &[Requirement], id: i32) -> bool {
    reqs.iter().any(|r| matches!(r, Requirement::Item(it) if it.worn && it.item == id))
}

impl fmt::Display for SettleCases {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} over {:?} from {:?} (bank {}, keepFree {}, {} tab)",
            self.spec,
            self.pack.slots(),
            self.bank.slots(),
            self.bank.capacity(),
            self.keep_free,
            self.tab
        )
    }
}
