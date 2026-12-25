//! `OldBridgeRoomTest`: the old bridge makes its three lit arrows one at a time, and wants two free slots at its start.
//! The cloth does not stack; the wrap takes the cloth and an arrow before it gives the wrapped arrow, and the fire
//! takes that before it gives a lit one, which stack. So from the second arrow on, the lit stack holds a slot beside
//! the arrows' while the next cloth needs one.
//!
//! <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L43>
//! <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L61>

use std::collections::{BTreeMap, HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Pack, Pool, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transport::{self, Consumed, Transport};
use fastrsc_nav::transports::underground_pass_old_bridge_transport::{
    self as old_bridge, UndergroundPassOldBridgeTransport,
};

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const ARDOUGNE: Point = Point::of(613, 593);

const PAST_BRIDGE: Point = Point::of(709, 3420);

const DRAYNOR: Point = Point::of(214, 632);

const IBAN_TEMPLE: Point = Point::of(786, 3469);

const ARROWS: i32 = item_id::BRONZE_ARROWS;
const CLOTH: i32 = item_id::DAMP_CLOTH;
const WRAPPED: i32 = item_id::ARROW;
const LIT: i32 = item_id::LIT_ARROW;
const LOGS: i32 = item_id::LOGS;

#[test]
fn the_items_stack_as_the_derivation_reads_them() {
    let env = real_defs::server_data();
    assert!(env.is_stackable(ARROWS));
    assert!(!env.is_stackable(CLOTH), "the cloth takes a slot of its own");
    assert!(!env.is_stackable(WRAPPED));
    assert!(env.is_stackable(LIT), "the lit arrows gather in one slot");
}

#[test]
fn two_free_slots_cross_without_a_stop() {
    let bot = pack(25, &[(ARROWS, 3)], &[]);
    with_planned(&bot, pinned(25), |route| {
        let text = describe(route);
        let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
        assert!(stop_before(route, crossing).is_none(), "{text}");
        assert_eq!(2, hop_pack(route, crossing).empty_slots(), "{text}");
        assert_eq!(&BTreeMap::from([(ARROWS, 3)]), hop_fare(route, crossing), "{text}");
        assert_eq!(25, arrival(route).count(LOGS), "{text}");
        for id in [ARROWS, CLOTH, WRAPPED, LIT] {
            assert_eq!(0, arrival(route).count(id), "{}: {text}", item_id::name_of(id));
        }
    });
}

#[test]
fn one_free_slot_is_one_short_of_the_peak() {
    with_plan(&pack(26, &[(ARROWS, 3)], &[]), pinned(26), |r| {
        assert!(matches!(r, PlanResult::NoRoute { .. }), "{}", describe_result(r));
    });
    with_plan(&pack(27, &[(ARROWS, 3)], &[]), pinned(27), |r| {
        assert!(matches!(r, PlanResult::NoRoute { .. }), "nor a full pack: {}", describe_result(r));
    });
}

#[test]
fn an_any_pack_banks_unnamed_slots_for_the_room_and_keeps_its_credentials() {
    for logs in [26, 27] {
        with_planned(&pack(logs, &[(ARROWS, 3)], &[]), LoadoutSpec::any(), |route| {
            let text = describe(route);
            let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
            assert!(stop_before(route, crossing).is_some(), "{text}");
            let at = hop_pack(route, crossing);
            assert_eq!(2, at.empty_slots(), "{text}");
            assert_eq!(1, at.count(item_id::SHORTBOW), "the bow fires the arrows: {text}");
            assert_eq!(3, at.count(ARROWS), "{logs} logs: {text}");
        });
    }
}

#[test]
fn credentials_are_never_banked_for_room() {
    let mut items = vec![
        item(item_id::SHORTBOW, 0, 0, 1),
        item(item_id::ROPE, 1, 1, 1),
        item(item_id::LOGS, 26, 26, 26),
        item(item_id::BRONZE_ARROWS, 0, 0, 50),
    ];
    let bot = pack(26, &[(ARROWS, 3)], &[]);
    with_plan(&bot, LoadoutSpec::of(items.clone()), |r| {
        assert!(matches!(r, PlanResult::NoRoute { .. }), "{}", describe_result(r));
    });

    items[1] = item(item_id::ROPE, 0, 0, 1);
    with_planned(&bot, LoadoutSpec::of(items), |route| {
        let text = describe(route);
        let leaving = crossing(route).and_then(|c| stop_before(route, c)).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(0, leaving.count(item_id::ROPE), "{text}");
        assert_eq!(1, leaving.count(item_id::SHORTBOW), "{text}");
    });
}

#[test]
fn stock_above_its_target_is_banked_for_room() {
    let mut items = pinned(27).requirements().to_vec();
    items[2] = item(item_id::LOGS, 25, 25, 27);
    with_planned(&pack(27, &[(ARROWS, 3)], &[]), LoadoutSpec::of(items), |route| {
        let text = describe(route);
        let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
        let leaving = stop_before(route, crossing).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(25, leaving.count(LOGS), "{text}");
        assert_eq!(2, hop_pack(route, crossing).empty_slots(), "{text}");
        assert_eq!(25, arrival(route).count(LOGS), "{text}");
    });
}

#[test]
fn a_stop_that_draws_the_arrows_also_makes_the_chains_room() {
    with_planned(&pack(28, &[], &[(ARROWS, 10)]), LoadoutSpec::any(), |route| {
        let text = describe(route);
        let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
        assert!(stop_before(route, crossing).is_some(), "{text}");
        assert_eq!(3, hop_pack(route, crossing).count(ARROWS), "exactly the fare: {text}");
        assert_eq!(
            2,
            hop_pack(route, crossing).empty_slots(),
            "the cloth's slot and the lit stack's beside the arrows: {text}"
        );
    });
}

#[test]
fn a_pack_filling_target_gives_way_to_the_chains_room() {
    let bot = pack(0, &[], &[(item_id::SHARK, 100), (ARROWS, 10)]);
    for bank_when_full in [false, true] {
        with_planned(&bot, sharks(1, 28, bank_when_full), |route| {
            let text = describe(route);
            let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
            let leaving = stop_before(route, crossing).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(3, hop_pack(route, crossing).count(ARROWS), "{text}");
            assert_eq!(2, hop_pack(route, crossing).empty_slots(), "{text}");
            assert_eq!(
                30 - 2 - 1 - 2,
                leaving.count(item_id::SHARK),
                "bow, rope, arrows, room, bankWhenFull {bank_when_full}: {text}"
            );
        });
    }
}

#[test]
fn a_min_that_leaves_no_room_has_no_route() {
    let bot = pack(0, &[], &[(item_id::SHARK, 100), (ARROWS, 10)]);
    with_plan(&bot, sharks(26, 28, false), |r| {
        assert!(matches!(r, PlanResult::NoRoute { .. }), "{}", describe_result(r));
    });
    with_planned(&bot, sharks(25, 28, false), |_| {});
}

#[test]
fn the_room_is_read_off_the_pack_the_stop_leaves_with_its_fares() {
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let carried = HashMap::from([(item_id::SHORTBOW, 1), (item_id::ROPE, 1), (item_id::COINS, 300), (LOGS, 1)]);
    let quests: HashMap<i32, i32> = QuestId::VALUES.iter().map(|q| (q.id(), -1)).collect();
    let bot = InputsProbeBot::new(
        coleslaw,
        &HashMap::new(),
        &carried,
        &HashSet::new(),
        &HashMap::from([(item_id::SHARK, 100), (ARROWS, 10), (item_id::COINS, 100_000)]),
        &quests,
        CacheValues::empty().clone(),
    );
    let mut items = sharks(1, 28, true).requirements().to_vec();
    items.push(item(item_id::COINS, 0, 300, 25_000));
    let request = PlanRequest {
        account: &bot,
        from: DRAYNOR,
        dest: IBAN_TEMPLE.into(),
        loadout: LoadoutSpec::new(items, true, false, 0, false),
        policy: NavPolicy::default_policy().clone(),
    };
    let result = real_defs::pathfinder_of(real_defs::COLESLAW).nav().plan(&request).expect("a plan");
    let PlanResult::Planned(route) = &result else {
        panic!("no route: {}", describe_result(&result));
    };
    let text = describe(route);
    let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
    assert_eq!(2, hop_pack(route, crossing).empty_slots(), "{text}");
    assert_eq!(0, hop_pack(route, crossing).count(LOGS), "{text}");
}

#[test]
fn carried_arrows_still_get_the_chains_room_at_a_stop_the_food_forces() {
    let bot = pack(0, &[(ARROWS, 10)], &[(item_id::SHARK, 100)]);
    for names_arrows in [true, false] {
        let mut items = sharks(1, 28, false).requirements().to_vec();
        if names_arrows {
            items.push(item(item_id::BRONZE_ARROWS, 0, 0, 50));
        }
        with_planned(&bot, LoadoutSpec::of(items), |route| {
            let text = describe(route);
            let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
            let leaving = stop_before(route, crossing).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(2, hop_pack(route, crossing).empty_slots(), "names arrows {names_arrows}: {text}");
            assert_eq!(30 - 2 - 1 - 2, leaving.count(item_id::SHARK), "names arrows {names_arrows}: {text}");
        });
    }
}

#[test]
fn the_room_shares_the_slots_a_lowered_min_reserves() {
    let bot = pack(0, &[], &[(item_id::SHARK, 100), (ARROWS, 10)]);
    let mut items = sharks(25, 28, false).requirements().to_vec();
    items.push(item(item_id::LAW_RUNE, 1, 1, 1));
    let loadout = LoadoutSpec::of(items);
    assert_eq!(1, loadout.reachable(bot.inventory(), bot.bank(), real_defs::server_data()).reserve, "the premise");
    with_planned(&bot, loadout, |route| {
        let text = describe(route);
        let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
        assert_eq!(2, hop_pack(route, crossing).empty_slots(), "{text}");
        let leaving = stop_before(route, crossing).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(25, leaving.count(item_id::SHARK), "{text}");
    });
}

fn sharks(min: i32, target: i32, bank_when_full: bool) -> LoadoutSpec {
    LoadoutSpec::new(
        vec![
            item(item_id::SHORTBOW, 1, 1, 1),
            item(item_id::ROPE, 1, 1, 1),
            Requirement::Pool(Pool::new(vec![item_id::SHARK, item_id::CAKE], min, target, target)),
        ],
        bank_when_full,
        false,
        0,
        false,
    )
}

#[test]
fn a_stack_of_arrows_still_wants_two_slots() {
    with_planned(&pack(25, &[(ARROWS, 50)], &[]), pinned(25), |route| {
        let text = describe(route);
        let crossing = crossing(route).unwrap_or_else(|| panic!("the crossing: {text}"));
        assert!(stop_before(route, crossing).is_none(), "{text}");
        assert_eq!(2, hop_pack(route, crossing).empty_slots(), "{text}");
        assert_eq!(&BTreeMap::from([(ARROWS, 3)]), hop_fare(route, crossing), "{text}");
        assert_eq!(47, arrival(route).count(ARROWS), "{text}");
    });

    with_plan(&pack(26, &[(ARROWS, 50)], &[]), pinned(26), |r| {
        assert!(matches!(r, PlanResult::NoRoute { .. }), "{}", describe_result(r));
    });
}

#[test]
fn the_gate_opens_on_the_room_the_chain_wants_from_its_start() {
    let bridge = the_crossing();
    for free in 0..=3 {
        let bot = pack(30 - 3 - free, &[(ARROWS, 3)], &[]);
        assert_eq!(free, bot.inventory().empty_slots(), "the premise");
        let wanted = old_bridge::room_wanted(bot.inventory());
        assert_eq!(old_bridge::PEAK_ROOM, wanted);
        assert_eq!(
            free >= wanted,
            bridge.prereq().test(&RouteContext::new(&bot, NavPolicy::default_policy(), real_defs::server_data())),
            "{free} free"
        );
    }
}

#[test]
fn room_wanted_is_the_rest_of_the_chains_peak() {
    let mut checked = 0;
    for arrow_stack in [3, 50] {
        for lit in 0..old_bridge::LIT_ARROWS {
            for link in 0..3 {
                let wrapped = if link == 2 { 1 } else { 0 };
                let arrows = arrow_stack - lit - wrapped;
                let mut extra = Vec::new();
                if arrows > 0 {
                    extra.push((ARROWS, arrows));
                }
                if lit > 0 {
                    extra.push((LIT, lit));
                }
                if link == 1 {
                    extra.push((CLOTH, 1));
                }
                if wrapped > 0 {
                    extra.push((WRAPPED, 1));
                }
                let least = least_room(lit, link == 1, wrapped == 1, arrows);
                assert_eq!(
                    least,
                    old_bridge::room_wanted(pack(0, &extra, &[]).inventory()),
                    "lit {lit}, link {link}, arrows {arrows}"
                );
                checked += 1;
            }
        }
    }
    assert_eq!(18, checked);
    assert_eq!(0, old_bridge::room_wanted(pack(0, &[(LIT, 3)], &[]).inventory()), "done");
}

fn least_room(lit: i32, cloth: bool, wrapped: bool, arrows: i32) -> i32 {
    let mut free = 0;
    loop {
        if completes(free, lit, cloth, wrapped, arrows) {
            return free;
        }
        free += 1;
    }
}

// One link at a time, furthest first: the fire turns the wrapped arrow lit, freeing its slot once a lit stack exists;
// the wrap turns cloth and arrow into a wrapped arrow, freeing the arrows' slot with the last of them; a new cloth
// needs a free slot.
fn completes(mut free: i32, mut lit: i32, mut cloth: bool, mut wrapped: bool, mut arrows: i32) -> bool {
    while lit < old_bridge::LIT_ARROWS {
        if wrapped {
            wrapped = false;
            free += if lit > 0 { 1 } else { 0 };
            lit += 1;
        } else if cloth {
            cloth = false;
            arrows -= 1;
            free += if arrows == 0 { 1 } else { 0 };
            wrapped = true;
        } else if free < 1 {
            return false;
        } else {
            free -= 1;
            cloth = true;
        }
    }
    true
}

#[test]
fn the_crossing_spends_its_three_arrows() {
    let bridge = the_crossing();
    assert_eq!(vec![Consumed::new(item_id::BRONZE_ARROWS, 3)], bridge.consumes(&pack(20, &[(ARROWS, 50)], &[])));
    assert_eq!(
        vec![Consumed::new(item_id::BRONZE_ARROWS, 3)],
        bridge.consumes(&pack(20, &[], &[(ARROWS, 50)])),
        "banked: the arrows a stop draws"
    );
    assert_eq!(
        vec![Consumed::new(item_id::IRON_ARROWS, 3)],
        bridge.consumes(&pack(20, &[(item_id::IRON_ARROWS, 5)], &[(ARROWS, 50)])),
        "carried first"
    );
}

fn the_crossing() -> Box<dyn Transport> {
    for t in old_bridge::for_world(real_defs::server_data(), "OLD_BRIDGE") {
        if transport::downcast::<UndergroundPassOldBridgeTransport>(t.as_ref()).is_some() {
            return t;
        }
    }
    panic!("the premise: the world places the old bridge");
}

fn item(id: i32, min: i64, target: i64, max: i64) -> Requirement {
    Requirement::Item(Item::new(id, min, target, max, false))
}

fn pack(logs: i32, extra: &[(i32, i32)], bank: &[(i32, i32)]) -> Snapshot<'static> {
    let env = real_defs::server_data();
    let mut items = HashMap::from([(item_id::SHORTBOW, 1), (item_id::ROPE, 1)]);
    if logs > 0 {
        items.insert(LOGS, logs);
    }
    items.extend(extra.iter().copied());
    let mut quests: HashMap<i32, i32> = QuestId::VALUES.iter().map(|q| (q.id(), 0)).collect();
    quests.insert(QuestId::BIOHAZARD.id(), -1);
    quests.insert(QuestId::UNDERGROUND_PASS.id(), 2); // the stage the crossing asks for
    let bank: HashMap<i32, i32> = bank.iter().copied().collect();
    let holdings = InputsProbeBot::new(
        env,
        &HashMap::new(),
        &items,
        &HashSet::new(),
        &bank,
        &quests,
        CacheValues::empty().clone(),
    );
    Snapshot::new(
        env,
        holdings.shared_inventory(),
        holdings.shared_bank(),
        holdings.shared_stats(),
        holdings.shared_quests(),
        ARDOUGNE,
    )
}

fn pinned(logs: i64) -> LoadoutSpec {
    LoadoutSpec::of(vec![
        item(item_id::SHORTBOW, 1, 1, 1),
        item(item_id::ROPE, 1, 1, 1),
        item(item_id::LOGS, logs, logs, logs),
        item(item_id::BRONZE_ARROWS, 0, 0, 50),
    ])
}

fn with_plan(bot: &Snapshot<'static>, loadout: LoadoutSpec, check: impl FnOnce(&PlanResult<'_>)) {
    let request = PlanRequest {
        account: bot,
        from: bot.pos(),
        dest: PAST_BRIDGE.into(),
        loadout,
        policy: NavPolicy::default_policy().clone(),
    };
    check(&real_defs::pathfinder().nav().plan(&request).expect("a plan"));
}

fn with_planned(bot: &Snapshot<'static>, loadout: LoadoutSpec, check: impl FnOnce(&Route<'_>)) {
    with_plan(bot, loadout, |r| match r {
        PlanResult::Planned(route) => check(route),
        other => panic!("no route: {}", describe_result(other)),
    });
}

/// The index of the route's first old-bridge crossing.
fn crossing(route: &Route<'_>) -> Option<usize> {
    route
        .steps
        .iter()
        .position(|s| matches!(s, Step::Hop { transport, .. } if transport.starts_with("UNDERGROUND_PASS_OLD_BRIDGE")))
}

/// What the last bank stop before step `hop` leaves with.
fn stop_before<'s, 'r>(route: &'s Route<'r>, hop: usize) -> Option<&'s Pack<'r>> {
    route.steps[..hop].iter().rev().find_map(|s| match s {
        Step::BankStop { leaving, .. } => Some(leaving),
        _ => None,
    })
}

fn hop_pack<'s, 'r>(route: &'s Route<'r>, hop: usize) -> &'s Pack<'r> {
    route.steps[hop].pack()
}

fn hop_fare<'s>(route: &'s Route<'_>, hop: usize) -> &'s BTreeMap<i32, i64> {
    match &route.steps[hop] {
        Step::Hop { fare, .. } => fare,
        _ => unreachable!("a hop"),
    }
}

fn arrival<'s, 'r>(route: &'s Route<'r>) -> &'s Pack<'r> {
    match route.steps.last() {
        Some(Step::Arrive { pack, .. }) => pack,
        _ => panic!("a route ends arriving: {}", describe(route)),
    }
}
