//! `RandomAccounts` (nav's test fixtures): accounts drawn from a seed: every skill 1 to 99, each of `gate_quests`
//! unstarted, part way or done, some of `gate_items` carried and banked, coins in both, standing anywhere on the
//! surface.

use fastrsc_account_data::container::{BankSlot, InventorySlot, MutableBank, MutableInventory};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::MutableQuests;
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_java::random::SplittableRandom;

pub fn of<'a>(
    env: &'a ServerData,
    rnd: &mut SplittableRandom,
    gate_items: &[i32],
    gate_quests: &[i32],
) -> Snapshot<'a> {
    let mut stats = MutableStats::new();
    for sk in Skill::VALUES {
        let level = 1 + rnd.next_int_bound(99);
        stats.set_skill(sk as i32, level, level, 0);
    }
    let mut quests = MutableQuests::new();
    for &q in gate_quests {
        match rnd.next_int_bound(4) {
            1 => {
                quests.set_stage(q, 1 + rnd.next_int_bound(9));
            }
            2 => {
                quests.set_stage(q, -1);
            }
            _ => {}
        }
    }
    let mut inv = MutableInventory::new();
    let mut slot = 0;
    inv.set_slot(slot, InventorySlot::unnoted(slot, item_id::COINS, rnd.next_int_bound(200), false));
    slot += 1;
    for &id in gate_items {
        if slot < 30 && rnd.next_int_bound(8) == 0 {
            let amount = if env.is_stackable(id) { 1 + rnd.next_int_bound(60) } else { 1 };
            inv.set_slot(slot, InventorySlot::unnoted(slot, id, amount, rnd.next_int_bound(3) == 0));
            slot += 1;
        }
    }
    let mut bank = MutableBank::new();
    let mut b = 0;
    bank.set_slot(b, BankSlot::new(b, item_id::COINS, rnd.next_int_bound(3000)));
    b += 1;
    for &id in gate_items {
        if item_id::get_by_id(id).is_some() && rnd.next_int_bound(3) == 0 {
            bank.set_slot(b, BankSlot::new(b, id, if env.is_stackable(id) { 1 + rnd.next_int_bound(300) } else { 1 }));
            b += 1;
        }
    }
    let at = Point::of(50 + rnd.next_int_bound(850), 50 + rnd.next_int_bound(850));
    Snapshot::new(env, inv.snapshot(), bank.snapshot(), stats.snapshot(), quests.snapshot(), at)
}
