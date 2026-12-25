//! `FoodLiftsHitsGatesTest`: food aboard lifts a gate on hits to the base level, and a hurt seat banks for it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::container::{InventorySlot, inventory};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::{MutableStats, Skill, Stats};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::berth_policy::BerthPolicy;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Step};

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

// Either side of the Legends' ruined wall, whose failed jump deals 6:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L121
const WEST: Point = Point::of(455, 3729);

const EAST: Point = Point::of(457, 3727);

#[test]
fn food_aboard_crosses_on_the_base_level() {
    assert!(!wall_plans(6, 99, &[]), "6 hits and nothing to eat: the wall can kill");
    assert!(wall_plans(6, 99, &[slot(item_id::SHARK, false)]), "a shark aboard eats back to 99");
    assert!(!wall_plans(6, 99, &[slot(item_id::SHARK, true)]), "a noted shark is not a meal");
    assert!(!wall_plans(6, 99, &[slot(item_id::CHEESE, false)]), "edible, but no seat eats cheese");
    assert!(!wall_plans(6, 6, &[slot(item_id::SHARK, false)]), "no meal lifts past the base level");
}

#[test]
fn a_hurt_seat_banks_for_food_and_comes_home_over_the_walkway() {
    let env = real_defs::server_data();
    let skills: HashMap<Skill, i32> = Skill::VALUES.iter().map(|&s| (s, 99)).collect();
    let mut quests = all_done();
    quests.insert(QuestId::LEGENDS_QUEST.id(), 7);
    let bank = HashMap::from([
        (item_id::SHARK, 470),
        (item_id::MACHETTE, 1),
        (item_id::RUNE_AXE, 1),
        (item_id::LOCKPICK, 1),
        (item_id::RUNE_PICKAXE, 1),
        (item_id::UNPOWERED_ORB, 1),
        (item_id::WATER_RUNE, 30),
        (item_id::COSMIC_RUNE, 3),
    ]);
    let amulet = item_id::CHARGED_DRAGONSTONE_AMULET;
    let holdings = InputsProbeBot::new(
        env,
        &skills,
        &HashMap::from([(amulet, 1)]),
        &HashSet::from([amulet]),
        &bank,
        &quests,
        CacheValues::empty().clone(),
    );
    // Where a fall off the rocky walkway lands; the walkway back deals up to 31.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestCaveAgility.java#L68
    let hurt = Snapshot::new(
        env,
        holdings.shared_inventory(),
        holdings.shared_bank(),
        stats(19, 71),
        holdings.shared_quests(),
        Point::of(421, 3699),
    );
    let sharks =
        LoadoutSpec::new(vec![Requirement::Item(Item::new(item_id::SHARK, 2, 11, 11, false))], false, true, 0, false);
    let legends = NavPolicy::default_policy()
        .with_danger(DangerAvoidance::OFF)
        .with_berth(BerthPolicy::none())
        .with_teleport_jewellery(true);

    let request = PlanRequest {
        account: &hurt,
        from: Point::of(421, 3699),
        dest: Point::of(411, 3736).into(),
        loadout: sharks,
        policy: legends,
    };
    let route = match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    };
    let mut banked = false;
    let mut walkway = false;
    for s in &route.steps {
        banked |= matches!(s, Step::BankStop { .. });
        walkway |=
            banked && matches!(s, Step::Hop { transport, .. } if transport.starts_with("LEGENDS_CAVE_ROCKY_WALKWAY"));
    }
    assert!(banked, "the trip banks for its sharks: {}", describe(&route));
    assert!(walkway, "and comes home over the walkway on them: {}", describe(&route));
}

fn wall_plans(hits: i32, base: i32, pack: &[InventorySlot]) -> bool {
    let env = real_defs::server_data();
    let quests = InputsProbeBot::new(
        env,
        &HashMap::new(),
        &HashMap::new(),
        &HashSet::new(),
        &HashMap::new(),
        &all_done(),
        CacheValues::empty().clone(),
    );
    let bot =
        Snapshot::new(env, inventory::of(pack), quests.shared_bank(), stats(hits, base), quests.shared_quests(), WEST);
    let request = PlanRequest {
        account: &bot,
        from: WEST,
        dest: EAST.into(),
        loadout: LoadoutSpec::any(),
        policy: NavPolicy::default_policy().clone(),
    };
    matches!(real_defs::pathfinder().nav().plan(&request).expect("a plan"), PlanResult::Planned(_))
}

fn stats(hits: i32, base: i32) -> Arc<Stats> {
    let mut stats = MutableStats::new();
    for s in Skill::VALUES {
        let hit = s == Skill::HITS;
        stats.set_skill(s as i32, if hit { hits } else { 99 }, if hit { base } else { 99 }, 0);
    }
    stats.snapshot()
}

fn all_done() -> HashMap<i32, i32> {
    QuestId::VALUES.iter().map(|q| (q.id(), -1)).collect()
}

fn slot(item: i32, noted: bool) -> InventorySlot {
    InventorySlot::new(0, item, 1, false, noted)
}
