//! `Route`, `PlanRequest` and `PlanResult`: a planned trip as the things to do on the way, the question it answers,
//! and the answer.

use std::collections::{BTreeMap, BTreeSet};

use fastrsc_account_data::container::NoteForm;
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};

use crate::loadout_spec::{LoadoutSpec, Manifest, Pack};
use crate::nav_policy::NavPolicy;

/// A planned trip as the sequence of things to do on the way, not a tile path: walk across a seam, take a hop, stop at
/// a bank, arrive. Between steps the follower finds its own way. `steps` end with an [`Step::Arrive`];
/// `total_cost_deci` is how long the trip takes; `debits` is per item what the trip's hops consume in all.
#[derive(Clone)]
pub struct Route<'a> {
    pub steps: Vec<Step<'a>>,
    pub total_cost_deci: i32,
    pub debits: BTreeMap<i32, i64>,
}

/// One thing to do on the way. Every step carries the pack the planner projects for it.
#[derive(Clone)]
pub enum Step<'a> {
    /// Cross from one cluster of the planner's map into the next anywhere on `span`.
    Cross { span: Rect, pack: Pack<'a> },
    /// Take `transport` from `entry` to `landing`; `fare` is what it consumes, `wears` what its crossing checks is
    /// worn, `pack` what is held on the way to it, gate items worn.
    Hop {
        transport: String,
        entry: Point,
        landing: Point,
        fare: BTreeMap<i32, i64>,
        wears: BTreeSet<i32>,
        pack: Pack<'a>,
    },
    /// Bank at `bank`: arrive with `pack`, leave with `leaving`.
    BankStop { bank: Point, pack: Pack<'a>, leaving: Pack<'a> },
    /// Arrive in `target` holding `pack`; for an any-of request, the option chosen.
    Arrive { target: Area, pack: Pack<'a> },
}

impl<'a> Step<'a> {
    /// What the account holds while it makes this step.
    pub fn pack(&self) -> &Pack<'a> {
        match self {
            Step::Cross { pack, .. }
            | Step::Hop { pack, .. }
            | Step::BankStop { pack, .. }
            | Step::Arrive { pack, .. } => pack,
        }
    }
}

/// A bank stop's manifest: the difference between `pack` and `leaving`. Each item whose count rises is withdrawn to
/// its leaving count, each whose count falls is deposited to it, and each worn on leaving but not on arriving is
/// equipped.
pub fn bank_stop_manifest(pack: &Pack<'_>, leaving: &Pack<'_>) -> Manifest {
    let mut seen: Vec<i32> = Vec::new();
    for s in leaving.slots().iter().chain(pack.slots()) {
        if !seen.contains(&s.item) {
            seen.push(s.item);
        }
    }
    let mut m = Manifest::default();
    for id in seen {
        let before = pack.count_form(NoteForm::UNNOTED, id);
        let after = leaving.count_form(NoteForm::UNNOTED, id);
        if after > before {
            m.withdraw.insert(id, after);
        } else if after < before {
            m.deposit.insert(id, after);
        }
        let noted_after = leaving.count_form(NoteForm::NOTED, id);
        if noted_after != pack.count_form(NoteForm::NOTED, id) {
            m.notes.insert(id, noted_after);
        }
        if leaving.is_equipped(id) && !pack.is_equipped(id) {
            m.equip.insert(id);
        }
    }
    m
}

/// One question for the planner: take `account`, standing on `from`, to `dest`, arriving with a pack `loadout`
/// accepts, under `policy`.
pub struct PlanRequest<'r> {
    pub account: &'r dyn AccountFacts,
    pub from: Point,
    pub dest: Dest,
    pub loadout: LoadoutSpec,
    pub policy: NavPolicy,
}

/// The planner's answer. `NoRoute` covers both a destination nothing reaches for this account and one whose every
/// route the loadout rules out; `limit` names the planner's own search limit that ended the search, when one did.
pub enum PlanResult<'a> {
    Planned(Route<'a>),
    NoRoute { limit: Option<String> },
}

/// A walk: the seams between the planner's map clusters it crosses, in order, and how long it takes in deci-ticks.
/// The seams are empty for a walk a local search from the start finds. Java's leg also carries a note its planner
/// keeps for itself, which no walk here sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leg {
    pub crossings: Vec<Rect>,
    pub deci: i32,
}

impl Leg {
    pub fn new(crossings: Vec<Rect>, deci: i32) -> Leg {
        Leg { crossings, deci }
    }
}
