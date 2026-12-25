//! `openrsc.nav.transports.LadderSpecials`.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use fastrsc_account_data::quest::QuestId::{DWARF_CANNON, FISHING_CONTEST, SEA_SLUG, WATCHTOWER};
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::paramaya_dormitory_transport;
use crate::transports::spec::bespoke::bespoke;
use crate::transports::spec::every_placement::every_scenery;
use crate::transports::spec::only_in::OnlyIn;
use crate::transports::spec::rows::{
    answers, cache, cache_at_least, carrying, costs, level, not_quest_at_least, not_quest_complete, note, only_in,
    quest_at_least, quest_complete, to, when,
};
use crate::transports::spec::scripted_climb::{Placement, ScriptedClimb, anywhere, column_ladder, ladder};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec;
use crate::transports::spec::world_gate::feature;

registry_enum! {
    /// The ladders, stairs, trapdoors and cave mouths whose server handler does something other than the default
    /// climb: a branch of the default ladder handler, or a quest plugin that takes the object over. A constant whose
    /// handler tests the object's tile is declared on that tile; one that matches the id alone is every placement of
    /// it.
    ///
    /// The default handler runs its first few branches (lair, 629, 621, lava forge, 41) before the object's
    /// teleport-point override and the rest after it.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L111>.
    pub enum LadderSpecials: Registry::LadderSpecials {
        /// Down for anyone whose cache holds the miniquest's key at any value; it is set to 0 when the miniquest
        /// starts.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L64>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/minigames/DwarfRescue.java#L57>.
        DWARVEN_MINE_LAVA_FORGE => only_in(
            feature(Feature::CustomQuests),
            ladder(223, 271, 3340, to(329, 3419), &[when(cache_at_least("miniquest_dwarf_youth_rescue", 0))]),
        ),
        LAVA_FORGE_DWARVEN_MINE => only_in(feature(Feature::CustomQuests), ladder(5, 329, 3418, to(271, 3339), &[])),

        STAIRS_UP_629 => Arc::new(anywhere(629, to(576, 3580), &[])),
        STAIRS_UP_621 => Arc::new(anywhere(621, to(606, 3556), &[])),

        /// A member of the order climbs at any Prayer level; anyone else joins on the spot with current Prayer 31.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L178>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L186>.
        PRAYER_GUILD_LADDER => ladder(
            198,
            251,
            468,
            to(251, 1411),
            &[when(Prereq::any(&[cache("prayer_guild"), level(Skill::PRAYER, 31)])), answers(&["join"])],
        ),
        /// Needs current Mining 60.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L210>.
        MINING_GUILD_LADDER => ladder(223, 274, 566, to(274, 3397), &[when(level(Skill::MINING, 60))]),

        /// The server lands the player on a random tile of the 5 by 5 square around the declared landing.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L228>.
        BLACK_HOLE_LADDER => Arc::new(anywhere(199, to(305, 3300), &[when(carrying(item_id::DISK_OF_RETURNING, 1))])),
        CHAMPIONS_GUILD_DOWNSTAIRS => ladder(6, 148, 1507, to(148, 563), &[]),

        /// Closed until the A Lumbridge Carol party, on worlds with that event switched on.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L91>.
        RISING_SUN_INN_UPSTAIRS => ladder(41, 316, 546, to(316, 1493), &[when(cache("carol.partyAccess"))]),

        BRIMSTAIL_CAVE_STRONGHOLD => Arc::new(anywhere(667, to(730, 3334), &[costs(70)])),
        LAIR_LADDER_UP_98_2930 => ladder(5, 98, 2930, to(243, 96), &[]),
        LAIR_LADDER_UP_137_2932 => ladder(5, 137, 2932, to(243, 96), &[]),

        DRAYNOR_MANOR_TRAPDOOR_ERNEST => Arc::new(anywhere(130, to(223, 554), &[])),

        /// Every ship ladder lands at the Crandor dock when the player boarded there, else at Port Sarim. This arm
        /// is ungated: an unknown cache value reads as passing, so a gate on not having boarded at Crandor would
        /// close it to everyone.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L366>.
        LADY_LUMBRIDGE_LEAVE_SHIP_LADDER => Arc::new(anywhere(227, to(259, 641), &[])),
        /// Not from the two lower decks: boarding at Crandor lands on the upper ones, and only boarding at Port
        /// Sarim, which records Port Sarim, reaches the lower ones.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L374>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/DragonSlayer.java#L347>.
        LADY_LUMBRIDGE_LEAVE_SHIP_LADDER_CRANDOR => Arc::new(anywhere(
            227,
            to(409, 638),
            &[when(cache_at_least("lumb_lady", 1)), note("only if you boarded at the Crandor dock")],
        )
        .except(&[Point::of(259, 3494), Point::of(281, 3494)])),

        /// "Go up" climbs only with the `trapy` key, which "Search for traps" at current Thieving 21 stores and each
        /// ascent removes; without it the player falls through a trap for 7 damage.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TribalTotem.java#L416>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TribalTotem.java#L419>.
        ARDOUGNE_ATTIC_STAIRS_TRIBAL_TOTEM => ladder(
            331,
            563,
            587,
            to(563, 1534),
            &[
                when(Prereq::all(&[level(Skill::THIEVING, 21), cache("trapy")])),
                note("each ascent needs a fresh \"Search for traps\""),
            ],
        ),

        /// Every placement but the one at (426, 458), which leads to the eastern tunnel mouth instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/FishingContest.java#L712>.
        WHITE_WOLF_MOUNTAIN_STAIRS_DOWN => Arc::new(
            anywhere(359, to(385, 3301), &[when(quest_complete(FISHING_CONTEST))]).except(&[Point::of(426, 458)]),
        ),
        WHITE_WOLF_MOUNTAIN_STAIRS_DOWN_E =>
            ladder(359, 426, 458, to(426, 3294), &[when(quest_complete(FISHING_CONTEST))]),

        TEMPLE_OF_IKOV_STAIRS_UP => Arc::new(anywhere(369, to(536, 3338), &[])),

        /// A lit candle, black candle or torch lights the way down; without one the stairs stop in the dark room.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TempleOfIkov.java#L477>.
        TEMPLE_OF_IKOV_STAIRS_DOWN => Arc::new(anywhere(370, to(537, 3372), &[when(kit::LIT_LIGHT())])),
        TEMPLE_OF_IKOV_STAIRS_DOWN_UNLIT => Arc::new(anywhere(
            370,
            to(537, 3394),
            &[when(Prereq::all(&[
                Prereq::fact(Fact::not_carrying(item_id::LIT_CANDLE)),
                Prereq::fact(Fact::not_carrying(item_id::LIT_BLACK_CANDLE)),
                Prereq::fact(Fact::not_carrying(item_id::LIT_TORCH)),
            ]))],
        )),

        /// Free below stage 5 and once done; from stage 5 the fishermen throw back anyone without a lit torch.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/SeaSlug.java#L644>.
        WITCHAVEN_PIER_LADDER_SEA_SLUG => Arc::new(anywhere(
            458,
            to(494, 1561),
            &[when(Prereq::any(&[
                quest_complete(SEA_SLUG),
                not_quest_at_least(SEA_SLUG, 5),
                carrying(item_id::LIT_TORCH, 1),
            ]))],
        )),

        GRAND_TREE_UPPER_LADDER_UP => Arc::new(anywhere(585, to(417, 2994), &[])),
        GRAND_TREE_UPPER_LADDER_DOWN => Arc::new(anywhere(586, to(415, 2051), &[])),

        /// Needs current Agility 25.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L1563>.
        GRAND_TREE_WATCH_TOWER_UP => Arc::new(anywhere(635, to(710, 2364), &[when(level(Skill::AGILITY, 25))])),
        GRAND_TREE_WATCH_TOWER_DOWN => Arc::new(anywhere(646, to(712, 1420), &[costs(70)])),

        /// The tower guard lets the player up from stage 1, and the climb then lands as a default ladder does.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L84>.
        WATCH_TOWER_FIRST_FLOOR_LADDER_UP => Arc::new(every_scenery(659, |p| {
            vec![column_ladder(659, p.x, p.z, true, &[when(quest_at_least(WATCHTOWER, 1)), costs(70)])]
        })),

        UNDERGROUND_PASS_DUNGEON_LADDER => Arc::new(anywhere(920, to(782, 3549), &[])),

        OBSERVATORY_DUNGEON_LADDER => Arc::new(anywhere(928, to(712, 3512), &[])),

        /// The trapdoor stays shut at stage 0.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/DwarfCannon.java#L625>.
        KHAZARD_TRAPDOOR_UP_DWARF_CANNON =>
            Arc::new(anywhere(981, to(616, 1435), &[when(quest_at_least(DWARF_CANNON, 1))])),
        KHAZARD_TRAPDOOR_DOWN_DWARF_CANNON => Arc::new(anywhere(985, to(616, 493), &[])),

        /// The handler takes only a cave entrance whose y is 523.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/DwarfCannon.java#L617>.
        DWARF_CANNON_GOBLIN_CAVE_ENTER => Arc::new(every_scenery(982, |p| {
            if p.z == 523 { vec![ladder(982, p.x, p.z, to(578, 3356), &[])] } else { Vec::new() }
        })),
        DWARF_CANNON_GOBLIN_CAVE_EXIT_MUDPILE => Arc::new(anywhere(983, to(578, 521), &[])),

        WATCH_TOWER_ISLAND_LADDER => Arc::new(anywhere(997, to(669, 826), &[])),

        WATCH_TOWER_COMPLETED_QUEST_LADDER => Arc::new(anywhere(1017, to(636, 1684), &[])),

        /// Up to the tower top until the quest is done, then down to the Skavid caves instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L77>.
        WATCH_TOWER_SECOND_FLOOR_LADDER_UP =>
            Arc::new(anywhere(1021, to(636, 2628), &[when(not_quest_complete(WATCHTOWER))])),
        WATCH_TOWER_SECOND_FLOOR_LADDER_COMPLETE =>
            Arc::new(anywhere(1021, to(492, 3524), &[when(quest_complete(WATCHTOWER))])),

        DIGSITE_SMALL_CAVE_ROPE => Arc::new(anywhere(1097, to(14, 506), &[])),
        DIGSITE_BIG_CAVE_ROPE => Arc::new(anywhere(1098, to(25, 515), &[])),

        /// The ladder starts the nearby monk's conversation; accepting the risk climbs down one floor and drops
        /// current Prayer to 3 or less.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/LostCity.java#L86>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/LostCity.java#L338>.
        ENTRANA_DUNGEON_LADDER => Arc::new(every_scenery(244, |p| {
            vec![column_ladder(244, p.x, p.z, false, &[answers(&["risk"]), costs(330)])]
        })),

        GNOME_AGILITY_COURSE_LANDING => Arc::new(anywhere(649, to(683, 506), &[])),

        PARAMAYA_DORMITORY_LADDER_UP => bespoke(paramaya_dormitory_transport::for_world),
    }
}

/// The placements the constants here declare on their own tile, whatever the world; the default climb leaves them
/// alone.
pub fn scripted_placements() -> &'static HashSet<Placement> {
    static SCRIPTED: OnceLock<HashSet<Placement>> = OnceLock::new();
    SCRIPTED.get_or_init(scripted)
}

fn scripted() -> HashSet<Placement> {
    let mut out = HashSet::new();
    for l in LadderSpecials::VALUES {
        let mut spec = l.spec();
        while let Some(gated) = transport_spec::downcast::<OnlyIn>(&spec) {
            spec = gated.spec.clone();
        }
        if let Some(climb) = transport_spec::downcast::<ScriptedClimb>(&spec) {
            out.insert(climb.placement());
        }
    }
    out
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for l in LadderSpecials::VALUES {
        out.extend(l.expand(env));
    }
    out
}
