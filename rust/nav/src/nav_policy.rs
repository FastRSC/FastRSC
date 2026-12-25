//! `openrsc.nav.NavPolicy`.

use std::collections::HashMap;
use std::sync::OnceLock;

use fastrsc_account_data::stats::{Skill, Stats};

use crate::bank_site::{self, BankSite};
use crate::berth_policy::BerthPolicy;
use crate::transport_ref::TransportRef;

/// The caller's choices for a plan, beside the account's own facts. A policy is a value: equal policies plan alike,
/// and the planner caches by value.
///
/// `cost_overrides` maps a transport key to its cost in deci-ticks, or [`NavPolicy::PROHIBITIVE`] or
/// [`NavPolicy::LIFTED`]; built with [`NavPolicy::cost`], [`NavPolicy::prohibit`] and [`NavPolicy::lift`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavPolicy {
    pub danger: DangerAvoidance,
    /// Whether routes may cast teleport spells.
    pub teleport_spells: bool,
    /// Whether routes may rub teleport jewellery.
    pub teleport_jewellery: bool,
    pub cost_overrides: HashMap<String, i32>,
    /// Whether every transport's gate is taken as passed; see [`NavPolicy::with_all_eligible`].
    pub assume_all_eligible: bool,
    /// Whether a follower should steer round skulled players; the planner does not read it.
    pub avoid_skulled: bool,
    /// Which NPCs a follower keeps its distance from.
    pub berth: BerthPolicy,
}

/// Which accounts' routes are charged for the danger they walk through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DangerAvoidance {
    /// None.
    OFF,
    /// Every account.
    ON,
    /// An account whose base Defense is at most [`NavPolicy::DANGER_MAX_DEFENSE`]. An NPC that aggroes a sturdier
    /// account costs it a short fight, which is not worth a detour.
    WEAK_ACCOUNTS,
}

impl DangerAvoidance {
    pub fn of(avoid: bool) -> DangerAvoidance {
        if avoid { DangerAvoidance::ON } else { DangerAvoidance::OFF }
    }
}

impl NavPolicy {
    /// The highest base Defense [`DangerAvoidance::WEAK_ACCOUNTS`] charges for danger.
    pub const DANGER_MAX_DEFENSE: i32 = 40;

    /// A cost override that keeps routes off the transport altogether.
    pub const PROHIBITIVE: i32 = i32::MAX;

    /// A cost override that opens the transport whatever its gate says, at its own cost; see [`NavPolicy::lift`].
    pub const LIFTED: i32 = i32::MIN;

    /// Java's canonical constructor: `None` for `danger`, `cost_overrides` and `berth` takes the
    /// [`NavPolicy::default_policy`] value.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        danger: Option<DangerAvoidance>,
        teleport_spells: bool,
        teleport_jewellery: bool,
        cost_overrides: Option<HashMap<String, i32>>,
        assume_all_eligible: bool,
        avoid_skulled: bool,
        berth: Option<BerthPolicy>,
    ) -> NavPolicy {
        NavPolicy {
            danger: danger.unwrap_or(DangerAvoidance::WEAK_ACCOUNTS),
            teleport_spells,
            teleport_jewellery,
            cost_overrides: cost_overrides.unwrap_or_default(),
            assume_all_eligible,
            avoid_skulled,
            berth: berth.unwrap_or_else(BerthPolicy::all),
        }
    }

    /// Without skulled-player avoidance, berthing every NPC ([`BerthPolicy::all`]).
    pub fn new(
        danger: DangerAvoidance,
        teleport_spells: bool,
        teleport_jewellery: bool,
        cost_overrides: HashMap<String, i32>,
        assume_all_eligible: bool,
    ) -> NavPolicy {
        NavPolicy::of(
            Some(danger),
            teleport_spells,
            teleport_jewellery,
            Some(cost_overrides),
            assume_all_eligible,
            false,
            Some(BerthPolicy::all()),
        )
    }

    /// `NavPolicy.DEFAULT`.
    pub fn default_policy() -> &'static NavPolicy {
        static DEFAULT: OnceLock<NavPolicy> = OnceLock::new();
        DEFAULT.get_or_init(|| NavPolicy::new(DangerAvoidance::WEAK_ACCOUNTS, false, false, HashMap::new(), false))
    }

    /// Whether routes for an account of `stats` are charged for danger under this policy.
    pub fn charges_danger(&self, stats: &Stats) -> bool {
        match self.danger {
            DangerAvoidance::OFF => false,
            DangerAvoidance::ON => true,
            DangerAvoidance::WEAK_ACCOUNTS => stats.base_level(Skill::DEFENSE) <= NavPolicy::DANGER_MAX_DEFENSE,
        }
    }

    /// The policy an account of `stats` walks with: berthing only while its base Defense is at most
    /// [`NavPolicy::DANGER_MAX_DEFENSE`], the accounts an aggressive NPC can seriously hurt; past that it walks
    /// through.
    pub fn for_walker(&self, stats: &Stats) -> NavPolicy {
        if stats.base_level(Skill::DEFENSE) <= NavPolicy::DANGER_MAX_DEFENSE || !self.berth.berths_anything() {
            self.clone()
        } else {
            self.with_berth(BerthPolicy::none())
        }
    }

    pub fn with_danger(&self, choice: DangerAvoidance) -> NavPolicy {
        NavPolicy { danger: choice, ..self.clone() }
    }

    /// This policy with every transport's gate taken as passed, for asking what the best possible route is. Fares
    /// are still paid from the account's pack. Unlike an account that owns everything, it also opens gates that
    /// forbid carrying something or want a quest mid-way.
    pub fn with_all_eligible(&self) -> NavPolicy {
        NavPolicy { assume_all_eligible: true, ..self.clone() }
    }

    pub fn with_berth(&self, choice: BerthPolicy) -> NavPolicy {
        NavPolicy { berth: choice, ..self.clone() }
    }

    pub fn with_avoid_skulled(&self, avoid: bool) -> NavPolicy {
        NavPolicy { avoid_skulled: avoid, ..self.clone() }
    }

    pub fn with_teleport_jewellery(&self, allow: bool) -> NavPolicy {
        if allow == self.teleport_jewellery {
            return self.clone();
        }
        NavPolicy { teleport_jewellery: allow, ..self.clone() }
    }

    /// This policy with `transport` costing `cost` deci-ticks instead of its own; its price still weighs on top.
    /// Panics on a negative cost, or [`NavPolicy::PROHIBITIVE`].
    pub fn cost(&self, transport: &dyn TransportRef, cost: i32) -> NavPolicy {
        if cost < 0 || cost == NavPolicy::PROHIBITIVE {
            panic!(
                "cost {cost} for {} \u{2014} a cost is a non-negative price; use prohibit() to fence a transport out",
                transport.key()
            );
        }
        self.with_override(&transport.key(), cost)
    }

    /// This policy with a stop at `bank` costing `cost` deci-ticks instead of its own (`NavPolicy.cost(BankSite, int)`,
    /// apart by name as Rust has no overloads). An error, Java's `IllegalArgumentException`, for a cost
    /// [`bank_site::valid_cost`] refuses.
    pub fn cost_bank(&self, bank: &BankSite, cost: i32) -> Result<NavPolicy, String> {
        if !bank_site::valid_cost(cost) {
            return Err(format!("cost {cost} for {} \u{2014} {}", bank.name, bank_site::COST_RULE));
        }
        Ok(self.with_override(&bank.name, cost))
    }

    /// This policy with routes kept off `transport`.
    pub fn prohibit(&self, transport: &dyn TransportRef) -> NavPolicy {
        self.with_override(&transport.key(), NavPolicy::PROHIBITIVE)
    }

    /// This policy with `transport`'s gate taken as passed whatever the account's facts: the one-gate
    /// [`NavPolicy::with_all_eligible`], for asking whether that gate is what stands in a trip's way. A teleport the
    /// policy has not opted into stays shut, and a prohibit stays.
    pub fn lift(&self, transport: &dyn TransportRef) -> NavPolicy {
        let key = transport.key();
        if self.cost_overrides.get(&key) == Some(&NavPolicy::PROHIBITIVE) {
            return self.clone();
        }
        self.with_override(&key, NavPolicy::LIFTED)
    }

    fn with_override(&self, key: &str, value: i32) -> NavPolicy {
        let mut merged = self.cost_overrides.clone();
        merged.insert(key.to_string(), value);
        NavPolicy { cost_overrides: merged, ..self.clone() }
    }
}
