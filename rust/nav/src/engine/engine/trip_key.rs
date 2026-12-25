//! `Engine.tripKey` and what it is made of (`Engine.java:2716`, `3456`-`3482`, `3634`-`3672`).

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::stats::{Skill, Stats};
use fastrsc_game_data::geometry::{AnyOf, Area, Dest};

use super::Engine;
use crate::loadout_spec::LoadoutSpec;
use crate::nav_policy::NavPolicy;
use crate::route::PlanRequest;

/// What a plan is a function of besides its start tile (`Engine.TripKey`): two requests with equal keys plan the
/// same trip from wherever they start.
///
/// Java compares the request's inventory, bank and quests by identity, and holds them while the key lives. Here the
/// key keeps their addresses only, as it may outlive the request it was made from: a container freed and another
/// made at its address would compare equal to it.
#[derive(Clone, Debug)]
pub struct TripKey {
    inventory: usize,
    bank: usize,
    quests: usize,
    level_rungs: Vec<i32>,
    cache_values: CacheValues,
    policy: NavPolicy,
    dest: KeyDest,
    loadout: LoadoutSpec,
}

impl PartialEq for TripKey {
    /// `TripKey.equals`: `PlanKey.matches` with the start tiles made one.
    fn eq(&self, k: &TripKey) -> bool {
        self.inventory == k.inventory
            && self.bank == k.bank
            && self.quests == k.quests
            && self.policy == k.policy
            && self.dest == k.dest
            && self.loadout == k.loadout
            && self.level_rungs == k.level_rungs
            && self.cache_values == k.cache_values
    }
}

/// The destination of a request a key is made for: one that is a value.
#[derive(Clone, Debug, PartialEq, Eq)]
enum KeyDest {
    Area(Area),
    AnyOf(AnyOf),
}

fn address<T: ?Sized>(r: &T) -> usize {
    std::ptr::from_ref(r).cast::<()>() as usize
}

impl Engine<'_> {
    /// What `request`'s answer depends on besides its start tile; none for a start off the map or a destination that
    /// is no value. Java also returns none for a pack or bank that is not frozen: every Rust inventory and bank is.
    pub fn trip_key(&self, request: &PlanRequest<'_>) -> Option<TripKey> {
        let from = request.from;
        if !self.map.in_bounds(from.x, from.y) {
            return None;
        }
        let dest = match &request.dest {
            Dest::Area(a) => KeyDest::Area(*a),
            Dest::AnyOf(a) => KeyDest::AnyOf(a.clone()),
            Dest::Targetable(_) => return None,
        };
        let account = request.account;
        Some(TripKey {
            inventory: address(account.inventory()),
            bank: address(account.bank()),
            quests: address(account.quests()),
            level_rungs: self.level_rungs(account.stats(), &request.policy),
            cache_values: account.cache_values().clone(),
            policy: request.policy.clone(),
            dest,
            loadout: request.loadout.clone(),
        })
    }

    fn level_rungs(&self, stats: &Stats, policy: &NavPolicy) -> Vec<i32> {
        let mut rungs = self.skill_breakpoints.rungs(stats, 2);
        rungs[0] = if policy.charges_danger(stats) { self.danger_map.rung_of(stats.combat_level()) + 1 } else { 0 };
        rungs[1] = self.skill_breakpoints.current_rung(Skill::HITS, stats.base_level(Skill::HITS));
        rungs
    }
}
