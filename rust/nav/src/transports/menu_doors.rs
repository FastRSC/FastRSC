//! `openrsc.nav.transports.MenuDoors`.

use std::sync::Arc;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::door;
use crate::transports::spec::every_placement::{Placed, every_boundary};
use crate::transports::spec::menu_door::menu_door;
use crate::transports::spec::rows::{
    answers, cache, from, not_quest_complete, note, pays, quest_at_least, sequenced, to, when,
};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::transport_spec::Spec;

registry_enum! {
    /// Doors and windows whose click opens a menu, answered from the row, before the player is let through.
    pub enum MenuDoors: Registry::MenuDoors {
        /// The combination is B, R, A, D, asked one dial at a time; "postition" is the server's spelling.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/TribalTotem.java#L484>.
        TRIBAL_TOTEM_DIAL_DOOR_S_N => menu_door(
            98,
            561,
            586,
            0,
            from(561, 585),
            to(561, 586),
            90,
            &[
                answers(&["position b"]),
                answers(&["position r"]),
                answers(&["postition a"]),
                answers(&["position d"]),
                sequenced(),
            ],
        ),
        TRIBAL_TOTEM_DIAL_DOOR_N_S => menu_door(
            98,
            561,
            586,
            0,
            from(561, 586),
            to(561, 585),
            90,
            &[
                answers(&["position b"]),
                answers(&["position r"]),
                answers(&["postition a"]),
                answers(&["position d"]),
                sequenced(),
            ],
        ),

        /// Going in anyway, past the guard's warning, sets a Black Knight within 7 tiles on the player.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/BlackKnightsFortress.java#L342>.
        BLACK_KNIGHT_MEETING_DOOR_IN_W_E =>
            menu_door(39, 275, 439, 1, from(274, 439), to(275, 439), 170, &[answers(&["anyway", "going in"])]),
        BLACK_KNIGHT_MEETING_DOOR_OUT_E_W => menu_door(39, 275, 439, 1, from(275, 439), to(274, 439), 10, &[]),

        /// Each try is a coin toss; a miss asks again, and the same answer takes the retry.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L3328>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L3332>.
        TOURIST_TRAP_JAIL_WINDOW_OUT => menu_door(
            178,
            90,
            802,
            1,
            from(89, 802),
            to(90, 802),
            260,
            &[answers(&["bend the bar"]), note("a coin toss; a failure offers another try")],
        ),
        TOURIST_TRAP_JAIL_WINDOW_IN => menu_door(
            178,
            90,
            802,
            1,
            from(90, 802),
            to(89, 802),
            320,
            &[answers(&["bend the bar"]), note("a coin toss; a failure offers another try")],
        ),

        /// The first click only asks for a gift; the guard takes the rock cake on the next, and puts the player on
        /// (663,812).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L477>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L567>.
        GU_TANOTH_SW_BATTLEMENT_811_E_W_ROCK_CAKE => menu_door(
            195,
            665,
            811,
            1,
            from(665, 811),
            to(663, 812),
            500,
            &[answers(&["friend"]), pays(item_id::ROCK_CAKE, 1), when(ogre_gift_not_yet_given())],
        ),
        GU_TANOTH_SW_BATTLEMENT_812_E_W_ROCK_CAKE => menu_door(
            195,
            665,
            812,
            1,
            from(665, 812),
            to(663, 812),
            500,
            &[answers(&["friend"]), pays(item_id::ROCK_CAKE, 1), when(ogre_gift_not_yet_given())],
        ),

        /// Each side's doorman asks a diamond; the handler finds him by the player's own tile (x 115 or 116, y 3538
        /// or 3539), which only these two doors' flanks are.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L813>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/DoorAction.java#L842>.
        LOST_CITY_MARKET_DOOR_A_W_E => menu_door(
            67, 116, 3537, 1, from(115, 3537), to(116, 3537), 170, &[answers(&["okay"]), pays(item_id::DIAMOND, 1)],
        ),
        LOST_CITY_MARKET_DOOR_A_E_W => menu_door(
            67, 116, 3537, 1, from(116, 3537), to(115, 3537), 160, &[answers(&["okay"]), pays(item_id::DIAMOND, 1)],
        ),
        LOST_CITY_MARKET_DOOR_B_S_N => menu_door(
            67, 117, 3539, 0, from(117, 3538), to(117, 3539), 170, &[answers(&["okay"]), pays(item_id::DIAMOND, 1)],
        ),
        LOST_CITY_MARKET_DOOR_B_N_S => menu_door(
            67, 117, 3539, 0, from(117, 3539), to(117, 3538), 170, &[answers(&["okay"]), pays(item_id::DIAMOND, 1)],
        ),

        /// The gap moves the player to the railing's z - 1 from its own row, else onto its row, so only a dir-0
        /// railing is a crossing.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassDungeonFloor.java#L138>.
        UPASS_KALRAG_RAILING => Arc::new(every_boundary(171, |p| {
            if p.dir != 0 {
                Vec::new()
            } else {
                vec![
                    menu_door(
                        171,
                        p.x,
                        p.z,
                        0,
                        p.at(),
                        p.plus(0, -1),
                        90,
                        &[answers(&["lets do it"]), when(kalrag())],
                    ),
                    menu_door(
                        171,
                        p.x,
                        p.z,
                        0,
                        p.plus(0, -1),
                        p.at(),
                        90,
                        &[answers(&["lets do it"]), when(kalrag())],
                    ),
                ]
            }
        })),

        /// From y <= 844 the door puts the player out on (400,845) free; from anywhere else Yohnus asks 20 coins to
        /// let them in to (400,844).
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/Yohnus.java#L105>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/Yohnus.java#L125>.
        SHILO_BLACKSMITH_DOOR => Arc::new(every_boundary(165, blacksmiths_door).written_for(&[Point::of(400, 845)])),
    }
}

fn blacksmiths_door(p: &Placed) -> Vec<Spec> {
    let mut out = Vec::with_capacity(2);
    for from in [door::low_flank(true, p.x, p.z, p.dir), door::high_flank(true, p.x, p.z, p.dir)] {
        let Some(from) = from else {
            return Vec::new();
        };
        out.push(if from.y <= 844 {
            menu_door(165, p.x, p.z, p.dir, from, Point::of(400, 845), 40, &[])
        } else {
            menu_door(
                165,
                p.x,
                p.z,
                p.dir,
                from,
                Point::of(400, 844),
                190,
                &[answers(&["use furnace"]), pays(item_id::COINS, 20)],
            )
        });
    }
    out
}

fn kalrag() -> Prereq {
    Prereq::any(&[quest_at_least(QuestId::UNDERGROUND_PASS, 7), cache("doll_of_iban")])
}

// A guard that has its gift, or once the quest is done, lets the player over without a cake:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java#L454
fn ogre_gift_not_yet_given() -> Prereq {
    Prereq::all(&[Prereq::not_fact(Fact::cache_bool("has_ogre_gift", true)), not_quest_complete(QuestId::WATCHTOWER)])
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for d in MenuDoors::VALUES {
        out.extend(d.expand(env));
    }
    out
}
