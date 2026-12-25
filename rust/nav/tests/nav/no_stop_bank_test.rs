//! `NoStopBankTest`.

use std::collections::HashMap;

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::quest::Quests;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route};
use fastrsc_nav::transports::banks;

use crate::plan_accounts::{account, bank, pack, stats};
use crate::real_defs;
use crate::route_steps::{describe, describe_result, stop_of};

const IN_THE_GUILD: Point = Point::of(559, 459);

fn plan(account: &dyn AccountFacts, goal: Dest) -> Route<'_> {
    let request = PlanRequest {
        account,
        from: account.pos(),
        dest: goal,
        loadout: LoadoutSpec::new(
            vec![Requirement::Item(Item::new(item_id::BRONZE_LONG_SWORD, 1, 1, 1, false))],
            false,
            true,
            0,
            false,
        ),
        policy: NavPolicy::new(DangerAvoidance::OFF, false, false, HashMap::new(), false),
    };
    match real_defs::pathfinder_of(real_defs::COLESLAW).nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("plans: {}", describe_result(&other)),
    }
}

#[test]
fn a_woodcutter_in_the_guild_banks_at_seers_not_at_mc_grubors_chest() {
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    assert!(Location::BankWoodcuttingGuild.exists_in(coleslaw), "Coleslaw has the chest");
    let seers = Location::BankSeers.point();
    let woodcutter = account(
        coleslaw,
        pack(&[]),
        bank(&[(item_id::BRONZE_LONG_SWORD, 1), (item_id::COINS, 50_000)]),
        stats(99),
        Quests::empty(),
        IN_THE_GUILD,
    );

    let back = plan(&woodcutter, Dest::from(IN_THE_GUILD));
    assert_eq!(seers, stop_of(&back), "a trip from the guild back to it banks at Seers: {}", describe(&back));

    let any = plan(&woodcutter, banks::any(coleslaw));
    assert_eq!(seers, stop_of(&any), "the nearest bank from the guild is Seers: {}", describe(&any));
}
