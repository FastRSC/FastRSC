//! `Pathfinder`: the transport registry and the planner over it, for one world. Build one per world with
//! [`Pathfinder::load`] and share it. Java's walker kit (`HostedWalkerKit`) is the walker's and is not built here.

use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, OnceLock};

use fastrsc_game_data::server_data::ServerData;

use crate::cache::NavCaches;
use crate::eligibility::eligibility_inputs::Kind;
use crate::eligibility::skill_breakpoints::SkillBreakpoints;
use crate::engine::cluster_graph::Transports;
use crate::engine::{Engine, NavInputs};
use crate::log;
use crate::transports::{all_transports, banks};

const LOG: &str = "openrsc.nav.Pathfinder";

pub struct Pathfinder<'a> {
    env: &'a ServerData,
    transports: Transports,
    nav: Engine<'a>,
    pub(crate) all_eligible: OnceLock<Arc<crate::probe::nav_probe::AllEligible>>,
}

impl<'a> Pathfinder<'a> {
    /// Derives the transport registry from `env`'s landscape and definitions and builds the planner over it. Slow:
    /// build once and pass it around. An error where Java's engine throws.
    pub fn load(env: &'a ServerData, caches: NavCaches) -> Result<Pathfinder<'a>, String> {
        let t0 = std::time::Instant::now();
        let transports = all_transports::default_registry(env);
        let inputs = NavInputs { server_data: env, transports: Arc::clone(&transports), banks: banks::on(env), caches };
        let nav = Engine::new(inputs)?;
        log::info(LOG, || {
            format!("Pathfinder: engine loaded over {} transports in {}ms", transports.len(), t0.elapsed().as_millis())
        });
        Ok(Pathfinder { env, transports, nav, all_eligible: OnceLock::new() })
    }

    pub fn server_data(&self) -> &'a ServerData {
        self.env
    }

    /// The transports the planner plans with, in registry order.
    pub fn transports(&self) -> &Transports {
        &self.transports
    }

    pub fn nav(&self) -> &Engine<'a> {
        &self.nav
    }

    /// The item ids any transport's gate reads, ascending.
    pub fn eligibility_item_ids(&self) -> Vec<i32> {
        self.gate_ids(&[Kind::CARRIED_AT_LEAST, Kind::WEARING, Kind::NOT_CARRYING])
    }

    /// The quest ids any transport's gate reads, ascending.
    pub fn eligibility_quest_ids(&self) -> Vec<i32> {
        self.gate_ids(&[Kind::QUEST_AT_LEAST, Kind::QUEST_COMPLETE, Kind::QUEST_EQUALS])
    }

    fn gate_ids(&self, kinds: &[Kind]) -> Vec<i32> {
        let mut ids = BTreeSet::new();
        for spec in self.transports.iter() {
            for f in spec.prereq().facts() {
                if kinds.contains(&f.kind) {
                    ids.insert(f.item_id);
                }
            }
        }
        ids.into_iter().collect()
    }

    /// Per skill, the levels at which some transport's gate changes its answer.
    pub fn skill_breakpoints(&self) -> SkillBreakpoints {
        let mut seen = HashSet::new();
        let mut facts = Vec::new();
        for t in self.transports.iter() {
            for f in t.prereq().facts() {
                if seen.insert(f.clone()) {
                    facts.push(f.clone());
                }
            }
        }
        SkillBreakpoints::of(&facts)
    }

    /// Every named family of items some gate asks for ("a pickaxe"), the most-asked first.
    pub fn item_groups(&self) -> Vec<ItemGroup> {
        let mut out: Vec<ItemGroup> = Vec::new();
        for t in self.transports.iter() {
            for part in t.prereq().named_parts() {
                match out.iter_mut().find(|g| g.label == part.description()) {
                    Some(g) => g.transports += 1,
                    None => out.push(ItemGroup {
                        label: part.description().to_owned(),
                        item_ids: part.inputs().item_ids(),
                        transports: 1,
                    }),
                }
            }
        }
        // A stable sort, as Java's `List.sort`: equal counts keep first-asked order.
        out.sort_by_key(|g| std::cmp::Reverse(g.transports));
        out
    }
}

/// A named family of items a gate accepts any one of; `transports` is how many transports ask for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemGroup {
    pub label: String,
    pub item_ids: Vec<i32>,
    pub transports: i32,
}
