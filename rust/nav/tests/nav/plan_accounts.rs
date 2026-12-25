//! Accounts the plan tests build, as their Java classes do inline: every skill at one level, every quest done or
//! none, and the pack, bank and tile each test names.

use std::sync::Arc;

use fastrsc_account_data::container::{Bank, BankSlot, Inventory, InventorySlot, MutableInventory, bank, inventory};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::{MutableQuests, QuestId, Quests};
use fastrsc_account_data::stats::{MutableStats, Skill, Stats};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

/// Every skill at `level`.
pub fn stats(level: i32) -> Arc<Stats> {
    let mut s = MutableStats::new();
    for sk in Skill::VALUES {
        s.set_skill(sk as i32, level, level, 0);
    }
    s.snapshot()
}

/// Every quest complete.
pub fn quests_done() -> Arc<Quests> {
    let mut q = MutableQuests::new();
    for quest in QuestId::VALUES {
        q.set_stage(quest.id(), -1);
    }
    q.snapshot()
}

/// A pack of unnoted, unworn `(item, amount)` slots in order.
pub fn pack(items: &[(i32, i32)]) -> Arc<dyn Inventory> {
    let slots: Vec<InventorySlot> =
        items.iter().enumerate().map(|(i, &(id, n))| InventorySlot::unnoted(i as i32, id, n, false)).collect();
    inventory::of(&slots)
}

/// A pack built slot by slot from `slots`.
pub fn pack_of(slots: &[InventorySlot]) -> Arc<dyn Inventory> {
    let mut inv = MutableInventory::new();
    for s in slots {
        inv.set_slot(s.slot, *s);
    }
    inv.snapshot()
}

/// A bank of `(item, amount)` slots in order.
pub fn bank(items: &[(i32, i32)]) -> Arc<dyn Bank> {
    let slots: Vec<BankSlot> = items.iter().enumerate().map(|(i, &(id, n))| BankSlot::new(i as i32, id, n)).collect();
    bank::of(&slots)
}

pub fn account<'a>(
    env: &'a ServerData,
    pack: Arc<dyn Inventory>,
    bank: Arc<dyn Bank>,
    stats: Arc<Stats>,
    quests: Arc<Quests>,
    at: Point,
) -> Snapshot<'a> {
    Snapshot::new(env, pack, bank, stats, quests, at)
}
