//! `CarolPartyStairsTest`: an observed closure blocks the party room, and an invitation reopens it.
//!
//! Java loads a pathfinder of its own over Coleslaw; this shares [`real_defs::pathfinder_of`]'s, which plans alike.

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::container::{MutableInventory, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::MutableQuests;
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult};

use crate::real_defs;
use crate::route_steps::describe_result;

#[test]
fn observed_closure_blocks_the_party_room_and_invitation_reopens_it() {
    let env = real_defs::server_data_of(real_defs::COLESLAW);
    let pathfinder = real_defs::pathfinder_of(real_defs::COLESLAW);
    let from = Point::of(318, 546);
    let to = Point::of(320, 1490);
    assert!(!env.collision_map().fully_blocked(from.x, from.y), "stairs entry must be walkable");
    assert!(!env.collision_map().fully_blocked(to.x, to.y), "party destination must be walkable");
    let mut stats = MutableStats::new();
    for skill in Skill::VALUES {
        stats.set_skill(skill as i32, 70, 70, 0);
    }
    // An unobserved flag counts as open: only a closure the bot has seen blocks the stairs.
    let all_flags: [HashMap<String, bool>; 3] = [
        HashMap::from([("carol.partyAccess".to_string(), false)]),
        HashMap::from([("carol.partyAccess".to_string(), true)]),
        HashMap::new(),
    ];
    for flags in all_flags {
        let account = Snapshot::with_cache_values(
            env,
            MutableInventory::new().snapshot(),
            bank::empty(),
            stats.snapshot(),
            MutableQuests::new().snapshot(),
            from,
            Arc::new(CacheValues::new(flags.clone(), HashMap::new())),
        );
        let request = PlanRequest {
            account: &account,
            from,
            dest: to.into(),
            loadout: LoadoutSpec::any(),
            policy: NavPolicy::default_policy().clone(),
        };
        let result = pathfinder.nav().plan(&request).expect("a plan");
        if *flags.get("carol.partyAccess").unwrap_or(&true) {
            assert!(matches!(result, PlanResult::Planned(_)), "flags={flags:?}, result={}", describe_result(&result));
        } else {
            assert!(
                matches!(result, PlanResult::NoRoute { .. }),
                "flags={flags:?}, result={}",
                describe_result(&result)
            );
        }
    }
}
