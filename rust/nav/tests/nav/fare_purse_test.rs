//! `FarePurseTest`.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult, Step, bank_stop_manifest};

use crate::plan_accounts::{account, bank, pack, quests_done, stats};
use crate::real_defs;

const SHILO: Point = Point::of(393, 837);

/// A bank stop never withdraws more of a fare than the account owns.
#[test]
fn fares_come_out_of_one_stock() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let ardougne = Area::Rect(Rect::of(555, 537, 559, 541));
    let account = account(env, pack(&[]), bank(&[(item_id::COINS, 515)]), stats(70), quests_done(), SHILO);
    // Real gates, not bypassed: the cart's own gate, carrying its 500, draws the first grant.
    let policy = NavPolicy::default_policy().clone();
    let request =
        PlanRequest { account: &account, from: SHILO, dest: Dest::Area(ardougne), loadout: LoadoutSpec::any(), policy };
    let r = pf.nav().plan(&request).expect("a plan");
    if let PlanResult::Planned(route) = r {
        for step in &route.steps {
            if let Step::BankStop { pack, leaving, .. } = step {
                for (&item, &target) in &bank_stop_manifest(pack, leaving).withdraw {
                    let owned = pack.count(item) + account.bank().count(item);
                    assert!(target <= owned, "withdraws {target} {item} of {owned}");
                }
            }
            if let Step::Hop { transport, fare, pack, .. } = step {
                for (&id, &n) in fare {
                    assert!(pack.count(id) >= n, "{transport} fare {n} of {id} unpaid");
                }
            }
        }
    }
}
