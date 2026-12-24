//! Jagex's roaming square: in its build-110 data each NPC type has one wander radius, and a spawn roams its own tile
//! plus or minus it on both axes. A world spawn that starts on the tile of a 2001 spawn of its type roams Jagex's
//! square, as the recordings show, a deliberate deviation (design §2, U241).
//! A spawn 2001 did not have, of a type 2001 had by the name `NpcLocs.json` gives it, roams its own start plus or
//! minus its type's radius (`npc-wander-type-2001.tsv`), as the recordings show but for the types the table says no
//! to, a deliberate deviation (design §2, U247).
//! A spawn of a type 2001 lacked, whose NPCs keep a hard-edged range in the recordings, roams its own start plus or
//! minus the radius that range fits (`npc-wander-type-fit.tsv`), a deliberate deviation (design §2, U250).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::{NpcLoc, int, key, rows};

pub struct Wander2001;

const TYPE_RESOURCE: &str = "npc-wander-type-2001.tsv";
const FIT_RESOURCE: &str = "npc-wander-type-fit.tsv";

fn radius() -> &'static BTreeMap<i64, i32> {
    static RADIUS: OnceLock<BTreeMap<i64, i32>> = OnceLock::new();
    RADIUS.get_or_init(|| {
        let mut m = BTreeMap::new();
        for (_, f) in rows(crate::resource!("spawn/npc-wander-2001.tsv")) {
            m.insert(key(int(f[0]), int(f[1]), int(f[2])), int(f[3]));
        }
        m
    })
}

/// The radius of each type a table says yes to.
fn types(resource: &str, text: &'static str) -> BTreeMap<i32, i32> {
    let mut m = BTreeMap::new();
    for (line, f) in rows(text) {
        if f[3] == "yes" && m.insert(int(f[0]), int(f[1])).is_some() {
            panic!("{resource} lists a type twice: {line}");
        }
    }
    m
}

fn type_radius() -> &'static BTreeMap<i32, i32> {
    static TYPE_RADIUS: OnceLock<BTreeMap<i32, i32>> = OnceLock::new();
    TYPE_RADIUS.get_or_init(|| types(TYPE_RESOURCE, crate::resource!("spawn/npc-wander-type-2001.tsv")))
}

fn fit_radius() -> &'static BTreeMap<i32, i32> {
    static FIT_RADIUS: OnceLock<BTreeMap<i32, i32>> = OnceLock::new();
    FIT_RADIUS.get_or_init(|| types(FIT_RESOURCE, crate::resource!("spawn/npc-wander-type-fit.tsv")))
}

impl Wander2001 {
    /// The radius of the 2001 spawn of this type on this spawn's start tile, -1 when there is none.
    pub fn radius(loc: &NpcLoc) -> i32 {
        radius().get(&key(loc.id, loc.start_x, loc.start_y)).copied().unwrap_or(-1)
    }

    /// The 2001 radius of this spawn's type when the type's square is used at spawns 2001 lacks
    /// (`npc-wander-type-2001.tsv`), -1 when it is not.
    pub fn type_radius(loc: &NpcLoc) -> i32 {
        type_radius().get(&loc.id).copied().unwrap_or(-1)
    }

    /// The radius the recordings' hard-edged range fits for this spawn's type, a type 2001 lacked
    /// (`npc-wander-type-fit.tsv`), -1 when its range has no hard edge or the table does not list it.
    pub fn fit_radius(loc: &NpcLoc) -> i32 {
        fit_radius().get(&loc.id).copied().unwrap_or(-1)
    }

    /// The radius of the square [`Wander2001::r#box`] gives this spawn: the 2001 spawn's of its type on its start
    /// tile (U241), else its type's 2001 radius (U247), else the radius its type's hard-edged range fits (U250); -1
    /// when none.
    pub fn square_radius(loc: &NpcLoc) -> i32 {
        let mut r = Self::radius(loc);
        if r < 0 {
            r = Self::type_radius(loc);
        }
        if r < 0 { Self::fit_radius(loc) } else { r }
    }

    /// The spawn with Jagex's square for its box: its start plus or minus the radius of the 2001 spawn of its type on
    /// its start tile (U241), else of its type, a deliberate deviation (design §2, U247), else the radius its type's
    /// hard-edged range fits in the recordings, a deliberate deviation (design §2, U250); else the spawn as it is.
    pub fn r#box(loc: &NpcLoc) -> NpcLoc {
        let r = Self::square_radius(loc);
        if r < 0 {
            return *loc;
        }
        // The square stops at the map's edge, as rscsundae's does (npc.c:255-258); only a skeleton at 6,3395 reaches
        // it.
        NpcLoc {
            id: loc.id,
            start_x: loc.start_x,
            start_y: loc.start_y,
            min_x: 0.max(loc.start_x - r),
            max_x: loc.start_x + r,
            min_y: 0.max(loc.start_y - r),
            max_y: loc.start_y + r,
        }
    }
}
