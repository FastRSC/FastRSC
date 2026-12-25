//! `NavDangerExport`: the planner's danger penalty per tile for an account of one combat level, as the map's danger
//! layer shows it.

use std::sync::Arc;

use fastrsc_account_data::container::{MutableBank, MutableInventory};
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::MutableQuests;
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{FLOOR_HEIGHT, WIDTH};

use crate::engine::Engine;
use crate::engine::danger_field::DangerField;
use crate::nav_policy::{DangerAvoidance, NavPolicy};
use crate::pathfinder::Pathfinder;

pub struct NavDangerExport<'p> {
    nav: &'p Engine<'p>,
    combat_level: i32,
    /// The field `nav.danger_at` reads for the export's account, resolved once (`Engine::danger_field_of`).
    danger: Arc<DangerField>,
}

/// One floor's danger as parallel columns, one row per tile with a penalty above zero: `z` is floor-local, `v` the raw
/// penalty and `ceiling` the [`NavDangerExport::raw_ceiling`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FloorTiles {
    pub floor: i32,
    pub combat_level: i32,
    pub ceiling: i32,
    pub x: Vec<i32>,
    pub z: Vec<i32>,
    pub v: Vec<i32>,
}

impl<'p> NavDangerExport<'p> {
    /// An export for an account of `combat_level`, or of the lowest level above it that equal melee stats reach; when
    /// none does, of an account with every skill at 99. An error where the planner's resolution fails.
    pub fn build(pathfinder: &'p Pathfinder<'p>, combat_level: i32) -> Result<NavDangerExport<'p>, String> {
        let facts = facts_at_combat_level(pathfinder.server_data(), combat_level);
        let nav = pathfinder.nav();
        let danger = nav.danger_field_of(&facts, &NavPolicy::default_policy().with_danger(DangerAvoidance::ON))?;
        Ok(NavDangerExport { nav, combat_level, danger })
    }

    pub fn combat_level(&self) -> i32 {
        self.combat_level
    }

    /// The raw penalty at tile `(x, abs_z)`, `abs_z` counting every floor; 0 for none.
    pub fn raw_penalty_at(&self, x: i32, abs_z: i32) -> i32 {
        self.danger.raw_penalty_at(x, abs_z)
    }

    /// The largest raw penalty any tile can carry, for normalising a gradient.
    pub fn raw_ceiling(&self) -> i32 {
        self.nav.danger_ceiling()
    }

    pub fn tiles(&self, floor: i32) -> FloorTiles {
        let floor_base = floor * FLOOR_HEIGHT;
        let (mut x, mut z, mut v) = (Vec::new(), Vec::new(), Vec::new());
        for z_local in 0..FLOOR_HEIGHT {
            for tx in 0..WIDTH {
                let p = self.raw_penalty_at(tx, floor_base + z_local);
                if p <= 0 {
                    continue;
                }
                x.push(tx);
                z.push(z_local);
                v.push(p);
            }
        }
        FloorTiles { floor, combat_level: self.combat_level, ceiling: self.raw_ceiling(), x, z, v }
    }
}

fn snapshot<'d>(defs: &'d ServerData, stats: &mut MutableStats) -> Snapshot<'d> {
    Snapshot::new(
        defs,
        MutableInventory::new().snapshot(),
        MutableBank::new().snapshot(),
        stats.snapshot(),
        MutableQuests::default().snapshot(),
        Point::of(0, 0),
    )
}

pub fn facts_at_combat_level(defs: &ServerData, cl: i32) -> Snapshot<'_> {
    let mut stats = MutableStats::default();
    for base in 1..=99 {
        // Combat level only rises with the melee stats, so the first base that reaches cl is the lowest.
        for sk in [Skill::ATTACK, Skill::DEFENSE, Skill::STRENGTH, Skill::HITS] {
            stats.set_skill(sk as i32, base, base, 0);
        }
        let probe = snapshot(defs, &mut stats);
        if probe.stats().combat_level() >= cl {
            return probe;
        }
    }
    let mut maxed = MutableStats::default();
    for sk in Skill::VALUES {
        maxed.set_skill(sk as i32, 99, 99, 0);
    }
    snapshot(defs, &mut maxed)
}
