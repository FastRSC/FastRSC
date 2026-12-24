// Translated from fastrsc/content/plugins/authentic/defaults/Ladders.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::tele_point::TelePoint;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_yell;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_lumbridge_carol::ALumbridgeCarol;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;

pub struct Ladders {
    me: Weak<Ladders>,
}
impl Ladders {
    pub fn new(cx: &Cx) -> Result<Rc<Ladders>> {
        Ok(Rc::new_cyclic(|me| Ladders { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Ladders> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn block_object_action(&self, cx: &Cx, obj: GameObject, command: String, player: Player) -> Result<bool> {
        return Ok((((((command == "climb-down") || (command == "go down")) || (command == "climb down"))
            || (command == "climb-up"))
            || (command == "go up"))
            || (command == "pull"));
    }
    pub async fn on_object_action(&self, cx: &Cx, obj: GameObject, command: String, player: Player) -> Result<()> {
        if (obj.get_id(cx)? == 487) && (!nn(&config(cx)?)?.member_world(cx)?) {
            player.message(cx, Some(&player.member_message(cx)?))?;
            return Ok(());
        } else if ((obj.get_id(cx)? == 79) && (obj.get_x(cx)? == 243)) && (obj.get_y(cx)? == 95) {
            player.message(cx, Some("Are you sure you want to go down to this lair?"))?;
            let menu: i32 = multi_player_strs(cx, player, &["Yes I take the risk!", "No stay up here."]).await?;
            if menu == 0 {
                player.message(cx, Some("You climb down the manhole and land in a water lair"))?;
                player.teleport(cx, 98, 2931)?;
            } else if menu == 1 {
                player.message(cx, Some("You decide to stay."))?;
            }
            //player.message("The new dungeon is available in a couple of minutes");
            //player.message("We are doing the decoration, please stay tuned.");
            return Ok(());
        } else if (obj.get_id(cx)? == 5)
            && (((obj.get_x(cx)? == 98) && (obj.get_y(cx)? == 2930))
                || ((obj.get_x(cx)? == 137) && (obj.get_y(cx)? == 2932)))
        {
            player.teleport(cx, 243, 96)?;
            player.message(cx, Some("You climb up the ladder"))?;
            return Ok(());
        } else if obj.get_id(cx)? == 629 {
            player.teleport(cx, 576, 3580)?;
            player.message(cx, Some("You go up the stairs"))?;
            return Ok(());
        } else if obj.get_id(cx)? == 621 {
            player.teleport(cx, 606, 3556)?;
            player.message(cx, Some("You go up the stairs"))?;
            return Ok(());
        } else if ((obj.get_id(cx)? == 223) && (obj.get_x(cx)? == 271)) && (obj.get_y(cx)? == 3340) {
            //Ladder from dwarven mine to lava forge
            if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))? {
                player.teleport_i32_i32_bool(cx, 329, 3419, false)?;
            } else {
                player.message(cx, Some("you don't have access to this area"))?;
            }
            return Ok(());
        } else if ((obj.get_id(cx)? == 5) && (obj.get_x(cx)? == 329)) && (obj.get_y(cx)? == 3418) {
            //Ladder from lava forge to dwarven mine
            player.teleport_i32_i32_bool(cx, 271, 3339, false)?;
            return Ok(());
        } else if obj.get_id(cx)? == 41 {
            if (obj.get_x(cx)? == 516) && (obj.get_y(cx)? == 1479) {
                // Legend's Guild second floor stairs up
                player.message(cx, Some("You go up the stairs"))?;
                player.teleport_i32_i32_bool(cx, 516, 2426, false)?;
                if player.get_config(cx)?.want_combat_odyssey(cx)? {
                    if CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::TALKED_TO_RADIMUS {
                        CombatOdyssey::meet_biggum(cx, player).await?;
                    } else if (((CombatOdyssey::get_intro_stage(cx, player)? != CombatOdyssey::NOT_STARTED)
                        && (CombatOdyssey::get_prestige(cx, Some(player))? < 1))
                        && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BIGGUM_FLODROT.id())?))
                        && (!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::BIGGUM_FLODROT.id())?)
                    {
                        CombatOdyssey::recover_biggum(cx, player).await?;
                    }
                }
                return Ok(());
            } else if (obj.get_x(cx)? == 316) && (obj.get_y(cx)? == 546) {
                // Rising Sun Inn (Falador) stairs up
                if player.get_config(cx)?.a_lumbridge_carol(cx)? {
                    let stage: i32 = ALumbridgeCarol::get_stage(cx, player)?;
                    if (stage < ALumbridgeCarol::PARTY_TIME) && (stage != ALumbridgeCarol::COMPLETED) {
                        let barmaid: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BARMAID.id(), 8)?;
                        if barmaid.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                barmaid,
                                &["You can't go up there right now", "We're preparing for a private event"],
                            )
                            .await?;
                        } else {
                            player.message(cx, Some("There is a sign that reads:"))?;
                            player.message(cx, Some("\"No entry. Preparing for a private event\""))?;
                        }
                        return Ok(());
                    }
                }
                player.message(cx, Some("You go up the stairs"))?;
                player.teleport_i32_i32_bool(cx, 316, 1493, false)?;
                return Ok(());
            }
        }
        let tele_point: Option<TelePoint> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_tele_point(cx, obj.get_location(cx)?, Some(&command))?;
        if tele_point.is_some() {
            player.teleport_i32_i32_bool(cx, nn(&tele_point)?.get_x(cx)?, nn(&tele_point)?.get_y(cx)?, false)?;
        } else if obj.get_id(cx)? == 487 {
            player.message(cx, Some("You pull the lever"))?;
            player.teleport(cx, 567, 3330)?;
            delay_none(cx).await?;
            if (player.get_x(cx)? == 567) && (player.get_y(cx)? == 3330) {
                display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
            }
        } else if obj.get_id(cx)? == 488 {
            player.message(cx, Some("You pull the lever"))?;
            player.teleport(cx, 282, 3019)?;
            delay_none(cx).await?;
            if (player.get_x(cx)? == 282) && (player.get_y(cx)? == 3019) {
                display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
            }
        } else if obj.get_id(cx)? == 349 {
            player.player_server_message(cx, MessageType::QUEST, Some("You pull the lever"))?;
            player.teleport(cx, 621, 596)?;
            delay_none(cx).await?;
            if (player.get_x(cx)? == 621) && (player.get_y(cx)? == 596) {
                display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
            }
        } else if obj.get_id(cx)? == 348 {
            let skip: bool = player.get_cache(cx)?.has_key(cx, Some("hide_wild_lever_warn"))?
                && player.get_cache(cx)?.get_boolean(cx, Some("hide_wild_lever_warn"))?;
            let mut teleport: bool = false;
            if !skip {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("warning pulling this lever will teleport you deep into the wilderness"),
                )?;
                player.player_server_message(cx, MessageType::QUEST, Some("Are you sure you wish to pull it?"))?;
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Yes I'm brave", "Eeep the wilderness no thankyou", "Yes please, don't show this message again"],
                )
                .await?;
                if (menu == 0) || (menu == 2) {
                    if menu == 2 {
                        player.get_cache(cx)?.store(cx, Some("hide_wild_lever_warn"), true)?;
                    }
                    teleport = true;
                }
            }
            if skip || teleport {
                player.message(cx, Some("you pull the lever"))?;
                player.teleport(cx, 180, 128)?;
                display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
                delay_none(cx).await?;
                if (player.get_x(cx)? == 180) && (player.get_y(cx)? == 128) {
                    display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
                }
            }
        } else if obj.get_id(cx)? == 776 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PARAMAYA_REST_TICKET.id(), Some(false))? {
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::PARAMAYA_REST_TICKET.id())?))?;
                player.message(cx, Some("The barman takes your ticket and allows you up to"))?;
                player.message(cx, Some("the dormitory."))?;
                player.teleport(cx, 395, 2713)?;
                player.message(cx, Some("You climb up the ladder"))?;
            } else {
                let kaleb: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KALEB.id(), 10)?;
                if kaleb.is_some() {
                    player.message(cx, Some("You need a ticket to access the dormitory"))?;
                    npcsay(
                        cx,
                        Some(player),
                        kaleb,
                        &["You can buy a ticket to the dormitory from me.", "And have a lovely nights rest."],
                    )
                    .await?;
                } else {
                    player.message(cx, Some("Kaleb is busy at the moment."))?;
                }
            }
        } else if ((obj.get_id(cx)? == 198) && (obj.get_x(cx)? == 251)) && (obj.get_y(cx)? == 468) {
            // Prayer
            // Guild
            // Ladder
            if !player.get_cache(cx)?.has_key(cx, Some("prayer_guild"))? {
                let abbot: Option<Npc> =
                    player.get_world(cx)?.get_npc(cx, NpcId::ABBOT_LANGLEY.id(), 249, 252, 458, 468)?;
                if abbot.is_some() {
                    npcsay(cx, Some(player), abbot, &["Only members of our order can go up there"]).await?;
                    let op: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        abbot,
                        false,
                        &["Well can i join your order?", "Oh sorry"],
                    )
                    .await?;
                    if op == 0 {
                        say(cx, Some(player), abbot, &["Well can I join your order?"]).await?;
                        if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? >= 31 {
                            npcsay(
                                cx,
                                Some(player),
                                abbot,
                                &["Ok I see you are someone suitable for our order", "You may join"],
                            )
                            .await?;
                            player.get_cache(cx)?.set(cx, "prayer_guild", 1)?;
                            player.teleport_i32_i32_bool(cx, 251, 1411, false)?;
                            player.message(cx, Some("You climb up the ladder"))?;
                        } else {
                            npcsay(cx, Some(player), abbot, &["No I feel you are not devout enough"]).await?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("You need a prayer level of 31"))?;
                        }
                    } else if op == 1 {
                        say(cx, Some(player), abbot, &["Oh Sorry"]).await?;
                    }
                } else {
                    player.message(cx, Some("Abbot Langley is busy at the moment."))?;
                }
            } else {
                player.teleport_i32_i32_bool(cx, 251, 1411, false)?;
                player.message(cx, Some("You climb up the ladder"))?;
            }
        } else if ((obj.get_id(cx)? == 223) && (obj.get_x(cx)? == 274)) && (obj.get_y(cx)? == 566) {
            // Mining
            // Guild
            // Ladder
            if get_current_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? < 60 {
                let dwarf: Option<Npc> =
                    player.get_world(cx)?.get_npc(cx, NpcId::DWARF_MINING_GUILD.id(), 272, 277, 563, 567)?;
                if dwarf.is_some() {
                    npc_yell(cx, player, dwarf, &["Sorry only the top miners are allowed in there"])?;
                }
                delay(cx, 2).await?;
                player.message(cx, Some("You need a mining level of 60 to enter"))?;
            } else {
                player.teleport_i32_i32_bool(cx, 274, 3397, false)?;
            }
        } else if obj.get_id(cx)? == 199 {
            // ladder to black hole
            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DISK_OF_RETURNING.id(), Some(false))? {
                mes(cx, &["you seem to be missing a disk to use the ladder"])?;
                delay(cx, 3).await?;
            } else {
                mes(cx, &["You climb down the ladder"])?;
                delay(cx, 2).await?;
                let off_x: i32 = data_conversions::random(cx, 0, 4)? - 2;
                let off_y: i32 = data_conversions::random(cx, 0, 4)? - 2;
                player.teleport(cx, 305 + off_x, 3300 + off_y)?;
                action_sender::send_player_on_black_hole(cx, player)?;
            }
        } else if ((obj.get_id(cx)? == 342) && (obj.get_x(cx)? == 611)) && (obj.get_y(cx)? == 601) {
            let paladin_guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::PALADIN.id(), 4)?;
            if paladin_guard.is_some() {
                npc_yell(cx, player, paladin_guard, &["Stop right there"])?;
                nn(&paladin_guard)?.set_chasing(cx, Some(player))?;
                delay(cx, 2).await?;
                if player.in_combat(cx)? {
                    return Ok(());
                }
            }
            let coords: Arr<i32> = self.coord_modifier(cx, player, true, obj)?;
            player.teleport_i32_i32_bool(cx, coords.get(0)?, coords.get(1)?, false)?;
            player.message(
                cx,
                Some(&format!(
                    "You {} the {}",
                    command.replace("-", " "),
                    fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
                )),
            )?;
        } else if ((obj.get_id(cx)? == 249) && (obj.get_x(cx)? == 98)) && (obj.get_y(cx)? == 3537) {
            // lost city (Zanaris) ladder
            let ladder_attendant: Option<Npc> =
                player.get_world(cx)?.get_npc(cx, NpcId::FAIRY_LADDER_ATTENDANT.id(), 99, 99, 3537, 3537)?;
            if ladder_attendant.is_some() {
                npcsay(
                    cx,
                    Some(player),
                    ladder_attendant,
                    &[
                        "This ladder leaves Zanaris",
                        "It leads to near Al Kharid in your mortal realm",
                        "You won't be able to return this way",
                        "Are you sure you have sampled your fill of delights from our market?",
                    ],
                )
                .await?;
                let m: i32 = multi(
                    cx,
                    player,
                    ladder_attendant,
                    &["I think I'll stay down here a bit longer", "Yes, I'm ready to leave"],
                )
                .await?;
                if m == 1 {
                    player.message(cx, Some("You climb up the ladder"))?;
                    player.teleport_i32_i32_bool(cx, 98, 706, false)?;
                }
            }
        } else if ((obj.get_id(cx)? == 1187) && (obj.get_x(cx)? == 446)) && (obj.get_y(cx)? == 3367) {
            player.teleport_i32_i32_bool(cx, 222, 110, false)?;
        } else if ((obj.get_id(cx)? == 331) && (obj.get_x(cx)? == 150)) && (obj.get_y(cx)? == 558) {
            player.teleport_i32_i32_bool(cx, 151, 1505, false)?;
        } else if (((obj.get_id(cx)? == 6) && (obj.get_x(cx)? == 282)) && (obj.get_y(cx)? == 185))
            && (!nn(&config(cx)?)?.member_world(cx)?)
        {
            player.message(cx, Some(&player.member_message(cx)?))?;
        } else if ((obj.get_id(cx)? == 6) && (obj.get_x(cx)? == 148)) && (obj.get_y(cx)? == 1507) {
            player.teleport_i32_i32_bool(cx, 148, 563, false)?;
        } else if ((command == "climb-up") || (command == "climb up")) || (command == "go up") {
            let coords: Arr<i32> = self.coord_modifier(cx, player, true, obj)?;
            player.teleport_i32_i32_bool(cx, coords.get(0)?, coords.get(1)?, false)?;
            player.message(
                cx,
                Some(&format!(
                    "You {} the {}",
                    command.replace("-", " "),
                    fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
                )),
            )?;
        } else if ((command == "climb-down") || (command == "climb down")) || (command == "go down") {
            let coords: Arr<i32> = self.coord_modifier(cx, player, false, obj)?;
            player.teleport_i32_i32_bool(cx, coords.get(0)?, coords.get(1)?, false)?;
            player.message(
                cx,
                Some(&format!(
                    "You {} the {}",
                    command.replace("-", " "),
                    fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
                )),
            )?;
        }
        Ok(())
    }
    pub fn coord_modifier(&self, cx: &Cx, player: Player, up: bool, object: GameObject) -> Result<Arr<i32>> {
        if nn(&object.get_game_object_def(cx)?)?.get_height(cx)? <= 1 {
            return Ok(arr![player.get_x(cx)?, formulae::get_new_y(cx, player.get_y(cx)?, up)?,]);
        }
        let coords: Arr<i32> = arr![object.get_x(cx)?, formulae::get_new_y(cx, object.get_y(cx)?, up)?,];
        match object.get_direction(cx)? {
            0 => {
                coords.set(
                    1,
                    coords.get(1)? - (if up { -nn(&object.get_game_object_def(cx)?)?.get_height(cx)? } else { 1 }),
                )?;
            }
            2 => {
                coords.set(
                    0,
                    coords.get(0)? - (if up { -nn(&object.get_game_object_def(cx)?)?.get_height(cx)? } else { 1 }),
                )?;
            }
            4 => {
                coords.set(
                    1,
                    coords.get(1)? + (if up { -1 } else { nn(&object.get_game_object_def(cx)?)?.get_height(cx)? }),
                )?;
            }
            6 => {
                coords.set(
                    0,
                    coords.get(0)? + (if up { -1 } else { nn(&object.get_game_object_def(cx)?)?.get_height(cx)? }),
                )?;
            }
            _ => {}
        }
        return Ok(coords.clone());
    }
}
