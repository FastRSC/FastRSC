//! `openrsc.nav.transports.SceneryCrossings`.

use fastrsc_account_data::quest::QuestId::{
    BIOHAZARD, DIGSITE, FISHING_CONTEST, GRAND_TREE, LEGENDS_QUEST, OBSERVATORY_QUEST, SHILO_VILLAGE,
    TREE_GNOME_VILLAGE, UNDERGROUND_PASS, WATCHTOWER,
};
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::scot_ruth_tunnel_transport;
use crate::transports::spec::every_placement::{Placed, every_scenery};
use crate::transports::spec::rows::*;
use crate::transports::spec::scenery_crossing::{scenery, scenery_menu};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::world_gate::{feature, rule};

registry_enum! {
    /// Scenery the server moves the player across or away from when operated: gates its handler sides by the player's
    /// tile, ships, carts, rafts, pools and winches. One constant per direction wherever the two directions differ in
    /// gate or landing.
    pub enum SceneryCrossings: Registry::SceneryCrossings {
        // Either half of the ship sails to the port the captain's menu names.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/LadyOfTheWaves.java#L52
        LADY_OF_THE_WAVES_PORT_KHAZARD => every_scenery(scenery_id::SHIP_FRONT_LADY_WAVES_KARAMJA_JUNGLE, |p: &Placed| {
            vec![scenery_menu(
                scenery_id::SHIP_FRONT_LADY_WAVES_KARAMJA_JUNGLE,
                p.plus(0, 3),
                to(545, 703),
                120,
                &[click_at_tile(p.at()), pays(item_id::SHIP_TICKET, 1), answers(&["khazard"])],
            )]
        }).into(),
        LADY_OF_THE_WAVES_PORT_SARIM => every_scenery(scenery_id::SHIP_FRONT_LADY_WAVES_KARAMJA_JUNGLE, |p: &Placed| {
            vec![scenery_menu(
                scenery_id::SHIP_FRONT_LADY_WAVES_KARAMJA_JUNGLE,
                p.plus(0, 3),
                to(269, 640),
                120,
                &[click_at_tile(p.at()), pays(item_id::SHIP_TICKET, 1), answers(&["port sarim"])],
            )]
        }).into(),

        LADY_OF_THE_WAVES_PORT_KHAZARD_BACK_HALF_781 => every_scenery(781, |p: &Placed| {
            vec![scenery_menu(
                781,
                p.plus(-1, 3),
                to(545, 703),
                120,
                &[click_at_tile(p.at()), pays(item_id::SHIP_TICKET, 1), answers(&["khazard"])],
            )]
        }).into(),
        LADY_OF_THE_WAVES_PORT_SARIM_BACK_HALF_781 => every_scenery(781, |p: &Placed| {
            vec![scenery_menu(
                781,
                p.plus(-1, 3),
                to(269, 640),
                120,
                &[click_at_tile(p.at()), pays(item_id::SHIP_TICKET, 1), answers(&["port sarim"])],
            )]
        }).into(),

        // Only the ladder at (98,3537), and only while its fairy attendant is there.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L248
        ZANARIS_EXIT_LADDER =>
            scenery_menu(249, from(98, 3536), to(98, 706), 210, &[click_at(98, 3537), answers(&["yes"])]),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/mining/Mining.java#L60
        ROCKSLIDE_MINE_THROUGH => every_scenery(scenery_id::ROCKSLIDE, |p: &Placed| {
            by_side(
                player_x_at_most(425),
                |from, west| {
                    Some(scenery(
                        scenery_id::ROCKSLIDE,
                        from,
                        if west { to(428, 438) } else { to(425, 438) },
                        10,
                        &[
                            click_at_tile(p.at()),
                            when(Prereq::all(&[level(Skill::MINING, 50), kit::PICKAXE()])),
                        ],
                    ))
                },
                &[p.plus(-1, 0), p.plus(1, 0)],
            )
        }).into(),

        // Only the gate at (394,851), from x >= 394.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1256
        SHILO_VILLAGE_WOODEN_GATE_EXIT => scenery(712, from(394, 851), to(381, 851), 40, &[]),
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1270
        SHILO_VILLAGE_METAL_GATE_ENTER => scenery(
            611,
            from(387, 851),
            to(395, 851),
            10,
            &[click_at(388, 851), when(quest_complete(SHILO_VILLAGE))],
        ),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/SewerValve.java#L72
        HAZEEL_CULT_SEWER_RAFT => every_scenery(432, |p: &Placed| {
            vec![scenery(
                432,
                p.plus(-1, 0),
                to(587, 3411),
                40,
                &[
                    click_at_tile(p.at()),
                    when(Prereq::all(&[
                        cache("VALVE_1_RIGHT"),
                        cache("VALVE_2_LEFT"),
                        cache("VALVE_3_RIGHT"),
                        cache("VALVE_4_RIGHT"),
                        cache("VALVE_5_LEFT"),
                    ])),
                ],
            )]
        }).into(),

        // From stage 15 the stand drops the player at once; at stage 14 it asks first.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L1583
        GRAND_TREE_STONE_STAND_PUSH_DOWN_FINALE => every_scenery(634, |p: &Placed| {
            vec![scenery_menu(
                634,
                p.plus(1, 0),
                to(711, 3306),
                90,
                &[click_at_tile(p.at()), when(quest_at_least(GRAND_TREE, 15)), second_command()],
            )]
        }).into(),

        GRAND_TREE_STONE_STAND_PUSH_DOWN_DEMON => every_scenery(634, |p: &Placed| {
            vec![scenery_menu(
                634,
                p.plus(1, 0),
                to(711, 3306),
                250,
                &[
                    click_at_tile(p.at()),
                    when(quest_at(GRAND_TREE, 14)),
                    answers(&["climb down"]),
                    second_command(),
                ],
            )]
        }).into(),

        GRAND_TREE_PUSH_ROOT_IN => every_scenery(638, |p: &Placed| {
            vec![scenery(
                638,
                p.plus(0, 1),
                to(701, 3278),
                80,
                &[click_at_tile(p.at()), when(quest_complete(GRAND_TREE))],
            )]
        }).into(),
        GRAND_TREE_PUSH_ROOT_OUT => every_scenery(639, |p: &Placed| {
            vec![scenery(
                639,
                p.plus(0, -1),
                to(700, 3280),
                80,
                &[click_at_tile(p.at()), when(quest_complete(GRAND_TREE))],
            )]
        }).into(),

        // The first climb from y >= 633 sets the Khazard commander on the player.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TreeGnomeVillage.java#L949
        TGV_BATTLEFIELD_WALL_CLIMB => every_scenery(393, |p: &Placed| {
            by_side(
                player_y_at_least(633),
                |from, south| {
                    Some(if south {
                        scenery(
                            393,
                            from,
                            to(659, 632),
                            80,
                            &[click_at_tile(p.at()), when(quest_at_least(TREE_GNOME_VILLAGE, 5))],
                        )
                    } else {
                        scenery(393, from, to(659, 633), 80, &[click_at_tile(p.at())])
                    })
                },
                &[p.plus(1, -1), p.plus(1, 1)],
            )
        }).into(),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java#L100
        UNDERGROUND_PASS_CAVE_ENTRANCE_ENTER => every_scenery(725, |p: &Placed| {
            vec![scenery(
                725,
                p.plus(-1, 0),
                to(673, 3420),
                40,
                &[click_at_tile(p.at()), when(quest_at_least(UNDERGROUND_PASS, 2))],
            )]
        }).into(),
        UNDERGROUND_PASS_CRUMBLED_ROCK_CLIMB_OUT => every_scenery(728, |p: &Placed| {
            vec![scenery(728, p.plus(1, 0), to(713, 581), 40, &[click_at_tile(p.at())])]
        }).into(),

        // Only the gate at (689,3513).
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Observatory.java#L534
        OBSERVATORY_KEEP_GATE_N_S => scenery(
            926,
            from(690, 3513),
            to(690, 3514),
            80,
            &[
                click_at(689, 3513),
                when(Prereq::any(&[cache("keep_key_gate"), quest_complete(OBSERVATORY_QUEST)])),
            ],
        ),
        OBSERVATORY_KEEP_GATE_S_N => scenery(
            926,
            from(690, 3514),
            to(690, 3513),
            10,
            &[
                click_at(689, 3513),
                when(Prereq::any(&[cache("keep_key_gate"), quest_complete(OBSERVATORY_QUEST)])),
            ],
        ),

        SHEEP_HERDER_DISEASED_PEN_GATE => every_scenery(443, |p: &Placed| {
            by_side(
                player_x_at_most(588),
                |from, west| {
                    Some(if west {
                        scenery(
                            443,
                            from,
                            to(589, 541),
                            30,
                            &[
                                click_at_tile(p.at()),
                                when(Prereq::all(&[
                                    wearing(item_id::PROTECTIVE_JACKET),
                                    wearing(item_id::PROTECTIVE_TROUSERS),
                                ])),
                            ],
                        )
                    // At x 589 the gate opens without the suit.
                    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/SheepHerder.java#L215
                    } else if from.x == 589 {
                        scenery(443, from, to(588, 540), 10, &[click_at_tile(p.at())])
                    } else {
                        scenery(
                            443,
                            from,
                            to(588, 540),
                            10,
                            &[
                                click_at_tile(p.at()),
                                when(Prereq::all(&[
                                    wearing(item_id::PROTECTIVE_JACKET),
                                    wearing(item_id::PROTECTIVE_TROUSERS),
                                ])),
                            ],
                        )
                    })
                },
                &[p.plus(0, 1), p.plus(1, 1)],
            )
        }).into(),

        // The way in needs the gate's ogre guard within 5 tiles.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerGateObstacles.java#L44
        GU_TANOTH_EAST_SOUTH_GATE => every_scenery(988, |p: &Placed| {
            by_side(
                player_y_at_least(794),
                |from, south| {
                    Some(if south {
                        scenery(988, from, to(630, 792), 10, &[click_at_tile(p.at())])
                    } else {
                        scenery(
                            988,
                            from,
                            to(630, 795),
                            70,
                            &[
                                click_at_tile(p.at()),
                                awaits_dialog(),
                                when(Prereq::any(&[cache("has_gold_ogre"), quest_complete(WATCHTOWER)])),
                            ],
                        )
                    })
                },
                &[p.plus(1, 0), p.plus(1, 1)],
            )
        })
        .written_for(&[Point::of(630, 793)]).into(),
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerGateObstacles.java#L77
        GU_TANOTH_NORTH_WEST_GATE => every_scenery(989, |p: &Placed| {
            by_side(
                player_x_at_least(666),
                |from, west| {
                    Some(if west {
                        scenery(989, from, to(665, 773), 10, &[click_at_tile(p.at())])
                    } else {
                        scenery(
                            989,
                            from,
                            to(667, 773),
                            90,
                            &[
                                click_at_tile(p.at()),
                                awaits_dialog(),
                                when(Prereq::any(&[cache("has_ogre_companionship"), quest_complete(WATCHTOWER)])),
                            ],
                        )
                    })
                },
                &[p.plus(-1, 1), p.plus(0, 1)],
            )
        })
        .written_for(&[Point::of(666, 772)]).into(),

        // Only the gate at x 494.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/barcrawl/AlfredGrimhandBarCrawl.java#L54
        BARBARIAN_OUTPOST_GATE_ENTER => scenery(
            311,
            from(494, 543),
            to(493, 543),
            30,
            &[click_at(494, 543), when(cache("barcrawl_completed"))],
        ),
        BARBARIAN_OUTPOST_GATE_EXIT => scenery(
            311,
            from(493, 543),
            to(494, 543),
            30,
            &[click_at(494, 543), when(cache("barcrawl_completed"))],
        ),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L162
        ARDOUGNE_WALL_GATEWAY => every_scenery(450, |p: &Placed| {
            vec![scenery(
                450,
                p.at(),
                if p.x >= 624 { to(620, 589) } else { to(626, 588) },
                80,
                &[click_at_tile(p.at()), when(quest_complete(BIOHAZARD))],
            )]
        }).into(),

        // Members only.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1309
        VARROCK_BIOHAZARD_GATE_W_E => scenery(513, from(93, 521), to(94, 521), 30, &[]),
        // At Biohazard stages 6 and 7 the guard takes the ethenea, broline and honey vials.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1315
        VARROCK_BIOHAZARD_GATE_E_W => scenery(513, from(94, 521), to(92, 522), 30, &[click_at(93, 521)]),

        // Opens only for a player at y <= 3715.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestDarkMetalGate.java#L27
        LEGENDS_DARK_METAL_GATE_OPEN_NORTH => scenery(1165, from(474, 3715), to(474, 3720), 30, &[]),

        // A Strength roll: a failed one lowers Strength by one and leaves the player in place.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L371
        HEAVY_METAL_GATE_FORCE_OPEN => every_scenery(1033, |p: &Placed| {
            by_side(
                player_y_at_most(3717),
                |from, north| {
                    Some(scenery_menu(
                        1033,
                        from,
                        if north { to(441, 3719) } else { to(441, 3717) },
                        340,
                        &[
                            click_at_tile(p.at()),
                            when(level(Skill::STRENGTH, 50)),
                            answers(&["force them open"]),
                            answers(&["very strong"]),
                            second_command(),
                        ],
                    ))
                },
                &[p.plus(1, -1), p.plus(1, 1)],
            )
        }).into(),

        // From y < 3703 only a picked lock opens them, on a Thieving roll.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L494
        ANCIENT_WOODEN_DOORS => every_scenery(1160, |p: &Placed| {
            by_side(
                player_y_at_least(3703),
                |from, south| {
                    Some(if south {
                        scenery_menu(1160, from, to(442, 3701), 90, &[click_at_tile(p.at())])
                    } else {
                        scenery_menu(
                            1160,
                            from,
                            to(441, 3703),
                            380,
                            &[
                                click_at_tile(p.at()),
                                when(Prereq::all(&[level(Skill::THIEVING, 50), carrying(item_id::LOCKPICK, 1)])),
                                second_command(),
                            ],
                        )
                    })
                },
                &[p.plus(0, 1), p.at()],
            )
        }).into(),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGates.java#L23
        LEGENDS_HALL_DOORS_OPEN => every_scenery(1080, |p: &Placed| {
            by_side(
                player_y_at_most(539),
                |from, north| {
                    Some(scenery(
                        1080,
                        from,
                        if north { to(513, 541) } else { to(513, 539) },
                        10,
                        &[click_at_tile(p.at()), when(quest_at_least(LEGENDS_QUEST, 11))],
                    ))
                },
                &[p.plus(0, -1), p.at()],
            )
        }).into(),

        // The way in runs through the guard's dialogue, which opens the gate at (512,550) whichever placement was
        // clicked.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestGuildGuard.java#L208
        WROUGHT_MITHRIL_GATES_OPEN => every_scenery(1079, |p: &Placed| {
            by_side(
                player_y_at_most(550),
                |from, north| {
                    Some(if north {
                        scenery(1079, from, to(513, 552), 10, &[click_at_tile(p.at())])
                    } else {
                        scenery(
                            1079,
                            from,
                            to(513, 549),
                            70,
                            &[click_at_tile(p.at()), awaits_dialog(), when(quest_at_least(LEGENDS_QUEST, 1))],
                        )
                    })
                },
                &[p.at(), p.plus(0, 1)],
            )
        })
        .written_for(&[Point::of(512, 550)]).into(),

        // The guards seal the way out at stage 8 and the way in at stage 10. At stage 0 the first click from outside
        // only asks Femi's favour, and the gate opens on the next.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L1387
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/grandtree/GrandTree.java#L1519
        GNOME_STRONGHOLD_GATE => every_scenery(626, |p: &Placed| {
            vec![
                scenery_menu(
                    626,
                    p.at(),
                    p.plus(0, 1),
                    60,
                    &[
                        click_at_tile(p.at()),
                        when(not_quest_at(GRAND_TREE, 8)),
                        note("the gnome guards seal it at Grand Tree stage 8 — leave by glider"),
                    ],
                ),
                scenery_menu(
                    626,
                    p.plus(0, 1),
                    p.at(),
                    400,
                    &[
                        click_at_tile(p.at()),
                        when(not_quest_at(GRAND_TREE, 10)),
                        answers(&["ok then"]),
                        note("does the gnome Femi a one-time favour on the way in"),
                    ],
                ),
            ]
        })
        .facing(&[2])
        .written_for(&[Point::of(703, 531)]).into(),

        BARBARIAN_AGILITY_COURSE_NET_CLIMB_UP => every_scenery(677, |p: &Placed| {
            vec![scenery(677, p.plus(-1, 0), to(496, 1507), 10, &[click_at_tile(p.at())])]
        }).into(),

        // Needs the cart driver within 10 tiles.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/CartDriver.java#L118
        SHILO_CART_BRIMHAVEN_BOARD_SCENERY => every_scenery(768, |p: &Placed| {
            vec![scenery_menu(
                768,
                p.plus(-1, 0),
                to(468, 662),
                290,
                &[click_at_tile(p.at()), pays(item_id::COINS, 500), answers(&["yes"])],
            )]
        })
        .written_for(&[Point::of(419, 853)]).into(),

        // Placed only by the extra scenery locs; needs the driver within 10 tiles and Shilo Village done.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/database/WorldPopulator.java#L233
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/CartDriver.java#L134
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/CartDriver.java#L58
        BRIMHAVEN_CART_SHILO_BOARD_SCENERY => every_scenery(769, |p: &Placed| {
            vec![scenery_menu(
                769,
                p.plus(-1, 0),
                to(417, 855),
                290,
                &[
                    click_at_tile(p.at()),
                    pays(item_id::COINS, 500),
                    when(quest_complete(SHILO_VILLAGE)),
                    answers(&["yes"]),
                ],
            )]
        })
        .written_for(&[Point::of(465, 663)]).into(),

        // Only the cart at (384,851).
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L48
        SHILO_FARM_CART_CLIMB_E_W => scenery(613, from(386, 852), to(383, 852), 45, &[]),

        // From x < 386 the cart is crossed by its search command.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L60
        SHILO_FARM_CART_CLIMB_W_E => scenery_menu(
            613,
            from(383, 852),
            to(386, 852),
            230,
            &[click_at(384, 851), answers(&["nimble"]), second_command()],
        ),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L126
        ENTRANA_SHIP_PORT_SARIM_241 => every_scenery(241, |p: &Placed| {
            vec![scenery(241, p.plus(0, -1), to(263, 660), 80, &[click_at_tile(p.at())])]
        }).into(),
        ENTRANA_SHIP_PORT_SARIM_242 => every_scenery(242, |p: &Placed| {
            vec![scenery(242, p.plus(0, -1), to(263, 660), 80, &[click_at_tile(p.at())])]
        }).into(),
        ENTRANA_SHIP_PORT_SARIM_243 => every_scenery(243, |p: &Placed| {
            vec![scenery(243, p.plus(0, -1), to(263, 660), 80, &[click_at_tile(p.at())])]
        }).into(),

        HAZEEL_CAVE_ENTRANCE_ENTER => every_scenery(417, |p: &Placed| {
            vec![scenery(417, p.plus(-1, 0), to(617, 3479), 10, &[click_at_tile(p.at())])]
        }).into(),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/MagicalPool.java#L19
        MAGE_ARENA_MAGICAL_POOL_DESCEND_TO_GOD_SPELL_CHAMBER => every_scenery(1155, |p: &Placed| {
            vec![scenery(
                1155,
                p.plus(-1, 0),
                to(471, 3385),
                10,
                &[click_at_tile(p.at()), when(cache_at_least("mage_arena", 2))],
            )]
        }).into(),
        MAGE_ARENA_MAGICAL_POOL_RETURN_TO_KOLODIONS_CAVE => every_scenery(1166, |p: &Placed| {
            vec![scenery(1166, p.plus(-1, 0), to(447, 3373), 80, &[click_at_tile(p.at())])]
        }).into(),

        // Once the quest is complete both winches lower to one cavern.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/digsite/DigsiteWinch.java#L32
        DIG_SITE_WINCH_OPERATE_WEST_SHAFT => every_scenery(1095, |p: &Placed| {
            vec![scenery(
                1095,
                p.plus(0, 2),
                to(19, 3385),
                10,
                &[click_at_tile(p.at()), when(quest_complete(DIGSITE))],
            )]
        }).into(),
        DIG_SITE_WINCH_OPERATE_EAST_SHAFT => every_scenery(1053, |p: &Placed| {
            vec![scenery(
                1053,
                p.plus(-1, 0),
                to(19, 3385),
                10,
                &[click_at_tile(p.at()), when(quest_complete(DIGSITE))],
            )]
        }).into(),

        DIG_SITE_WINCH_ROPE_CLIMB_DOWN_WEST_SHAFT => every_scenery(1095, |p: &Placed| {
            vec![scenery(
                1095,
                p.plus(0, 2),
                to(26, 3346),
                80,
                &[
                    click_at_tile(p.at()),
                    when(Prereq::all(&[
                        not_quest_complete(DIGSITE),
                        cache("digsite_winshaft"),
                        cache("winch_rope_1"),
                        level(Skill::AGILITY, 10),
                    ])),
                ],
            )]
        }).into(),
        DIG_SITE_WINCH_ROPE_CLIMB_DOWN_EAST_SHAFT_BEFORE_STAGE_6 => every_scenery(1053, |p: &Placed| {
            vec![scenery(
                1053,
                p.plus(-1, 0),
                to(19, 3337),
                80,
                &[
                    click_at_tile(p.at()),
                    when(Prereq::all(&[
                        not_quest_at_least(DIGSITE, 6),
                        cache("digsite_winshaft"),
                        cache("winch_rope_2"),
                        level(Skill::AGILITY, 10),
                    ])),
                ],
            )]
        }).into(),
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/digsite/DigsiteWinch.java#L81
        DIG_SITE_WINCH_ROPE_CLIMB_DOWN_EAST_SHAFT_STAGE_6 => every_scenery(1053, |p: &Placed| {
            vec![scenery(
                1053,
                p.plus(-1, 0),
                to(19, 3385),
                80,
                &[
                    click_at_tile(p.at()),
                    when(Prereq::all(&[
                        quest_at(DIGSITE, 6),
                        cache("digsite_winshaft"),
                        cache("winch_rope_2"),
                        level(Skill::AGILITY, 10),
                    ])),
                ],
            )]
        }).into(),

        // The forester takes the toll before checking Woodcutting 55, and keeps it from a lower level.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/WoodcuttingGuild.java#L40
        MCGRUBORS_WOOD_FORESTER_TOLL => only_in(
            feature(Feature::WoodcuttingGuild),
            scenery_menu(
                356,
                from(560, 473),
                to(560, 472),
                150,
                &[
                    click_at(560, 472),
                    pays(item_id::COINS, 1000),
                    when(level(Skill::WOODCUTTING, 55)),
                    answers(&["here you go"]),
                    note("the forester must be near the gate"),
                ],
            ),
        ),

        // From x <= 564 Morris must be within 15 tiles.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/FishingContest.java#L529
        FISHING_CONTEST_GATE => every_scenery(scenery_id::GATE_WOODEN_FISHING_CONTEST_CLOSED, |p: &Placed| {
            by_side(
                player_x_at_most(564),
                |from, morris| {
                    Some(if morris {
                        scenery(
                            scenery_id::GATE_WOODEN_FISHING_CONTEST_CLOSED,
                            from,
                            p.do_gate_landing(from),
                            140,
                            &[
                                click_at_tile(p.at()),
                                awaits_dialog(),
                                when(carrying(item_id::FISHING_COMPETITION_PASS, 1)),
                            ],
                        )
                    } else {
                        scenery_menu(
                            scenery_id::GATE_WOODEN_FISHING_CONTEST_CLOSED,
                            from,
                            p.do_gate_landing(from),
                            60,
                            &[click_at_tile(p.at()), answers(&["compete again another day"])],
                        )
                    })
                },
                &[p.at(), p.plus(1, 0)],
            )
        })
        .facing(&[4])
        .written_for(&[Point::of(564, 492)]).into(),

        // The gates are shut only while a lever holds them. A shut one offers the climb only with
        // want_fixed_broken_mechanics, from the tile at the gate's x - 1, and lands on the gate's tile even when the
        // roll fails.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/ClockTower.java#L232
        CLOCK_TOWER_RAT_CAGE_INNER_GATE_CLIMB_W_E => scenery_menu(
            scenery_id::GATE_METAL_QUEST_CLOSED,
            from(589, 3475),
            to(590, 3475),
            20,
            &[click_at(590, 3475), answers(&["yes, climb the gate"])],
        ),
        CLOCK_TOWER_RAT_CAGE_OUTER_GATE_CLIMB_W_E => scenery_menu(
            scenery_id::GATE_METAL_QUEST_CLOSED,
            from(593, 3475),
            to(594, 3475),
            20,
            &[click_at(594, 3475), answers(&["yes, climb the gate"])],
        ),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/FishingContest.java#L541
        FISHING_CONTEST_GATE_ENTER_FISH_AROUND_AFTER_QUEST => only_in(
            rule(|r| r.post_quest_regions_open),
            every_scenery(scenery_id::GATE_WOODEN_FISHING_CONTEST_CLOSED, |p: &Placed| {
                vec![scenery_menu(
                    scenery_id::GATE_WOODEN_FISHING_CONTEST_CLOSED,
                    p.at(),
                    p.plus(1, 0),
                    220,
                    &[click_at_tile(p.at()), answers(&["fish around"]), when(quest_complete(FISHING_CONTEST))],
                )]
            })
            .facing(&[4])
            .written_for(&[Point::of(564, 492)]).into(),
        ),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L143
        LUMBRIDGE_ROWBOAT_EDGEVILLE => every_scenery(1242, |p: &Placed| {
            vec![scenery(1242, p.plus(0, 2), to(206, 449), 45, &[click_at_tile(p.at())])]
        }).into(),

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L131
        SCOT_RUTH_TUNNEL_CHAOS_ALTAR => every_scenery(1241, |p: &Placed| {
            vec![scenery(
                1241,
                p.plus(-1, 0),
                to(331, 213),
                45,
                &[click_at_tile(p.at()), when(cache(scot_ruth_tunnel_transport::KEY))],
            )]
        }).into(),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for c in SceneryCrossings::VALUES {
        out.extend(c.expand(env));
    }
    out
}
