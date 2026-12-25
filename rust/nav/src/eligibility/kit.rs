//! `openrsc.nav.eligibility.Kit`: item families a server check accepts any member of, each a [`Prereq::named`] gate,
//! so that a description reads "a pickaxe" rather than an or-chain of six items.
//!
//! Java's `static final Prereq` constants are functions of the same names, each built once; its item lists are
//! constant slices.

#![allow(non_snake_case)]

use std::sync::OnceLock;

use fastrsc_game_data::data::item_id;

use super::eligibility_inputs::Fact;
use super::prereq::Prereq;

fn once(cell: &'static OnceLock<Prereq>, build: fn() -> Prereq) -> Prereq {
    cell.get_or_init(build).clone()
}

/// Any pickaxe, best first. The server takes the best one the player carries and may use at its Mining level; that
/// level is not part of this gate.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/mining/Mining.java#L27>.
pub fn PICKAXE() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || {
        carrying_any(
            "a pickaxe",
            &[
                item_id::RUNE_PICKAXE,
                item_id::ADAMANTITE_PICKAXE,
                item_id::MITHRIL_PICKAXE,
                item_id::STEEL_PICKAXE,
                item_id::IRON_PICKAXE,
                item_id::BRONZE_PICKAXE,
            ],
        )
    })
}

/// Any woodcutting axe. The dragon battle axe is not one: the server's list leaves it out.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L91>.
pub fn AXE() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || {
        carrying_any(
            "an axe",
            &[
                item_id::BRONZE_AXE,
                item_id::IRON_AXE,
                item_id::STEEL_AXE,
                item_id::BLACK_AXE,
                item_id::MITHRIL_AXE,
                item_id::ADAMANTITE_AXE,
                item_id::RUNE_AXE,
                item_id::DRAGON_WOODCUTTING_AXE,
            ],
        )
    })
}

/// Bows and crossbows, strung ones first.
pub const BOW: &[i32] = &[
    item_id::DRAGON_CROSSBOW,
    item_id::DRAGON_LONGBOW,
    item_id::MAGIC_LONGBOW,
    item_id::MAGIC_SHORTBOW,
    item_id::YEW_LONGBOW,
    item_id::YEW_SHORTBOW,
    item_id::MAPLE_LONGBOW,
    item_id::MAPLE_SHORTBOW,
    item_id::WILLOW_LONGBOW,
    item_id::WILLOW_SHORTBOW,
    item_id::OAK_LONGBOW,
    item_id::OAK_SHORTBOW,
    item_id::LONGBOW,
    item_id::SHORTBOW,
    item_id::PHOENIX_CROSSBOW,
    item_id::CROSSBOW,
    item_id::UNSTRUNG_MAGIC_LONGBOW,
    item_id::UNSTRUNG_MAGIC_SHORTBOW,
    item_id::UNSTRUNG_YEW_LONGBOW,
    item_id::UNSTRUNG_YEW_SHORTBOW,
    item_id::UNSTRUNG_MAPLE_LONGBOW,
    item_id::UNSTRUNG_MAPLE_SHORTBOW,
    item_id::UNSTRUNG_WILLOW_LONGBOW,
    item_id::UNSTRUNG_WILLOW_SHORTBOW,
    item_id::UNSTRUNG_OAK_LONGBOW,
    item_id::UNSTRUNG_OAK_SHORTBOW,
    item_id::UNSTRUNG_LONGBOW,
    item_id::UNSTRUNG_SHORTBOW,
];

/// Any of [`BOW`]. The server's check passes any item whose name contains "bow", which every member does.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L151>.
pub fn BOW_GATE() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || carrying_any("a bow", BOW))
}

/// Every arrow stack, poisoned and headless ones included, cheapest first.
pub const ARROWS: &[i32] = &[
    item_id::BRONZE_ARROWS,
    item_id::HEADLESS_ARROWS,
    item_id::IRON_ARROWS,
    item_id::POISON_BRONZE_ARROWS,
    item_id::POISON_IRON_ARROWS,
    item_id::STEEL_ARROWS,
    item_id::POISON_STEEL_ARROWS,
    item_id::MITHRIL_ARROWS,
    item_id::POISON_MITHRIL_ARROWS,
    item_id::ADAMANTITE_ARROWS,
    item_id::POISON_ADAMANTITE_ARROWS,
    item_id::RUNE_ARROWS,
    item_id::POISON_RUNE_ARROWS,
    item_id::ICE_ARROWS,
    item_id::DRAGON_ARROWS,
    item_id::POISON_DRAGON_ARROWS,
];

/// A lit candle, lit black candle or lit torch.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TempleOfIkov.java#L477>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L210>.
pub fn LIT_LIGHT() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || {
        carrying_any("a lit light source", &[item_id::LIT_CANDLE, item_id::LIT_BLACK_CANDLE, item_id::LIT_TORCH])
    })
}

/// A knife or a melee weapon, for a web an item is used on.
///
/// See [`super::melee_weapons`].
pub fn WEB_CUTTER() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || {
        Prereq::named(
            "a knife or a melee weapon",
            Prereq::any(&[
                Prereq::fact(Fact::carried_at_least(item_id::KNIFE, 1)),
                Prereq::fact(Fact::carrying_melee_weapon()),
            ]),
        )
    })
}

/// The facts of [`WEB_CUTTER`] under the name a world where webs are clicked deserves: there
/// [`super::melee_weapons`] counts every main-hand item, staves and bows included.
pub fn WEB_CUTTER_ANY_WEAPON() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || {
        Prereq::named(
            "a knife or any weapon",
            Prereq::any(&[
                Prereq::fact(Fact::carried_at_least(item_id::KNIFE, 1)),
                Prereq::fact(Fact::carrying_melee_weapon()),
            ]),
        )
    })
}

/// What the Cooking Guild door asks to be worn, on a world that has the cooking cape.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L719>.
pub fn CHEF_GEAR() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || wearing_any("a chef's hat or cooking cape", &[item_id::CHEFS_HAT, item_id::COOKING_CAPE]))
}

/// [`CHEF_GEAR`] on a world without the cooking cape.
pub fn CHEFS_HAT() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || wearing_any("a chef's hat", &[item_id::CHEFS_HAT]))
}

/// What the Crafting Guild door asks to be worn, on a world that has the crafting cape.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L696>.
pub fn CRAFTING_GEAR() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || wearing_any("a brown apron or crafting cape", &[item_id::BROWN_APRON, item_id::CRAFTING_CAPE]))
}

/// [`CRAFTING_GEAR`] on a world without the crafting cape.
pub fn BROWN_APRON() -> Prereq {
    static CELL: OnceLock<Prereq> = OnceLock::new();
    once(&CELL, || wearing_any("a brown apron", &[item_id::BROWN_APRON]))
}

fn carrying_any(label: &str, ids: &[i32]) -> Prereq {
    let parts: Vec<Prereq> = ids.iter().map(|&id| Prereq::fact(Fact::carried_at_least(id, 1))).collect();
    Prereq::named(label, Prereq::any(&parts))
}

fn wearing_any(label: &str, ids: &[i32]) -> Prereq {
    let parts: Vec<Prereq> = ids.iter().map(|&id| Prereq::fact(Fact::wearing(id))).collect();
    Prereq::named(label, Prereq::any(&parts))
}
