//! `NavProbe`, as far as the bakes read it: the probe accounts.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use fastrsc_account_data::container::{
    Bank, BankSlot, DelegatingInventory, Inventory, InventoryDelegation, InventorySlot, MutableBank, MutableInventory,
};
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::{MutableQuests, Quests};
use fastrsc_account_data::stats::{MutableStats, Skill, Stats};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Kind;
use crate::pathfinder::Pathfinder;

/// A probe account at `(x, y)` with nothing: default stats, no items, no quests. Only transports without requirements
/// are open to it, so a route it cannot find may still exist for a real account.
pub fn on_foot_facts(defs: &ServerData, x: i32, y: i32) -> Snapshot<'_> {
    Snapshot::new(
        defs,
        fastrsc_account_data::container::inventory::empty(),
        fastrsc_account_data::container::bank::empty(),
        MutableStats::default().snapshot(),
        MutableQuests::default().snapshot(),
        Point::of(x, y),
    )
}

/// The all-eligible probe's parts, derived once per pathfinder's transports.
pub struct AllEligible {
    base: Arc<dyn Inventory>,
    carried: HashMap<i32, i64>,
    slotted: BTreeSet<i32>,
    bank: Arc<dyn Bank>,
    stats: Arc<Stats>,
    quests: Arc<Quests>,
}

struct ProbePack<'p> {
    profile: &'p AllEligible,
}

impl InventoryDelegation for ProbePack<'_> {
    fn delegate(&self) -> &dyn Inventory {
        self.profile.base.as_ref()
    }

    fn adjustment(&self, item_id: i32) -> i64 {
        if self.profile.slotted.contains(&item_id) {
            return 0;
        }
        self.profile.carried.get(&item_id).copied().unwrap_or(0)
    }
    // No adjusted ids, as Java's pack names none (NavProbe.java:137): its slots and item ids are the worn base's, and
    // only its counts carry the rest.
}

fn derive_all_eligible(pf: &Pathfinder<'_>) -> AllEligible {
    let mut inv = MutableInventory::new();
    let mut bank = MutableBank::new();
    let mut stats = MutableStats::default();
    for sk in Skill::VALUES {
        stats.set_skill(sk.id(), 99, 99, 0);
    }
    let mut quests = MutableQuests::default();
    // In first-merge order, as Java's linked map and set keep them.
    let mut carried: Vec<(i32, i64)> = Vec::new();
    let mut worn: Vec<i32> = Vec::new();
    let mut merge = |id: i32, n: i64| match carried.iter_mut().find(|(c, _)| *c == id) {
        Some((_, v)) => *v = (*v).max(n),
        None => carried.push((id, n)),
    };
    for spec in pf.transports().iter() {
        for f in spec.prereq().facts() {
            match f.kind {
                Kind::CARRIED_AT_LEAST => merge(f.item_id, f.threshold as i64),
                Kind::WEARING => {
                    merge(f.item_id, 1);
                    if !worn.contains(&f.item_id) {
                        worn.push(f.item_id);
                    }
                }
                Kind::QUEST_AT_LEAST | Kind::QUEST_COMPLETE => {
                    quests.set_stage(f.item_id, -1);
                }
                _ => {}
            }
        }
    }
    let carried: HashMap<i32, i64> = carried.into_iter().collect();
    // Worn items get real, equipped slots, as many as a pack holds; everything else carried is counted through the
    // adjusting view alone (Inventory.java:30 at df86308af).
    let mut slotted = BTreeSet::new();
    for (slot, &id) in worn.iter().enumerate().take(30) {
        let amount = (*carried.get(&id).unwrap_or(&1)).min(i32::MAX as i64) as i32;
        inv.set_slot(slot as i32, InventorySlot::new(slot as i32, id, amount, true, false));
        slotted.insert(id);
    }
    bank.set_slot(0, BankSlot::new(0, item_id::COINS, 1_000_000));
    AllEligible {
        base: inv.snapshot(),
        carried,
        slotted,
        bank: bank.snapshot(),
        stats: stats.snapshot(),
        quests: quests.snapshot(),
    }
}

/// The all-eligible probe's parts for `pf`, derived on first ask and kept with it, as Java keeps them per pathfinder.
pub fn all_eligible(pf: &Pathfinder<'_>) -> Arc<AllEligible> {
    Arc::clone(pf.all_eligible.get_or_init(|| Arc::new(derive_all_eligible(pf))))
}

/// A probe account at `(x, y)` that meets nearly every transport's requirements: 99 in every skill, every quest a
/// requirement names complete, 1,000,000 coins banked, and every item a requirement counts carried, worn where one
/// asks for it worn. A gate on an exact quest stage stays closed. Handed to `f`, since it borrows its parts.
pub fn with_all_eligible_facts<R>(pf: &Pathfinder<'_>, x: i32, y: i32, f: impl FnOnce(&dyn AccountFacts) -> R) -> R {
    let profile = all_eligible(pf);
    let core = Snapshot::new(
        pf.server_data(),
        Arc::clone(&profile.base),
        Arc::clone(&profile.bank),
        Arc::clone(&profile.stats),
        Arc::clone(&profile.quests),
        Point::of(x, y),
    );
    let pack = DelegatingInventory::new(pf.server_data(), ProbePack { profile: &profile });
    let view = core.with_inventory(&pack as &dyn Inventory);
    f(&view)
}
