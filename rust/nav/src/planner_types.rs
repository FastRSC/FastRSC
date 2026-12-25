//! `openrsc.nav.Planner`'s nested types. Java's `Planner` interface has one implementation here, the
//! [`Engine`](crate::engine::Engine), which callers take directly.

use std::fmt;
use std::sync::Arc;

use fastrsc_game_data::geometry::{Rect, targetable};
use fastrsc_game_data::world::ChunkBox;

use crate::engine::danger_field::DangerField;
use crate::travel_time::TravelTime;

/// What a walk is charged for the danger of each tile it enters, in deci-ticks (`Planner.DangerCharge`). Java compares
/// a charge with its `NONE` by identity; here [`DangerCharge::NONE`] is the one charge without a function.
#[derive(Clone)]
pub struct DangerCharge(Option<Arc<dyn Fn(i32, i32) -> i32 + Send + Sync>>);

impl DangerCharge {
    /// Nothing charged anywhere.
    pub const NONE: DangerCharge = DangerCharge(None);

    pub fn of(f: impl Fn(i32, i32) -> i32 + Send + Sync + 'static) -> DangerCharge {
        DangerCharge(Some(Arc::new(f)))
    }

    /// `danger::penaltyAt`.
    pub fn of_field(danger: Arc<DangerField>) -> DangerCharge {
        DangerCharge::of(move |x, y| danger.penalty_at(x, y))
    }

    pub fn at(&self, x: i32, y: i32) -> i32 {
        match &self.0 {
            None => 0,
            Some(f) => f(x, y),
        }
    }

    /// Whether this is [`DangerCharge::NONE`] (Java's `== DangerCharge.NONE`).
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }
}

impl fmt::Debug for DangerCharge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_none() { "DangerCharge.NONE" } else { "DangerCharge" })
    }
}

/// The tiles where an aggressor would pick the walker (`Planner.Exposure`). Never a cost: a follower breaks ties by it.
pub trait Exposure: Send + Sync {
    fn at(&self, x: i32, y: i32) -> bool;

    fn any_in(&self, b: Rect) -> bool;

    /// Whether this is [`NO_EXPOSURE`] (Java's `== Exposure.NONE`).
    fn is_none(&self) -> bool {
        false
    }
}

/// `Exposure.NONE`.
pub struct NoExposure;

impl Exposure for NoExposure {
    fn at(&self, _x: i32, _y: i32) -> bool {
        false
    }

    fn any_in(&self, _b: Rect) -> bool {
        false
    }

    fn is_none(&self) -> bool {
        true
    }
}

pub static NO_EXPOSURE: NoExposure = NoExposure;

/// The landscape objects a [`nearest`](crate::engine::Engine::nearest) query may answer besides its live targets:
/// every placement of `kind` whose id is in `ids`, except those `except` holds live and those whose key
/// ([`StaticTargets::scenery_key`], [`StaticTargets::boundary_key`]) is in `except_keys` (`Planner.StaticTargets`).
#[derive(Clone, Debug)]
pub struct StaticTargets {
    pub kind: targetable::Kind,
    pub ids: Vec<i32>,
    pub except: ChunkBox,
    pub except_keys: Vec<i64>,
}

impl StaticTargets {
    /// An error, Java's `IllegalArgumentException`, for a kind the landscape does not hold.
    pub fn new(
        kind: targetable::Kind,
        ids: Vec<i32>,
        except: ChunkBox,
        mut except_keys: Vec<i64>,
    ) -> Result<StaticTargets, String> {
        if kind != targetable::Kind::Scenery && kind != targetable::Kind::Boundary {
            return Err(format!("the landscape holds scenery and boundaries, not {}", kind_name(kind)));
        }
        except_keys.sort_unstable();
        Ok(StaticTargets { kind, ids, except, except_keys })
    }

    pub fn none(kind: targetable::Kind) -> Result<StaticTargets, String> {
        StaticTargets::new(kind, Vec::new(), ChunkBox::NONE, Vec::new())
    }

    pub fn scenery_key(x: i32, y: i32) -> i64 {
        ((x as i64) << 32) | (y as i64 & 0xFFFF_FFFF)
    }

    pub fn boundary_key(x: i32, y: i32, dir: i32) -> i64 {
        ((x as i64) << 32) | (((y & 0xFF_FFFF) as i64) << 8) | (dir & 0xFF) as i64
    }

    pub fn excepts(&self, x: i32, y: i32, dir: i32) -> bool {
        if self.except.is_live(x, y) {
            return true;
        }
        let key = if self.kind == targetable::Kind::Scenery {
            Self::scenery_key(x, y)
        } else {
            Self::boundary_key(x, y, dir)
        };
        !self.except_keys.is_empty() && self.except_keys.binary_search(&key).is_ok()
    }
}

/// What [`nearest`](crate::engine::Engine::nearest) chose: `live`, its index into the live goals, or -1 and the
/// landscape object `(id, x, y, dir)`; and the estimate to it (`Planner.Nearest`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nearest {
    pub live: i32,
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub dir: i32,
    pub time: TravelTime,
}

/// Java's `Targetable.Kind` constant name.
fn kind_name(kind: targetable::Kind) -> &'static str {
    match kind {
        targetable::Kind::Npc => "NPC",
        targetable::Kind::Player => "PLAYER",
        targetable::Kind::PlayerTrade => "PLAYER_TRADE",
        targetable::Kind::PlayerUse => "PLAYER_USE",
        targetable::Kind::Scenery => "SCENERY",
        targetable::Kind::Boundary => "BOUNDARY",
        targetable::Kind::Ground => "GROUND",
        targetable::Kind::NpcSpawn => "NPC_SPAWN",
    }
}
