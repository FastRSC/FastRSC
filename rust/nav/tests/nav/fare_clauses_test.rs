//! `FareClausesTest`: a fare is its clauses: what each spends while its condition holds over the account, summed.

use std::collections::{HashMap, HashSet};
use std::panic;

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::charge::Charge;
use fastrsc_nav::eligibility::eligibility_inputs::Fact;
use fastrsc_nav::eligibility::prereq::Prereq;
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::transport::{self, Consumed, Fare, Transport};
use fastrsc_nav::transports::al_kharid_gate_transport::AlKharidGateTransport;
use fastrsc_nav::transports::baxtorian_statue_transport::{self as statue, BaxtorianStatueTransport};
use fastrsc_nav::transports::nightshade_pickup_transport::NightshadePickupTransport;
use fastrsc_nav::transports::viyeldi_rope_down_transport::{self as rope_down, ViyeldiRopeDownTransport};

use crate::real_defs;

#[test]
fn the_clauses_that_hold_are_summed_per_id_in_the_order_named() {
    let t = Clauses {
        fares: vec![
            Fare::always(Consumed::new(item_id::COINS, 5)),
            Fare::new(Prereq::fact(Fact::carried_at_least(item_id::ROPE, 1)), Consumed::new(item_id::ROPE, 1)),
            Fare::always(Consumed::of_charge(Charge::DRAGONSTONE_AMULET, 1)),
            Fare::always(Consumed::new(item_id::COINS, 2)),
        ],
    };
    assert_eq!(
        vec![Consumed::new(item_id::COINS, 7), Consumed::of_charge(Charge::DRAGONSTONE_AMULET, 1)],
        t.consumes(&account(&HashMap::new(), &HashMap::new(), CacheValues::empty().clone()))
    );
    assert_eq!(
        vec![
            Consumed::new(item_id::COINS, 7),
            Consumed::new(item_id::ROPE, 1),
            Consumed::of_charge(Charge::DRAGONSTONE_AMULET, 1),
        ],
        t.consumes(&account(&HashMap::from([(item_id::ROPE, 1)]), &HashMap::new(), CacheValues::empty().clone()))
    );
}

#[test]
fn a_condition_may_not_read_the_policy() {
    for f in [Fact::teleport_spells_allowed(), Fact::teleport_jewellery_allowed()] {
        let built = panic::catch_unwind(|| Fare::new(Prereq::fact(f.clone()), Consumed::new(item_id::COINS, 1)));
        assert!(built.is_err(), "{f}");
    }
}

#[test]
fn the_al_kharid_toll_is_ten_coins_until_prince_ali_is_at_stage_three() {
    let toll = AlKharidGateTransport::toll_westward();
    let ten = vec![Consumed::new(item_id::COINS, 10)];
    let at = |stage: i32| {
        toll.consumes(&account(
            &HashMap::new(),
            &HashMap::from([(QuestId::PRINCE_ALI_RESCUE.id(), stage)]),
            CacheValues::empty().clone(),
        ))
    };
    assert_eq!(ten, at(0));
    assert_eq!(ten, at(2));
    assert_eq!(Vec::<Consumed>::new(), at(3));
    assert_eq!(Vec::<Consumed>::new(), at(-1));
    assert!(AlKharidGateTransport::free_westward().fares().is_empty());
}

#[test]
fn the_statue_spends_a_rune_for_each_stand_still_without_one() {
    let statue = only::<BaxtorianStatueTransport>();
    let mut placed: HashMap<String, bool> = HashMap::new();
    for &stand in statue::STANDS {
        placed.insert(statue::cache_key(stand, item_id::AIR_RUNE), true);
    }
    placed.insert(statue::cache_key(statue::STANDS[0], item_id::WATER_RUNE), true);
    let cache = CacheValues::new(placed, HashMap::new());
    assert_eq!(
        vec![Consumed::new(item_id::WATER_RUNE, 5), Consumed::new(item_id::EARTH_RUNE, 6)],
        statue.consumes(&account(&HashMap::new(), &HashMap::new(), cache.clone()))
    );
    for &rune in statue::RUNES {
        let spent: i64 = statue
            .consumes(&account(&HashMap::new(), &HashMap::new(), cache.clone()))
            .iter()
            .filter(|c| c.id == rune)
            .map(|c| c.count)
            .sum();
        assert_eq!(statue::missing(&cache, rune) as i64, spent, "{}", item_id::name_by_id(rune).unwrap_or_default());
    }
}

#[test]
fn the_rope_down_spends_a_rope_only_until_the_beam_is_tied() {
    let roping: Vec<&dyn Transport> = real_defs::pathfinder_of(real_defs::COLESLAW)
        .transports()
        .iter()
        .map(|t| t.as_ref())
        .filter(|t| transport::downcast::<ViyeldiRopeDownTransport>(*t).is_some() && !t.fares().is_empty())
        .collect();
    assert!(!roping.is_empty(), "a world that keeps post-quest regions open ties the rope");
    for t in roping {
        assert_eq!(
            vec![Consumed::new(item_id::ROPE, 1)],
            t.consumes(&account(&HashMap::new(), &HashMap::new(), CacheValues::empty().clone()))
        );
        let tied = CacheValues::new(HashMap::from([(rope_down::BEAM_KEY.to_string(), true)]), HashMap::new());
        assert_eq!(
            Vec::<Consumed>::new(),
            t.consumes(&account(&HashMap::new(), &HashMap::new(), tied)),
            "{}",
            t.name()
        );
    }
}

#[test]
fn a_dragonstone_rub_spends_one_charge_and_no_item() {
    let rubs: Vec<&dyn Transport> = real_defs::pathfinder()
        .transports()
        .iter()
        .map(|t| t.as_ref())
        .filter(|t| t.name().starts_with("DRAGONSTONE_AMULET_"))
        .collect();
    let names: Vec<&str> = rubs.iter().map(|t| t.name()).collect();
    assert_eq!(4, rubs.len(), "{names:?}");
    for t in rubs {
        assert_eq!(
            vec![Consumed::of_charge(Charge::DRAGONSTONE_AMULET, 1)],
            t.consumes(&account(
                &HashMap::from([(item_id::CHARGED_DRAGONSTONE_AMULET, 1)]),
                &HashMap::new(),
                CacheValues::empty().clone()
            )),
            "{}",
            t.name()
        );
    }
}

/// The pickup needs a slot for the nightshade, carried one or not, and spends none: the guard's is the one it takes.
#[test]
fn the_nightshade_pickup_wants_room_for_one_and_has_no_fare() {
    let pickups: Vec<&dyn Transport> = real_defs::pathfinder_of(real_defs::COLESLAW)
        .transports()
        .iter()
        .map(|t| t.as_ref())
        .filter(|t| transport::downcast::<NightshadePickupTransport>(*t).is_some())
        .collect();
    assert!(!pickups.is_empty());
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let quests = HashMap::from([(QuestId::WATCHTOWER.id(), -1)]);
    let carrying = HashMap::from([(item_id::NIGHTSHADE, 1)]);
    let full = HashMap::from([(item_id::LOGS, 30)]);
    for t in pickups {
        assert!(t.fares().is_empty(), "{}", t.name());
        assert!(passes(t, coleslaw, &HashMap::new(), &quests), "{}", t.name());
        assert!(passes(t, coleslaw, &carrying, &quests), "one carried still picks up: {}", t.name());
        assert!(!passes(t, coleslaw, &full, &quests), "no room: {}", t.name());
    }
}

/// `t.prereq().test(ctx(env, pack, quests))`.
fn passes(t: &dyn Transport, env: &ServerData, pack: &HashMap<i32, i32>, quests: &HashMap<i32, i32>) -> bool {
    let a = InputsProbeBot::new(
        env,
        &HashMap::new(),
        pack,
        &HashSet::new(),
        &HashMap::new(),
        quests,
        CacheValues::empty().clone(),
    );
    t.prereq().test(&RouteContext::new(&a, NavPolicy::default_policy(), env))
}

fn only<T: Transport>() -> &'static dyn Transport {
    real_defs::pathfinder()
        .transports()
        .iter()
        .map(|t| t.as_ref())
        .find(|t| transport::downcast::<T>(*t).is_some())
        .unwrap_or_else(|| panic!("{}", std::any::type_name::<T>()))
}

fn account(pack: &HashMap<i32, i32>, quests: &HashMap<i32, i32>, cache: CacheValues) -> InputsProbeBot<'static> {
    InputsProbeBot::new(
        real_defs::server_data(),
        &HashMap::new(),
        pack,
        &HashSet::new(),
        &HashMap::new(),
        quests,
        cache,
    )
}

struct Clauses {
    fares: Vec<Fare>,
}

impl Transport for Clauses {
    fn is_entry(&self, _x: i32, _y: i32) -> bool {
        false
    }

    fn entries(&self) -> Vec<Point> {
        Vec::new()
    }

    fn destination_from(&self, from: Point) -> Point {
        from
    }

    fn cost(&self) -> i32 {
        0
    }

    fn name(&self) -> &str {
        "CLAUSES"
    }

    fn fares(&self) -> Vec<Fare> {
        self.fares.clone()
    }
}
