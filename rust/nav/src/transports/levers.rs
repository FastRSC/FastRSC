//! `openrsc.nav.transports.Levers`.

use std::sync::OnceLock;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::transport::Transport;
use crate::transports::spec::every_placement::{Placed, every_scenery};
use crate::transports::spec::object_teleport::{menu_object, object};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;

/// The teleport levers. The server matches each lever by its id alone and sends it to one fixed tile, so each constant
/// is every placement of its id, named by tile.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L115>.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Levers {
    // Refused on a non-members world.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L35
    LEVER_487,
    LEVER_488,
    LEVER_349,

    // The warning menu is skipped once "don't show this message again" was picked, so that answer comes first: one
    // menu per account.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L138
    LEVER_348,
}

const COST: i32 = 30;

/// The Java constructor `Levers(int objectId, Point landing)`.
fn lever(object_id: i32, landing: Point) -> Spec {
    every_scenery(object_id, move |p: &Placed| vec![object(object_id, p.x, p.z, landing.x, landing.y, COST)]).into()
}

/// The Java constructor `Levers(int objectId, Point landing, String note, String[]... menu)`.
fn menu_lever(object_id: i32, landing: Point, note: &'static str, menu: &'static [&'static [&'static str]]) -> Spec {
    every_scenery(object_id, move |p: &Placed| {
        vec![menu_object(object_id, p.x, p.z, landing.x, landing.y, COST, Some(note), menu)]
    })
    .into()
}

impl Levers {
    /// Ticks the lever's handler keeps the player busy after it lands them, waiting before its teleport bubble: a
    /// packet read on any of them is dropped.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L115-L157>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/player/ScriptContext.java#L397-L419>.
    pub const BUSY_TICKS_AFTER_LANDING: i32 = 1;

    pub const VALUES: &'static [Levers] = &[Levers::LEVER_487, Levers::LEVER_488, Levers::LEVER_349, Levers::LEVER_348];

    /// The tile the lever teleports the player to.
    pub fn landing(&self) -> Point {
        match self {
            Levers::LEVER_487 => Point::of(567, 3330),
            Levers::LEVER_488 => Point::of(282, 3019),
            Levers::LEVER_349 => Point::of(621, 596),
            Levers::LEVER_348 => Point::of(180, 128),
        }
    }

    fn specs() -> &'static [Spec] {
        static SPECS: OnceLock<Vec<Spec>> = OnceLock::new();
        SPECS.get_or_init(|| {
            vec![
                lever(487, Levers::LEVER_487.landing()),
                lever(488, Levers::LEVER_488.landing()),
                lever(349, Levers::LEVER_349.landing()),
                menu_lever(
                    348,
                    Levers::LEVER_348.landing(),
                    "deep wilderness — confirm menu",
                    &[&["don't show"], &["brave"]],
                ),
            ]
        })
    }
}

impl TransportDef for Levers {
    fn name(&self) -> &'static str {
        match self {
            Levers::LEVER_487 => "LEVER_487",
            Levers::LEVER_488 => "LEVER_488",
            Levers::LEVER_349 => "LEVER_349",
            Levers::LEVER_348 => "LEVER_348",
        }
    }

    fn spec(&self) -> Spec {
        Levers::specs()[*self as usize].clone()
    }

    fn registry(&self) -> Registry {
        Registry::Levers
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for l in Levers::VALUES {
        out.extend(l.expand(env));
    }
    out
}
