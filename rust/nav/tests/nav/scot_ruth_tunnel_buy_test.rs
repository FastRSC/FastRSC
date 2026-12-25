//! `ScotRuthTunnelBuyTest`: a trip the tunnel speeds buys it, funded from the bank; a bought tunnel is the free row.
//!
//! Java loads a pathfinder of its own over Coleslaw; this shares [`real_defs::pathfinder_of`]'s, which plans alike.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Step, bank_stop_manifest};
use fastrsc_nav::transports::scenery_crossings::SceneryCrossings;
use fastrsc_nav::transports::scot_ruth_tunnel_transport;
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::special_crossings::SpecialCrossings;

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const EDGEVILLE: Point = Point::of(217, 450);

const CHAOS_ALTAR: Point = Point::of(331, 215);

#[test]
fn a_trip_the_tunnel_speeds_buys_it_from_the_bank() {
    plan(250_000, false, LoadoutSpec::any(), |steps, text| {
        assert!(uses(steps, SpecialCrossings::SCOT_RUTH_TUNNEL_BUY.name()), "walked past the tunnel: {text}");
    });
}

#[test]
fn a_strict_loadout_withdraws_the_price_before_the_buy() {
    let no_coins = LoadoutSpec::of(vec![Requirement::Item(Item::new(item_id::BRONZE_AXE, 0, 0, 1, false))]);
    plan(scot_ruth_tunnel_transport::PRICE, false, no_coins, |steps, text| {
        let buy = index_of(steps, SpecialCrossings::SCOT_RUTH_TUNNEL_BUY.name());
        assert!(buy >= 0, "walked past the tunnel: {text}");
        let mut stop = None;
        for s in &steps[..buy as usize] {
            if let Step::BankStop { bank, pack, leaving } = s {
                stop = Some((*bank, bank_stop_manifest(pack, leaving)));
            }
        }
        let (bank, manifest) = stop.unwrap_or_else(|| panic!("no bank stop before the buy: {text}"));
        assert!(
            Point::chebyshev(bank.x, bank.y, EDGEVILLE.x, EDGEVILLE.y) <= 10,
            "funded away from the Edgeville bank: {bank:?}"
        );
        assert_eq!(
            Some(&(scot_ruth_tunnel_transport::PRICE as i64)),
            manifest.withdraw.get(&item_id::COINS),
            "the stop before the buy: {manifest}"
        );
    });
}

#[test]
fn too_few_coins_walks() {
    plan(scot_ruth_tunnel_transport::PRICE - 1, false, LoadoutSpec::any(), |steps, text| {
        assert!(!uses(steps, SpecialCrossings::SCOT_RUTH_TUNNEL_BUY.name()), "bought it short: {text}");
        assert!(!uses(steps, SceneryCrossings::SCOT_RUTH_TUNNEL_CHAOS_ALTAR.name()), "unbought tunnel: {text}");
    });
}

#[test]
fn a_bought_tunnel_is_the_free_row() {
    plan(250_000, true, LoadoutSpec::any(), |steps, text| {
        assert!(
            uses(steps, SceneryCrossings::SCOT_RUTH_TUNNEL_CHAOS_ALTAR.name()),
            "the bought tunnel went unused: {text}"
        );
        assert!(!uses(steps, SpecialCrossings::SCOT_RUTH_TUNNEL_BUY.name()), "bought it twice: {text}");
    });
}

/// Plans the trip and hands its steps, and their description, to `check`.
fn plan(banked_coins: i32, bought: bool, loadout: LoadoutSpec, check: impl FnOnce(&[Step<'_>], &str)) {
    // The tunnel exists only on a world with the custom quests.
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let account = InputsProbeBot::new(
        coleslaw,
        &HashMap::new(),
        &HashMap::new(),
        &HashSet::new(),
        &HashMap::from([(item_id::COINS, banked_coins)]),
        &HashMap::new(),
        CacheValues::new(HashMap::from([(scot_ruth_tunnel_transport::KEY.to_string(), bought)]), HashMap::new()),
    );
    let request = PlanRequest {
        account: &account,
        from: EDGEVILLE,
        dest: CHAOS_ALTAR.into(),
        loadout,
        policy: NavPolicy::default_policy().clone(),
    };
    match real_defs::pathfinder_of(real_defs::COLESLAW).nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => check(&route.steps, &describe(&route)),
        other => panic!("{}", describe_result(&other)),
    }
}

fn uses(steps: &[Step<'_>], transport: &str) -> bool {
    index_of(steps, transport) >= 0
}

fn index_of(steps: &[Step<'_>], transport: &str) -> i32 {
    for (i, s) in steps.iter().enumerate() {
        if let Step::Hop { transport: t, .. } = s
            && t.starts_with(transport)
        {
            return i as i32;
        }
    }
    -1
}
