//! `openrsc.nav.transports.QuestObstacles`.

use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::baxtorian_statue_transport;
use crate::transports::npc_routes::NpcRoutes;
use crate::transports::spec::bespoke::bespoke_at_every_placement;
use crate::transports::spec::every_placement::{Placed, every_scenery};
use crate::transports::spec::rows::{
    answers, by_side, cache, can_kill_at, click_at, click_at_tile, level, not_quest_complete, note, only_from, only_in,
    player_y_at_least, quest_complete, second_command, spawned, to, uses_item, wearing, when, x_at_least, x_at_most,
    x_in, z_at_least, z_at_most, z_in,
};
use crate::transports::spec::scenery_crossing::scenery;
use crate::transports::spec::scenery_obstacle::{obstacle, obstacle_anywhere};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;
use crate::transports::spec::world_gate::{WorldGate, rule};

registry_enum! {
    /// The quest obstacles that move the player: an object to interact with, or to use an item on, and a teleport. A
    /// row whose handler matches the object by id alone is every placement of it; one whose handler tests the
    /// object's own tile is declared on that tile.
    pub enum QuestObstacles: Registry::QuestObstacles {
        UNDERGROUND_PASS_GRILL_777 => obstacle_anywhere(777, to(681, 3446), COST, &[]),
        UNDERGROUND_PASS_GRILL_785 => obstacle_anywhere(785, to(683, 3446), COST, &[]),
        UNDERGROUND_PASS_GRILL_786 => obstacle_anywhere(786, to(683, 3448), COST, &[]),
        UNDERGROUND_PASS_GRILL_787 => obstacle_anywhere(787, to(685, 3448), COST, &[]),
        UNDERGROUND_PASS_GRILL_788 => obstacle_anywhere(788, to(687, 3448), COST, &[]),
        UNDERGROUND_PASS_GRILL_789 => obstacle_anywhere(789, to(687, 3450), COST, &[]),
        UNDERGROUND_PASS_GRILL_790 => obstacle_anywhere(790, to(687, 3452), COST, &[]),
        UNDERGROUND_PASS_GRILL_791 => obstacle_anywhere(791, to(689, 3452), COST, &[]),

        UNDERGROUND_PASS_ROCK_792_WALK_HERE_EAST => obstacle_anywhere(792, to(679, 3447), COST, &[]),
        UNDERGROUND_PASS_ROCK_793_WALK_HERE_WEST => obstacle_anywhere(793, to(690, 3452), COST, &[]),

        UNDERGROUND_PASS_CAGE_LEVER_801 => obstacle_anywhere(801, to(690, 3451), 70, &[]),

        /// Open once all four orbs of light are destroyed, or from stage 7.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassWell.java#L25>.
        UNDERGROUND_PASS_WELL_814_DROP_DOWN => obstacle_anywhere(
            814,
            to(722, 3461),
            80,
            &[when(Prereq::any(&[
                Prereq::fact(Fact::quest_at_least(QuestId::UNDERGROUND_PASS.id(), 7)),
                Prereq::all(&[
                    Prereq::fact(Fact::cache_bool("orb_of_light1", true)),
                    Prereq::fact(Fact::cache_bool("orb_of_light2", true)),
                    Prereq::fact(Fact::cache_bool("orb_of_light3", true)),
                    Prereq::fact(Fact::cache_bool("orb_of_light4", true)),
                ]),
            ]))],
        ),

        UNDERGROUND_PASS_SOUTH_STONE_STEPS_921 => obstacle_anywhere(921, to(739, 667), 70, &[]),

        UNDERGROUND_PASS_DUG_UP_SOIL_840_ENTER_TUNNEL =>
            obstacle_anywhere(840, to(745, 3457), 110, &[answers(&["yep", "let's do it", "yes"])]),
        UNDERGROUND_PASS_DUG_UP_SOIL_839_ENTER_TUNNEL =>
            obstacle_anywhere(839, to(747, 3470), 110, &[answers(&["yep", "let's do it", "yes"])]),

        /// The passage swings down under the player: with the rope tied to the stalagmite they lower themselves to
        /// the floor, without it they land on spikes.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassOrbs.java#L119>.
        UNDERGROUND_PASS_SOUTH_WEST_PASSAGE_815_DROP => obstacle_anywhere(
            815,
            to(709, 3472),
            120,
            &[when(Prereq::fact(Fact::cache_bool("stalagmite", false))), can_kill_at(6)],
        ),
        UNDERGROUND_PASS_SOUTH_WEST_PASSAGE_815_ROPE_LOWERS => obstacle_anywhere(
            815,
            to(716, 3481),
            90,
            &[when(Prereq::fact(Fact::cache_bool("stalagmite", true)))],
        ),

        /// The landing is picked by the passage's own x, so each placement is declared.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L192>.
        UNDERGROUND_PASS_TRAP_PASSAGE_873_735 => obstacle(873, 735, 3489, to(737, 3489), 70, &[can_kill_at(6)]),
        UNDERGROUND_PASS_TRAP_PASSAGE_873_737 => obstacle(873, 737, 3489, to(737, 3489), 70, &[can_kill_at(6)]),

        /// The plank is spent, and lands by the passage's own x.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap2.java#L54>.
        UNDERGROUND_PASS_TRAP_PASSAGE_873_USE_PLANK =>
            obstacle(873, 737, 3489, to(732, 3489), COST, &[uses_item(item_id::PLANK, 1)]),

        /// Open once the flames of Zamorak are fed, or from stage 7.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L221>.
        UNDERGROUND_PASS_GATE_OF_IBAN_722 => obstacle_anywhere(
            722,
            to(770, 3417),
            COST,
            &[when(Prereq::any(&[
                Prereq::fact(Fact::quest_at_least(QuestId::UNDERGROUND_PASS.id(), 7)),
                Prereq::all(&[
                    Prereq::fact(Fact::cache_bool("flames_of_zamorak1", true)),
                    Prereq::fact(Fact::cache_bool("flames_of_zamorak2", true)),
                    Prereq::fact(Fact::cache_int_at_least("flames_of_zamorak3", 2)),
                ]),
            ]))],
        ),

        UNDERGROUND_PASS_NORTH_PASSAGE_825_USE_PLANK =>
            obstacle_anywhere(825, to(728, 3435), COST, &[uses_item(item_id::PLANK, 1)]),
        UNDERGROUND_PASS_NORTH_PASSAGE_829_USE_PLANK =>
            obstacle_anywhere(829, to(728, 3441), COST, &[uses_item(item_id::PLANK, 1)]),

        /// The side is the player's absolute y: from y 762 on, at stage 8, the worker lets the player in for
        /// Glough's password; from anywhere else the gate walks them through.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L1443>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L1460>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L1515>.
        GRAND_TREE_SHIPYARD_GATE => every_scenery(624, |p| {
            vec![
                obstacle(624, p.x, p.z, to(401, 763), 30, &[z_at_most(761)]),
                obstacle(
                    624,
                    p.x,
                    p.z,
                    to(402, 760),
                    500,
                    &[
                        when(Prereq::fact(Fact::quest_equals(QuestId::GRAND_TREE.id(), 8))),
                        answers(&["glough sent me"]),
                        answers(&["ka"]),
                        answers(&["lu"]),
                        answers(&["min"]),
                        z_at_least(762),
                    ],
                ),
            ]
        })
        .written_for(&[Point::of(401, 762)])
        .into(),

        /// The handler acts only on the tile at (416, 161).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L104>.
        GNOME_STONE_TILE_TWIST_DOWN => obstacle(
            643,
            416,
            161,
            to(703, 3284),
            COST,
            &[when(Prereq::fact(Fact::quest_complete(QuestId::GRAND_TREE.id())))],
        ),

        /// Praying at the altar on y 3573 drops the player through a trapdoor.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/prayer/Prayer.java#L37>.
        YANILLE_CHAOS_ALTAR_TRAPDOOR_625 => obstacle(625, 609, 3573, to(608, 3525), COST, &[]),

        HAZEEL_CULT_SEWER_RAFT_BACK => obstacle_anywhere(433, to(620, 3478), COST, &[]),

        LEGENDS_QUEST_CAVE_BOOKCASE_931_CLIMB_HOLE => obstacle_anywhere(
            931,
            to(444, 3699),
            150,
            &[answers(&["yes, i'll climb through the hole", "yes", "climb through"])],
        ),

        LEGENDS_QUEST_CRAWL_ROCK_1151 => obstacle_anywhere(
            1151,
            to(461, 3700),
            190,
            &[
                when(Prereq::all(&[
                    Prereq::fact(Fact::quest_at_least(QuestId::LEGENDS_QUEST.id(), 2)),
                    level(Skill::AGILITY, 50),
                ])),
                answers(&["yes, i'll crawl through", "yes", "crawl through"]),
                can_kill_at(5),
            ],
        ),

        WATCHTOWER_DARK_CAVE_EXIT_ROCK_1008 => obstacle_anywhere(1008, to(638, 776), 70, &[]),

        /// A search with Ana in a barrel is refused for lack of space. The landing is picked by the cart's own tile,
        /// so each cart is declared.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java#L420>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java#L430>.
        TOURIST_TRAP_MINE_CART_976_56_3631 => obstacle(
            976,
            56,
            3631,
            to(62, 3640),
            120,
            &[
                when(Prereq::fact(Fact::not_carrying(item_id::ANA_IN_A_BARREL))),
                answers(&["yes, of course", "yes"]),
                second_command(),
                can_kill_at(2),
            ],
        ),
        TOURIST_TRAP_MINE_CART_976_62_3639 => obstacle(
            976,
            62,
            3639,
            to(55, 3632),
            100,
            &[
                when(Prereq::fact(Fact::not_carrying(item_id::ANA_IN_A_BARREL))),
                answers(&["yes, of course", "yes"]),
                second_command(),
                can_kill_at(2),
            ],
        ),

        TOURIST_TRAP_MINE_CART_ABOVE_1025 =>
            obstacle_anywhere(1025, to(86, 808), 80, &[answers(&["yes, i'll get on", "yes"])]),

        /// Needs the compound poured on the brick, which lighting it uses up.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/digsite/DigsiteObjects.java#L303>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/digsite/DigsiteObjects.java#L312>.
        DIGSITE_EXPLOSIVE_BRICK_1096 => obstacle_anywhere(
            1096,
            to(22, 3379),
            230,
            &[uses_item(item_id::TINDERBOX, 0), when(Prereq::fact(Fact::cache_bool("brick_ignite", true)))],
        ),

        /// Only at stage 5 exactly, on the evil side.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/HazeelCult.java#L1363>.
        HAZEEL_CULT_BOOKCASE_436 => obstacle_anywhere(
            436,
            to(614, 2504),
            220,
            &[when(Prereq::all(&[
                Prereq::fact(Fact::quest_equals(QuestId::THE_HAZEEL_CULT.id(), 5)),
                Prereq::fact(Fact::cache_bool("evil_side", true)),
            ]))],
        ),

        PLAGUE_CITY_DUG_UP_SOIL_447 => obstacle_anywhere(
            447,
            to(621, 3414),
            130,
            &[
                uses_item(item_id::SPADE, 0),
                when(Prereq::fact(Fact::quest_at_least(QuestId::PLAGUE_CITY.id(), 3))),
            ],
        ),

        PLAGUE_CITY_MUD_PILE_CLIMB_SEWER_EXIT => obstacle_anywhere(448, to(620, 578), COST, &[]),

        /// Free once Plague City and Biohazard are both done; before that, from stage 5, only with the gasmask worn.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/PlagueCity.java#L905>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/PlagueCity.java#L910>.
        PLAGUE_CITY_SEWER_PIPE_TO_WEST_ARDOUGNE_FREE => obstacle_anywhere(
            449,
            to(632, 589),
            COST,
            &[when(Prereq::all(&[
                Prereq::fact(Fact::quest_complete(QuestId::PLAGUE_CITY.id())),
                Prereq::fact(Fact::quest_complete(QuestId::BIOHAZARD.id())),
            ]))],
        ),
        PLAGUE_CITY_SEWER_PIPE_TO_WEST_ARDOUGNE_GASMASK => obstacle_anywhere(
            449,
            to(632, 589),
            COST,
            &[when(Prereq::all(&[
                Prereq::fact(Fact::quest_at_least(QuestId::PLAGUE_CITY.id(), 5)),
                Prereq::not_fact(Fact::quest_complete(QuestId::BIOHAZARD.id())),
                Prereq::fact(Fact::wearing(item_id::GASMASK)),
            ]))],
        ),

        /// From stage 5 until Shilo Village is done; once it is, the tomb entrance is flooded.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L246-L249>.
        SHILO_VILLAGE_WELL_ROCKS_688_CRAWL_IN => obstacle_anywhere(
            688,
            to(471, 3658),
            170,
            &[
                when(Prereq::all(&[
                    Prereq::fact(Fact::quest_at_least(QuestId::SHILO_VILLAGE.id(), 5)),
                    Prereq::not_fact(Fact::quest_complete(QuestId::SHILO_VILLAGE.id())),
                ])),
                answers(&["yes please", "yes", "nothing nicer"]),
                second_command(),
                can_kill_at(3),
            ],
        ),

        /// The landing is picked by the rubble's own tile, and no other pile moves the player.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L549>.
        SHILO_VILLAGE_RUBBLE_670_348_3708 => obstacle(
            670,
            348,
            3708,
            to(356, 3667),
            100,
            &[answers(&["yes, i'll wriggle through", "yes", "wriggle"])],
        ),
        SHILO_VILLAGE_RUBBLE_670_357_3668 => obstacle(
            670,
            357,
            3668,
            to(347, 3709),
            110,
            &[answers(&["yes, i'll wriggle through", "yes", "wriggle"])],
        ),

        SHILO_WATERFALL_CLIMB_OUT_696 =>
            obstacle_anywhere(696, to(339, 808), 290, &[answers(&["climb out", "yes"]), can_kill_at(5)]),

        /// Opened by the server's shared gate routine, which steps the player through by the gate's direction.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/mage_arena/MageArena.java#L661>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1819>.
        MAGE_ARENA_GATE_1019 => every_scenery(1019, |p| {
            vec![
                obstacle(1019, p.x, p.z, p.plus(-1, 0), COST, &[x_in(p.x, p.x), z_in(p.z, p.z + 1)]),
                obstacle(1019, p.x, p.z, p.at(), COST, &[x_in(p.x - 1, p.x - 1), z_in(p.z, p.z + 1)]),
            ]
        })
        .facing(&[0])
        .into(),
        MAGE_ARENA_GATE_1020 => every_scenery(1020, |p| {
            vec![
                obstacle(1020, p.x, p.z, p.plus(1, 0), COST, &[x_in(p.x, p.x), z_in(p.z, p.z + 1)]),
                obstacle(1020, p.x, p.z, p.at(), COST, &[x_in(p.x + 1, p.x + 1), z_in(p.z, p.z + 1)]),
            ]
        })
        .facing(&[4])
        .into(),

        /// The side is the player's absolute y, and the landing a fixed tile per boulder and side.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L425>.
        LEGENDS_BOULDER_1117_SMASH =>
            every_scenery(1117, |p| boulder(p, p.plus(0, 2), 3704, to(441, 3707), 3707, to(442, 3704))).into(),
        LEGENDS_BOULDER_1184_SMASH =>
            every_scenery(1184, |p| boulder(p, p.plus(1, 2), 3708, to(441, 3711), 3711, to(441, 3708))).into(),
        LEGENDS_BOULDER_1185_SMASH =>
            every_scenery(1185, |p| boulder(p, p.plus(1, 2), 3712, to(441, 3715), 3715, to(441, 3712))).into(),

        /// The side is the player's absolute x: from x 792 or less a player in Zamorak robes goes in, from anywhere
        /// else out.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java#L124>.
        UPASS_ZAMORAKIAN_TEMPLE_DOOR_869 => every_scenery(869, |p| {
            vec![
                obstacle(869, p.x, p.z, to(791, 3469), 40, &[x_at_least(793)]),
                obstacle(
                    869,
                    p.x,
                    p.z,
                    to(795, 3469),
                    70,
                    &[
                        when(Prereq::all(&[
                            Prereq::fact(Fact::wearing(item_id::ROBE_OF_ZAMORAK_TOP)),
                            Prereq::fact(Fact::wearing(item_id::ROBE_OF_ZAMORAK_BOTTOM)),
                            Prereq::not_fact(Fact::quest_complete(QuestId::UNDERGROUND_PASS.id())),
                        ])),
                        x_at_most(792),
                        can_kill_at(5),
                    ],
                ),
            ]
        }).into(),

        WATERFALL_DUNGEON_DOORWAY_486 => obstacle_anywhere(486, to(667, 3279), COST, &[]),

        /// Nothing happens while the player carries a weapon or armour the tomb bans.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L730>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L970>.
        GLARIALS_TOMB_PEBBLE_SLAB_479 => obstacle_anywhere(
            479,
            to(631, 3305),
            160,
            &[uses_item(item_id::GLARIALS_PEBBLE, 0), when(Prereq::fact(Fact::not_carrying_tomb_banned()))],
        ),

        BAXTORIAN_STATUE_483_AMULET => bespoke_at_every_placement(baxtorian_statue_transport::for_world),

        /// Every placement but the door at (81, 3633), which the handler matches by its tile to let the player out of
        /// the mine instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L2760>.
        TOURIST_TRAP_MINE_DOORS_958_ENTER_MINE => every_scenery(958, |p| {
            vec![obstacle(
                958,
                p.x,
                p.z,
                to(82, 3630),
                210,
                &[
                    when(Prereq::all(&[
                        Prereq::fact(Fact::wearing(item_id::SLAVES_ROBE_TOP)),
                        Prereq::fact(Fact::wearing(item_id::SLAVES_ROBE_BOTTOM)),
                    ])),
                    z_at_most(p.z),
                ],
            )]
        })
        .except(&[Point::of(81, 3633)])
        .into(),
        TOURIST_TRAP_MINE_DOORS_958_EXIT_MINE => obstacle(
            958,
            81,
            3633,
            to(82, 802),
            120,
            &[
                when(Prereq::all(&[
                    Prereq::fact(Fact::wearing(item_id::SLAVES_ROBE_TOP)),
                    Prereq::fact(Fact::wearing(item_id::SLAVES_ROBE_BOTTOM)),
                ])),
                x_at_least(81),
            ],
        ),

        FISHING_TRAWLER_EXIT_BARREL => every_scenery(1070, |p| {
            vec![obstacle(1070, p.x, p.z, to(550, 711), 100, &[only_from(p.x, p.z), can_kill_at(3)])]
        }).into(),

        /// No world places this doorway: the plugin spawns it when the trees beside it are pulled apart, which
        /// reveals nothing once the quest is done unless post-quest regions stay open.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L216>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L207>.
        SHILO_HILLSIDE_ENTRANCE => obstacle(
            572,
            350,
            782,
            to(348, 3611),
            COST,
            &[uses_item(item_id::BONE_KEY, 0), spawned(2), when(not_quest_complete(QuestId::SHILO_VILLAGE))],
        ),
        /// Declared on its tile: the extra locs place a twin of this gate at (393, 172), which a derived row would
        /// give these tomb landings too.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/conf/server/defs/locs/SceneryLocsOther.json#L3>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L127>.
        SHILO_METALLIC_GATE_EXIT => obstacle(577, 348, 3615, to(348, 3614), COST, &[z_at_least(3616)]),
        SHILO_METALLIC_GATE_ENTER => obstacle(
            577,
            348,
            3615,
            to(348, 3616),
            COST,
            &[when(wearing(item_id::BEADS_OF_THE_DEAD)), answers(&["fearless"]), z_at_most(3615)],
        ),

        /// The landing is read off the rock's own y: the row at y 3619 climbs up, every other one down.
        ///
        /// A fall lands below, so only a climb up retries; it is priced at the worst odds, from Agility 32 to 46.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L80-L118>.
        SHILO_CAVE_ROCKS => every_scenery(719, |p| {
            vec![obstacle(
                719,
                p.x,
                p.z,
                if p.z == 3619 { to(348, 3616) } else { to(348, 3620) },
                if p.z == 3619 { CAVE_ROCKS_UP_COST } else { CAVE_ROCKS_DOWN_COST },
                &[when(wearing(item_id::BEADS_OF_THE_DEAD)), can_kill_at(3)],
            )]
        }).into(),
        /// The cave rocks climbed again from the tile the climb stands the player on, down or up.
        ///
        /// A restart can save a player there and no step leads off it. The rock underfoot climbs down, the one beside
        /// at y 3619 up; a fall lands below either way.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L100-L118>.
        SHILO_CAVE_ROCKS_MIDWAY_DOWN => scenery(
            719,
            Point::of(349, 3618),
            to(348, 3620),
            CAVE_ROCKS_DOWN_COST,
            &[click_at(349, 3618), when(wearing(item_id::BEADS_OF_THE_DEAD)), can_kill_at(3)],
        ),
        /// See [`QuestObstacles::SHILO_CAVE_ROCKS_MIDWAY_DOWN`].
        SHILO_CAVE_ROCKS_MIDWAY_UP => scenery(
            719,
            Point::of(349, 3618),
            to(348, 3616),
            CAVE_ROCKS_UP_COST,
            &[click_at(349, 3619), when(wearing(item_id::BEADS_OF_THE_DEAD)), can_kill_at(3)],
        ),
        /// The side is the player's absolute y. The doors open only once their key is in the cache, which opening the
        /// tomb stores and leaving by the exit door removes.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L61>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L640>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L657>.
        SHILO_TOMB_DOORS => every_scenery(794, |p| {
            vec![
                obstacle(794, p.x, p.z, to(377, 3631), COST, &[when(cache("tomb_door_shilo")), z_at_least(3632)]),
                obstacle(794, p.x, p.z, to(377, 3633), COST, &[when(cache("tomb_door_shilo")), z_at_most(3631)]),
            ]
        }).into(),
        /// Without the beads of the dead worn the player first loses half their current Hits, which never kills.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L648>.
        SHILO_EXIT_DOOR => obstacle_anywhere(
            583,
            to(350, 782),
            100,
            &[
                uses_item(item_id::BONE_KEY, 0),
                note("without the beads of the dead worn, invisible hands take half your hits"),
            ],
        ),

        /// After the quest the temple is in ruins, unless post-quest regions stay open.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java#L126>.
        UPASS_ZAMORAKIAN_TEMPLE_DOOR_869_ENTER_AFTER_QUEST => only_in(
            rule(|rules| rules.post_quest_regions_open),
            every_scenery(869, |p| {
                vec![obstacle(
                    869,
                    p.x,
                    p.z,
                    to(795, 3469),
                    70,
                    &[
                        when(Prereq::all(&[
                            Prereq::fact(Fact::wearing(item_id::ROBE_OF_ZAMORAK_TOP)),
                            Prereq::fact(Fact::wearing(item_id::ROBE_OF_ZAMORAK_BOTTOM)),
                            quest_complete(QuestId::UNDERGROUND_PASS),
                        ])),
                        x_at_most(792),
                        can_kill_at(5),
                    ],
                )]
            }).into(),
        ),

        /// The portal under Death's old bed in his Varrock house, once Mice to Meet You has reached his farm. The
        /// server serves this one bed only with `death_island` on and the event off; while the event runs a coffin
        /// stands on its tile instead.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/Sleeping.java#L17>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/minigames/micetomeetyou/Death.java#L507>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/database/WorldPopulator.java#L227>.
        DEATHS_BED_PORTAL_TO_DEATH_ISLAND => only_in(
            WorldGate::new(|world| world.has(Feature::DeathIsland) && !world.has(Feature::MiceToMeetYou)),
            obstacle(
                scenery_id::BED_WHITE,
                116,
                534,
                to(975, 169),
                DEATHS_BED_COST,
                &[
                    when(Prereq::all(&[NpcRoutes::deaths_farm_reached(), cache(NpcRoutes::MICE_EVENT_OFF)])),
                    answers(&["yes"]),
                ],
            ),
        ),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for o in QuestObstacles::VALUES {
        out.extend(o.expand(env));
    }
    out
}

/// One boulder: from y `north_at_most` or less to `north`, and from y `south_at_least` on, standing on `south_from`
/// below the 2 by 2 boulder, to `south`. The server moves nobody from the rows between.
fn boulder(
    p: &Placed,
    south_from: Point,
    north_at_most: i32,
    north: Point,
    south_at_least: i32,
    south: Point,
) -> Vec<Spec> {
    let gate = Prereq::all(&[level(Skill::MINING, 52), kit::PICKAXE()]);
    let mut out = Vec::new();
    out.push(obstacle(p.object_id, p.x, p.z, north, COST, &[when(gate.clone()), z_at_most(north_at_most)]));
    out.extend(by_side(
        player_y_at_least(south_at_least),
        |from, from_south| {
            if from_south {
                Some(scenery(p.object_id, from, south, COST, &[click_at_tile(p.at()), when(gate.clone())]))
            } else {
                None
            }
        },
        &[south_from],
    ));
    out
}

const COST: i32 = 30;

/// Two messages, each followed by a 3-tick delay, then the Yes/No menu: about 8 ticks from the click to the landing.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/minigames/micetomeetyou/Death.java#L513>.
const DEATHS_BED_COST: i32 = 80;

/// A climb down the Shilo cave rocks: a fall lands on the same tile, so it never retries.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java#L113-L118>.
const CAVE_ROCKS_DOWN_COST: i32 = 60;

/// A climb up the Shilo cave rocks with its falls folded in. Below Agility 32 it never fails, from 47 it holds 90% of
/// the time, and from 32 to 46 only 30% to 44%, so it is priced at about 3.3 tries; a stronger climber overpays.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/shilovillage/ShiloVillageUtils.java#L77-L91>.
const CAVE_ROCKS_UP_COST: i32 = 200;
