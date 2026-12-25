//! `openrsc.nav.transports.Portals`.

use std::sync::Arc;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::rows::{RowOption, carrying, note, only_in, quest_complete, to, when};
use crate::transports::spec::scripted_climb::anywhere;
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;
use crate::transports::spec::world_gate::feature;

registry_enum! {
    /// The Runecraft portals, declared only on worlds with Runecraft switched on: each Mysterious Ruins into its
    /// altar's room, each altar room's exit back beside its ruins, the chaos altar maze's fixed portals and the rune
    /// stone mine's exit. Each handler matches its portal by id alone, so each row is every placement of its id.
    ///
    /// The maze's other portals land on a random tile of a fixed set, and the death and blood altar exits on
    /// (0, 0), so they are not declared.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/ExitPortal.java#L82>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/ExitPortal.java#L121>.
    pub enum Portals: Registry::Portals {
        MYSTERIOUS_RUINS_AIR => ruins(
            scenery_id::MYSTERIOUS_RUINS_AIR,
            985,
            19,
            item_id::AIR_TALISMAN,
            item_id::CURSED_AIR_TALISMAN,
            item_id::ENFEEBLED_AIR_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_MIND => ruins(
            scenery_id::MYSTERIOUS_RUINS_MIND,
            934,
            14,
            item_id::MIND_TALISMAN,
            item_id::CURSED_MIND_TALISMAN,
            item_id::ENFEEBLED_MIND_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_WATER => ruins(
            scenery_id::MYSTERIOUS_RUINS_WATER,
            986,
            63,
            item_id::WATER_TALISMAN,
            item_id::CURSED_WATER_TALISMAN,
            item_id::ENFEEBLED_WATER_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_EARTH => ruins(
            scenery_id::MYSTERIOUS_RUINS_EARTH,
            934,
            70,
            item_id::EARTH_TALISMAN,
            item_id::CURSED_EARTH_TALISMAN,
            item_id::ENFEEBLED_EARTH_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_FIRE => ruins(
            scenery_id::MYSTERIOUS_RUINS_FIRE,
            887,
            26,
            item_id::FIRE_TALISMAN,
            item_id::CURSED_FIRE_TALISMAN,
            item_id::ENFEEBLED_FIRE_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_BODY => ruins(
            scenery_id::MYSTERIOUS_RUINS_BODY,
            893,
            71,
            item_id::BODY_TALISMAN,
            item_id::CURSED_BODY_TALISMAN,
            item_id::ENFEEBLED_BODY_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_COSMIC => ruins(
            scenery_id::MYSTERIOUS_RUINS_COSMIC,
            839,
            26,
            item_id::COSMIC_TALISMAN,
            item_id::CURSED_COSMIC_TALISMAN,
            item_id::ENFEEBLED_COSMIC_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_CHAOS => ruins(
            scenery_id::MYSTERIOUS_RUINS_CHAOS,
            826,
            90,
            item_id::CHAOS_TALISMAN,
            item_id::CURSED_CHAOS_TALISMAN,
            item_id::ENFEEBLED_CHAOS_TALISMAN,
            &[],
        ),
        MYSTERIOUS_RUINS_NATURE => ruins(
            scenery_id::MYSTERIOUS_RUINS_NATURE,
            787,
            29,
            item_id::NATURE_TALISMAN,
            item_id::CURSED_NATURE_TALISMAN,
            item_id::ENFEEBLED_NATURE_TALISMAN,
            &[],
        ),
        /// Never passes: imbuing makes no law talisman.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/skills/runecraft/Runecraft.java#L83>.
        MYSTERIOUS_RUINS_LAW => ruins(
            scenery_id::MYSTERIOUS_RUINS_LAW,
            790,
            69,
            item_id::LAW_TALISMAN,
            item_id::CURSED_LAW_TALISMAN,
            item_id::ENFEEBLED_LAW_TALISMAN,
            &[note("no law talisman can be made: imbuing has no law rune recipe")],
        ),

        PORTAL_AIR_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_AIR_ALTAR, to(305, 594), &[]))),
        PORTAL_MIND_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_MIND_ALTAR, to(298, 441), &[]))),
        PORTAL_WATER_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_WATER_ALTAR, to(148, 683), &[]))),
        PORTAL_EARTH_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_EARTH_ALTAR, to(63, 467), &[]))),
        PORTAL_FIRE_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_FIRE_ALTAR, to(53, 634), &[]))),
        PORTAL_BODY_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_BODY_ALTAR, to(260, 502), &[]))),
        PORTAL_COSMIC_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_COSMIC_ALTAR, to(104, 3566), &[]))),
        PORTAL_CHAOS_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_CHAOS_ALTAR, to(236, 376), &[]))),
        PORTAL_NATURE_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_NATURE_ALTAR, to(393, 803), &[]))),
        PORTAL_LAW_ALTAR => runecraft(Arc::new(anywhere(scenery_id::PORTAL_LAW_ALTAR, to(410, 537), &[]))),

        PORTAL_CHAOS_MAZE1 => runecraft(Arc::new(anywhere(scenery_id::PORTAL_CHAOS_MAZE1, to(835, 71), &[]))),
        PORTAL_CHAOS_MAZE2 => runecraft(Arc::new(anywhere(scenery_id::PORTAL_CHAOS_MAZE2, to(825, 76), &[]))),
        PORTAL_CHAOS_MAZE3 => runecraft(Arc::new(anywhere(scenery_id::PORTAL_CHAOS_MAZE3, to(842, 55), &[]))),
        PORTAL_CHAOS_MAZE4 => runecraft(Arc::new(anywhere(scenery_id::PORTAL_CHAOS_MAZE4, to(819, 51), &[]))),
        PORTAL_CHAOS_MAZE5 => runecraft(Arc::new(anywhere(scenery_id::PORTAL_CHAOS_MAZE5, to(859, 51), &[]))),

        /// The mine's exit lands beside Aubury when [`Portals::ESSENCE_ENTRANCE`] is 0 and in the Wizards' Tower
        /// basement when it is 1. With the key unset the server lands beside Aubury, but both arms here stay closed.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/ExitPortal.java#L89>.
        PORTAL_RAW_ESSENCE_MINE_VARROCK => runecraft(Arc::new(anywhere(
            scenery_id::PORTAL_RAW_ESSENCE_MINE,
            to(101, 523),
            &[when(Prereq::all(&[
                Prereq::fact(Fact::cache_int_at_least(Portals::ESSENCE_ENTRANCE, 0)),
                Prereq::not_fact(Fact::cache_int_at_least(Portals::ESSENCE_ENTRANCE, 1)),
            ]))],
        ))),
        PORTAL_RAW_ESSENCE_MINE_WIZARDS_TOWER => runecraft(Arc::new(anywhere(
            scenery_id::PORTAL_RAW_ESSENCE_MINE,
            to(222, 3517),
            &[when(Prereq::all(&[
                Prereq::fact(Fact::cache_int_at_least(Portals::ESSENCE_ENTRANCE, 1)),
                Prereq::not_fact(Fact::cache_int_at_least(Portals::ESSENCE_ENTRANCE, 2)),
            ]))],
        ))),
    }
}

impl Portals {
    /// The server's cache key for which wizard teleported the player into the rune stone mine: 0 Aubury,
    /// 1 Sedridor. Each teleport overwrites it and the mine's exit removes it.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/quests/members/RuneMysteries.java#L88>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/quests/members/RuneMysteries.java#L353>.
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/ExitPortal.java#L95>.
    pub const ESSENCE_ENTRANCE: &'static str = "essence_entrance";

    /// The rune stone mine's bounds, in tiles, inclusive.
    pub const MINE_X_MIN: i32 = 672;
    pub const MINE_X_MAX: i32 = 719;
    pub const MINE_Z_MIN: i32 = 0;
    pub const MINE_Z_MAX: i32 = 47;
}

pub fn in_rune_stone_mine(x: i32, z: i32) -> bool {
    (Portals::MINE_X_MIN..=Portals::MINE_X_MAX).contains(&x) && (Portals::MINE_Z_MIN..=Portals::MINE_Z_MAX).contains(&z)
}

fn runecraft(spec: Spec) -> Spec {
    only_in(feature(Feature::Runecraft), spec)
}

/// Every placement of `ruins`, into its altar's room: the server takes any of the altar's three talismans unnoted,
/// only shown, and Rune Mysteries complete.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/skills/runecraft/Runecraft.java#L239>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/skills/runecraft/Runecraft.java#L392>.
fn ruins(
    ruins: i32,
    dest_x: i32,
    dest_z: i32,
    talisman: i32,
    cursed: i32,
    enfeebled: i32,
    options: &[RowOption],
) -> Spec {
    let mut all = options.to_vec();
    all.push(when(Prereq::all(&[
        Prereq::any(&[carrying(talisman, 1), carrying(cursed, 1), carrying(enfeebled, 1)]),
        quest_complete(QuestId::RUNE_MYSTERIES),
    ])));
    runecraft(Arc::new(anywhere(ruins, to(dest_x, dest_z), &all)))
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for p in Portals::VALUES {
        out.extend(p.expand(env));
    }
    out
}
