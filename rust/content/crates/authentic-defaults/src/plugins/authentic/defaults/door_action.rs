// Translated from fastrsc/content/plugins/authentic/defaults/DoorAction.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::boundary_id::BoundaryId;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_door_game_object_player_i32;
use fastrsc_content_api::api::plugins::functions::do_gate;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object_i32_point;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::misc::woodcutting_guild::WoodcuttingGuild;

pub struct DoorAction {
    me: Weak<DoorAction>,
}
impl DoorAction {
    pub fn new(cx: &Cx) -> Result<Rc<DoorAction>> {
        Ok(Rc::new_cyclic(|me| DoorAction { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DoorAction> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn block_wall_object_action(&self, cx: &Cx, obj: GameObject, click: i32, player: Player) -> Result<bool> {
        if ((fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_door_def(cx)?)?.name(cx)?)?).contains("door")
            || fastrsc_java::string::equals_ignore_case(&nn(&nn(&obj.get_door_def(cx)?)?.name(cx)?)?, "door"))
            || fastrsc_java::string::equals_ignore_case(
                &nn(&nn(&obj.get_door_def(cx)?)?.name(cx)?)?,
                "odd looking wall",
            ))
            || fastrsc_java::string::equals_ignore_case(&nn(&nn(&obj.get_door_def(cx)?)?.name(cx)?)?, "doorframe")
        {
            return Ok(true);
        }
        // Tutorial Doors
        if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_START_GUIDE.id()) && (obj.get_x(cx)? == 222))
            && (obj.get_y(cx)? == 743)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_CONTROLS_GUIDE.id()) && (obj.get_x(cx)? == 224))
            && (obj.get_y(cx)? == 737)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_COMBAT_INSTRUCTOR.id()) && (obj.get_x(cx)? == 220))
            && (obj.get_y(cx)? == 727)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_COOKING_INSTRUCTOR.id()) && (obj.get_x(cx)? == 212))
            && (obj.get_y(cx)? == 729)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_FINANCIAL_ADVISOR.id()) && (obj.get_x(cx)? == 206))
            && (obj.get_y(cx)? == 730)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_FISHING_INSTRUCTOR.id()) && (obj.get_x(cx)? == 201))
            && (obj.get_y(cx)? == 734)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_MINING_INSTRUCTOR.id()) && (obj.get_x(cx)? == 198))
            && (obj.get_y(cx)? == 746)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_BANK_ASSISTANT.id()) && (obj.get_x(cx)? == 204))
            && (obj.get_y(cx)? == 752)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_QUEST_ADVISOR.id()) && (obj.get_x(cx)? == 209))
            && (obj.get_y(cx)? == 754)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_WILDERNESS_GUIDE.id()) && (obj.get_x(cx)? == 217))
            && (obj.get_y(cx)? == 760)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_MAGIC_INSTRUCTOR.id()) && (obj.get_x(cx)? == 222))
            && (obj.get_y(cx)? == 760)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_FATIGUE_EXPERT.id()) && (obj.get_x(cx)? == 226))
            && (obj.get_y(cx)? == 760)
        {
            return Ok(true);
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_COMMUNITY_INSTRUCTOR.id()) && (obj.get_x(cx)? == 230))
            && (obj.get_y(cx)? == 759)
        {
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn on_wall_object_action(&self, cx: &Cx, obj: GameObject, click: i32, player: Player) -> Result<()> {
        // Door's lock needs to be picked, or needs a key.
        if self.block_inv_use_on_wall_object(cx, obj, None, player)? {
            player.message(cx, Some("The door is locked"))?;
            return Ok(());
        }
        // Tutorial Doors
        if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_START_GUIDE.id()) && (obj.get_x(cx)? == 222))
            && (obj.get_y(cx)? == 743)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 10)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to a guide before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_CONTROLS_GUIDE.id()) && (obj.get_x(cx)? == 224))
            && (obj.get_y(cx)? == 737)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 15)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("Speak to the controls guide before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_COMBAT_INSTRUCTOR.id()) && (obj.get_x(cx)? == 220))
            && (obj.get_y(cx)? == 727)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 25)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("Speak to the combat instructor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_COOKING_INSTRUCTOR.id()) && (obj.get_x(cx)? == 212))
            && (obj.get_y(cx)? == 729)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 35)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to a cooking instructor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_FINANCIAL_ADVISOR.id()) && (obj.get_x(cx)? == 206))
            && (obj.get_y(cx)? == 730)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 40)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to a finance advisor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_FISHING_INSTRUCTOR.id()) && (obj.get_x(cx)? == 201))
            && (obj.get_y(cx)? == 734)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 45)
            {
                do_door(cx, obj, player)?;
            } else {
                player
                    .message(cx, Some("You should speak to the fishing instructor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_MINING_INSTRUCTOR.id()) && (obj.get_x(cx)? == 198))
            && (obj.get_y(cx)? == 746)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 55)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to the mining instructor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_BANK_ASSISTANT.id()) && (obj.get_x(cx)? == 204))
            && (obj.get_y(cx)? == 752)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 60)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to a bank assistant before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_QUEST_ADVISOR.id()) && (obj.get_x(cx)? == 209))
            && (obj.get_y(cx)? == 754)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 65)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to the quest advisor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_WILDERNESS_GUIDE.id()) && (obj.get_x(cx)? == 217))
            && (obj.get_y(cx)? == 760)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 70)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to the wilderness guide before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_MAGIC_INSTRUCTOR.id()) && (obj.get_x(cx)? == 222))
            && (obj.get_y(cx)? == 760)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 80)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to a magic instructor before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_FATIGUE_EXPERT.id()) && (obj.get_x(cx)? == 226))
            && (obj.get_y(cx)? == 760)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 90)
            {
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("You should speak to a fatigue expert before going through this door"))?;
            }
        } else if ((obj.get_id(cx)? == BoundaryId::DOOR_CONTINUE_COMMUNITY_INSTRUCTOR.id()) && (obj.get_x(cx)? == 230))
            && (obj.get_y(cx)? == 759)
        {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? >= 100)
            {
                do_door(cx, obj, player)?;
            } else {
                player
                    .message(cx, Some("You should speak to the community instructor before going through this door"))?;
            }
        }
        'sw1: {
            match BoundaryId::get_by_id(cx, obj.get_id(cx)?)? {
                BoundaryId::DOOR_MELZAR_BASEMENT_FROM_OUTSIDE_OR_EXIT => {
                    // Dragon Slayer: Door out of maze near entrance
                    // + escape doors of basement
                    // all are openable from east (inside room) and locked on west side (outside room)
                    if player.get_x(cx)? == (obj.get_x(cx)? - 1) {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("this door is locked"))?;
                    }
                }
                BoundaryId::DOOR_EXIT_GRAND_TREE => {
                    // Grand Tree: main door (outside)
                    mes(cx, &["you open the door"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 703, 455)?;
                    player.message(cx, Some("and walk through"))?;
                }
                BoundaryId::DOOR_ENTER_GRAND_TREE => {
                    // Grand Tree: main door (inside)
                    mes(cx, &["you open the door"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 416, 165)?;
                    player.message(cx, Some("and walk through"))?;
                }
                BoundaryId::DOOR_SHIPYARD_FOREMAN => {
                    // Karamja: shipyard gate (401, 762)
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? >= 8 {
                        if player.get_x(cx)? >= 407 {
                            do_door(cx, obj, player)?;
                            player.message(cx, Some("you open the door"))?;
                            player.message(cx, Some("and walk through"))?;
                        } else {
                            player.message(cx, Some("the door is locked"))?;
                        }
                    }
                }
                BoundaryId::DOOR_HEROS_GUILD => {
                    // Hero's Guild: main door
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)? == (-1) {
                        do_door(cx, obj, player)?;
                    } else {
                        let achetties: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ACHETTIES.id(), 10)?;
                        match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)? {
                            0 => {
                                nn(&achetties)?.initialize_talk_script(cx, player)?;
                            }
                            1 | 2 => {
                                npcsay(
                                    cx,
                                    Some(player),
                                    achetties,
                                    &["Greetings welcome to the hero's guild", "How goes thy quest?"],
                                )
                                .await?;
                                if (player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::RED_FIREBIRD_FEATHER.id(),
                                    Some(false),
                                )? && player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::MASTER_THIEF_ARMBAND.id(),
                                    Some(false),
                                )?) && player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::LAVA_EEL.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), achetties, &["I have all the things needed"]).await?;
                                    player
                                        .send_quest_complete(
                                            cx,
                                            fastrsc_content_api::api::constants::quests::HEROS_QUEST,
                                        )
                                        .await?;
                                } else {
                                    say(cx, Some(player), achetties, &["It's tough, I've not done it yet"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        achetties,
                                        &[
                                            "Remember you need the feather of an Entrana firebird",
                                            "A master thief armband",
                                            "And a cooked lava eel",
                                        ],
                                    )
                                    .await?;
                                    let opt2: i32 = multi_player_npc_bool_strs(
                                        cx,
                                        player,
                                        achetties,
                                        false,
                                        &[
                                            "Any hints on getting the armband?",
                                            "Any hints on getting the feather?",
                                            "Any hints on getting the eel?",
                                            "I'll start looking for all those things then",
                                        ],
                                    )
                                    .await?;
                                    //do not send over
                                    if opt2 == 0 {
                                        say(
                                            cx,
                                            Some(player),
                                            achetties,
                                            &["Any hints on getting the thieves armband?"],
                                        )
                                        .await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            achetties,
                                            &["I'm sure you have relevant contacts to find out about that"],
                                        )
                                        .await?;
                                    } else if opt2 == 1 {
                                        say(cx, Some(player), achetties, &["Any hints on getting the feather?"])
                                            .await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            achetties,
                                            &["Not really - Entrana firebirds live on Entrana"],
                                        )
                                        .await?;
                                    } else if opt2 == 2 {
                                        say(cx, Some(player), achetties, &["Any hints on getting the eel?"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            achetties,
                                            &["Maybe go and find someone who knows a lot about fishing?"],
                                        )
                                        .await?;
                                    } else if opt2 == 3 {
                                        say(
                                            cx,
                                            Some(player),
                                            achetties,
                                            &["I'll start looking for all those things then"],
                                        )
                                        .await?;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                BoundaryId::DOOR_PHOENIX_WEAPON_KEY => {
                    self.replace_game_object_game_object_player_i32_bool(
                        cx,
                        obj,
                        player,
                        BoundaryId::DOORFRAME.id(),
                        true,
                    )?;
                }
                BoundaryId::DOORFRAME => {
                    self.replace_game_object_game_object_player_i32_bool(
                        cx,
                        obj,
                        player,
                        BoundaryId::DOOR.id(),
                        false,
                    )?;
                }
                BoundaryId::DOOR => {
                    self.replace_game_object_game_object_player_i32_bool(
                        cx,
                        obj,
                        player,
                        BoundaryId::DOORFRAME.id(),
                        true,
                    )?;
                }
                BoundaryId::JAIL_DOOR_SHANTAY_PASS => {
                    // Alkharid: Shantay Pass jail door
                    if !player.get_cache(cx)?.has_key(cx, Some("shantay_jail"))? {
                        player.message(cx, Some("The door opens."))?;
                        player.message(cx, Some(""))?;
                        // strange.
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("This door is locked."))?;
                        if player.get_x(cx)? >= 66 {
                            // on the side of the jail
                            let shantay: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SHANTAY.id(), 8)?;
                            if shantay.is_some() {
                                player.message(cx, Some("Shantay saunters over to talk with you."))?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    shantay,
                                    &[
                                        "If you want to be let out, you have to pay a fine of five gold.",
                                        "Do you want to pay now?",
                                    ],
                                )
                                .await?;
                                let pay: i32 =
                                    multi(cx, player, shantay, &["Yes, Ok.", "No thanks, you're not having my money."])
                                        .await?;
                                if pay == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        shantay,
                                        &["Good, I see that you have come to your senses."],
                                    )
                                    .await?;
                                    if player
                                        .get_carried_items(cx)?
                                        .get_inventory(cx)?
                                        .count_id_i32(cx, ItemId::COINS.id())?
                                        >= 5
                                    {
                                        mes(cx, &["You hand over five gold pieces to Shantay."])?;
                                        delay(cx, 3).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            shantay,
                                            &["Great Effendi, now please try to keep the peace."],
                                        )
                                        .await?;
                                        mes(cx, &["Shantay unlocks the door to the cell."])?;
                                        delay(cx, 3).await?;
                                        // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                        if player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?
                                            == ((-1) as i64)
                                        {
                                            return Ok(());
                                        }
                                        player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                    } else {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            shantay,
                                            &[
                                                "You don't have that kind of cash on you I see.",
                                                "But perhaps you have some in your bank?",
                                                "You can transfer some money from your bank and pay the fine.",
                                                "or you will be sent to a maximum security prison in Port Sarim.",
                                                "Which is it going to be?",
                                            ],
                                        )
                                        .await?;
                                        let menu8: i32 = multi_player_npc_bool_strs(
                                            cx,
                                            player,
                                            shantay,
                                            false,
                                            &["I'll pay the fine.", "I'm not paying the fine!"],
                                        )
                                        .await?;
                                        //do not send over
                                        if menu8 == 0 {
                                            say(cx, Some(player), shantay, &["I'll pay the fine."]).await?;
                                            if player.is_iron_man(cx, 2)? {
                                                player.message(
                                                    cx,
                                                    Some("As an Ultimate Ironman, you cannot use the bank."),
                                                )?;
                                                return Ok(());
                                            }
                                            npcsay(
                                                cx,
                                                Some(player),
                                                shantay,
                                                &["Ok then..., you'll need access to your bank."],
                                            )
                                            .await?;
                                            player.set_accessing_bank(cx, true)?;
                                            action_sender::show_bank(cx, player)?;
                                            player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                        } else if menu8 == 1 {
                                            say(cx, Some(player), shantay, &["No thanks, you're not having my money."])
                                                .await?;
                                            self.send_to_port_sarim(cx, player, shantay, 1).await?;
                                        }
                                    }
                                } else if pay == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        shantay,
                                        &[
                                            "You have a choice.",
                                            "You can either pay five gold pieces or...",
                                            "You can be transported to a maximum security prison in Port Sarim.",
                                            "Will you pay the five gold pieces?",
                                        ],
                                    )
                                    .await?;
                                    let menu7: i32 =
                                        multi(cx, player, shantay, &["Yes, Ok.", "No, do your worst!"]).await?;
                                    if menu7 == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            shantay,
                                            &["Good, I see that you have come to your senses."],
                                        )
                                        .await?;
                                        if player
                                            .get_carried_items(cx)?
                                            .get_inventory(cx)?
                                            .count_id_i32(cx, ItemId::COINS.id())?
                                            >= 5
                                        {
                                            mes(cx, &["You hand over five gold pieces to Shantay."])?;
                                            delay(cx, 3).await?;
                                            npcsay(
                                                cx,
                                                Some(player),
                                                shantay,
                                                &["Great Effendi, now please try to keep the peace."],
                                            )
                                            .await?;
                                            mes(cx, &["Shantay unlocks the door to the cell."])?;
                                            delay(cx, 3).await?;
                                            // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                            if player
                                                .get_carried_items(cx)?
                                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?
                                                == ((-1) as i64)
                                            {
                                                return Ok(());
                                            }
                                            player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                        } else {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                shantay,
                                                &[
                                                    "You don't have that kind of cash on you I see.",
                                                    "But perhaps you have some in your bank?",
                                                    "You can transfer some money from your bank and pay the fine.",
                                                    "or you will be sent to a maximum security prison in Port Sarim.",
                                                    "Which is it going to be?",
                                                ],
                                            )
                                            .await?;
                                            let menu8: i32 = multi_player_npc_bool_strs(
                                                cx,
                                                player,
                                                shantay,
                                                false,
                                                &["I'll pay the fine.", "I'm not paying the fine!"],
                                            )
                                            .await?;
                                            //do not send over
                                            if menu8 == 0 {
                                                say(cx, Some(player), shantay, &["I'll pay the fine."]).await?;
                                                if player.is_iron_man(cx, 2)? {
                                                    player.message(
                                                        cx,
                                                        Some("As an Ultimate Ironman, you cannot use the bank."),
                                                    )?;
                                                    return Ok(());
                                                }
                                                npcsay(
                                                    cx,
                                                    Some(player),
                                                    shantay,
                                                    &["Ok then..., you'll need access to your bank."],
                                                )
                                                .await?;
                                                player.set_accessing_bank(cx, true)?;
                                                action_sender::show_bank(cx, player)?;
                                                player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
                                            } else if menu8 == 1 {
                                                say(
                                                    cx,
                                                    Some(player),
                                                    shantay,
                                                    &["No thanks, you're not having my money."],
                                                )
                                                .await?;
                                                self.send_to_port_sarim(cx, player, shantay, 1).await?;
                                            }
                                        }
                                    } else if menu7 == 1 {
                                        self.send_to_port_sarim(cx, player, shantay, 0).await?;
                                    }
                                }
                            }
                        }
                    }
                }
                /* TEMPLE OF IKOV DOORS **/
                BoundaryId::DOOR_LUCIEN_HIDEOUT => {
                    //
                    if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)? >= 1)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-1)))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-2))
                    {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        mes(cx, &["The door doesn't open"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["No one seems to be in"])?;
                        delay(cx, 3).await?;
                    }
                }
                BoundaryId::DOOR_TEMPLE_IKOV_FIRE_WARRIOR => {
                    // Temple of Ikov: Jail door near Fire Warrior (546, 3302)
                    if (player.get_cache(cx)?.has_key(cx, Some("killedLesarkus"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-1)))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-2))
                    {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        mes(cx, &["The fire warrior's eyes glow"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The fire warrior glares at the door"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The door handle is too hot to handle"])?;
                        delay(cx, 3).await?;
                    }
                }
                BoundaryId::DOOR_TEMPLE_IKOV_LEVER_PULL => {
                    // Temple of Ikov: Door deeper into tunnel (545, 3307)
                    if (player.get_cache(cx)?.has_key(cx, Some("completeLever"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-1)))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-2))
                    {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door won't open"))?;
                    }
                }
                BoundaryId::DOOR_TEMPLE_IKOV_ICE_ARROW => {
                    // Temple of Ikov: Door to Ice Spiders (536, 3349)
                    if ((player.get_cache(cx)?.has_key(cx, Some("openSpiderDoor"))? || (player.get_x(cx)? >= 536))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-1)))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                            == (-2))
                    {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door won't open"))?;
                    }
                }
                BoundaryId::DOOR_TEMPLE_IKOV_FEAR_ROOM => {
                    // Temple of Ikov: First door (533, 3342)
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::PENDANT_OF_LUCIEN.id())?
                        || ((player.get_y(cx)? >= 3335) && (player.get_y(cx)? <= 3341))
                    {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        mes(cx, &["As you reach to open the door"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["A great terror comes over you"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You decide you'll not open this door today"])?;
                        delay(cx, 3).await?;
                    }
                }
                BoundaryId::DOOR_TEMPLE_IKOV_LEVER_PIECE => {
                    // Temple of Ikov: Bridge door (546, 3328)
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::BOOTS_OF_LIGHTFOOTEDNESS.id())?
                        || (player.get_x(cx)? >= 546)
                    {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("Your weight is too much for the bridge to hold"))?;
                        player.teleport(cx, 544, 3330)?;
                        delay_none(cx).await?;
                        player.message(cx, Some("You fall through the bridge"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("The lava singes you"))?;
                        player.damage(
                            cx,
                            data_conversions::round_up(
                                cx,
                                (player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? / 5) as f64,
                            )?,
                        )?;
                    }
                }
                BoundaryId::DOORFRAME_GRAY_BRICKS => {
                    self.replace_game_object_game_object_player_i32_bool(
                        cx,
                        obj,
                        player,
                        BoundaryId::DOOR_GRAY_BRICKS.id(),
                        false,
                    )?;
                }
                BoundaryId::DOOR_GRAY_BRICKS => {
                    self.replace_game_object_game_object_player_i32_bool(
                        cx,
                        obj,
                        player,
                        BoundaryId::DOORFRAME_GRAY_BRICKS.id(),
                        true,
                    )?;
                }
                BoundaryId::DOOR_PICK_LOCK | BoundaryId::DOOR_BRASS_KEY => {
                    player.message(cx, Some("The door is locked"))?;
                }
                BoundaryId::DOOR_KHAZARD_HOUSE => {
                    // Fight Arena (621, 699), (603, 717)
                    let mut stop: bool = false;
                    let mut guard: Option<Npc> = None;
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::KHAZARD_HELMET.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KHAZARD_CHAINMAIL.id())?
                    {
                        do_door(cx, obj, player)?;
                    } else if (obj.get_x(cx)? == 603) && (player.get_x(cx)? < obj.get_x(cx)?) {
                        guard = ifnearvisnpc(cx, Some(player), NpcId::GUARD_KHAZARD_BYPRISONER.id(), 8)?;
                        stop = true;
                    } else if (obj.get_y(cx)? == 699) && (player.get_y(cx)? < obj.get_y(cx)?) {
                        guard = ifnearvisnpc(cx, Some(player), NpcId::GUARD_KHAZARD_BRIBABLE.id(), 8)?;
                        stop = true;
                    } else {
                        //inside building does not matter to exit
                        do_door(cx, obj, player)?;
                    }
                    if stop && guard.is_some() {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FIGHT_ARENA)? == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                guard,
                                &[
                                    "you there! halt!",
                                    "this is General Khazard's private lodgings",
                                    "what's your business here?",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), guard, &["I'm looking for the 'Servil' prisoners"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                guard,
                                &[
                                    "wait until tomorrow, then you can",
                                    "see them butchered in the arena haha",
                                    "Now OUT and don't come back!",
                                ],
                            )
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                guard,
                                &[
                                    "you there! halt!",
                                    "this is General Khazard's private lodgings",
                                    "now leave and don't return!",
                                ],
                            )
                            .await?;
                        }
                    }
                }
                BoundaryId::DOOR_KHAZARD_BFIELD_LOBBY => {
                    // Fight Arena (615, 715), (619, 711)
                    if (player.get_cache(cx)?.has_key(cx, Some("freed_servil"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FIGHT_ARENA)?
                            == (-1)))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FIGHT_ARENA)? == 3)
                    {
                        do_door(cx, obj, player)?;
                        return Ok(());
                    }
                    let guard_arena_entrance: Option<Npc> =
                        ifnearvisnpc(cx, Some(player), NpcId::GUARD_KHAZARD_ARENA_ENTRANCE.id(), 8)?;
                    if guard_arena_entrance.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            guard_arena_entrance,
                            &[
                                "and where do you think you're going?",
                                "only General Khazard decides who fights in the arena",
                                "so get out of here",
                            ],
                        )
                        .await?;
                    }
                }
                BoundaryId::DOOR_PLAGUE_UNOPENABLE => {
                    // Plague city / Biohazard - unsure the purpose of this door
                    if player.get_x(cx)? > 624 {
                        let mourner: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MOURNER_WESTARDOUGNE.id(), 8)?;
                        player.message(cx, Some("The door won't open"))?;
                        player.message(cx, Some("You notice a black cross on the door"))?;
                        if mourner.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                mourner,
                                &[
                                    "I'd stand away from there",
                                    "That black cross means that house has been touched by the plague",
                                ],
                            )
                            .await?;
                        }
                    }
                }
                BoundaryId::DOOR_REHNISON_FAMILY => {
                    // Plague City
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? >= 6)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)?
                            == (-1))
                    {
                        if player.get_y(cx)? >= 569 {
                            do_door(cx, obj, player)?;
                            player.message(cx, Some("You go through the door"))?;
                        } else {
                            do_door(cx, obj, player)?;
                            player.message(cx, Some("You go through the door"))?;
                        }
                        return Ok(());
                    }
                    let ted: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::TED_REHNISON.id(), 8)?;
                    if ted.is_some() {
                        player.message(cx, Some("The door won't open"))?;
                        npcsay(cx, Some(player), ted, &["Go away we don't want any"]).await?;
                        if player.get_y(cx)? >= 569 {
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_CITY_BOOK.id())?))?
                                != ((-1) as i64)
                            {
                                say(cx, Some(player), ted, &["I have come to return a book from Jethick"]).await?;
                                npcsay(cx, Some(player), ted, &["Ok I guess you can come in then"]).await?;
                                do_door(cx, obj, player)?;
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::PLAGUE_CITY,
                                    6,
                                )?;
                            }
                        }
                    }
                }
                BoundaryId::DOOR_INFECTED_CAPTURED_ELENA => {
                    // Plague City
                    let mourner: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MOURNER_WESTARDOUGNE.id(), 8)?;
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? == 11)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)?
                            == (-1))
                    {
                        do_door(cx, obj, player)?;
                        return Ok(());
                    }
                    if (player.get_y(cx)? <= 605) || (player.get_y(cx)? >= 612) {
                        player.message(cx, Some("The door won't open"))?;
                        player.message(cx, Some("You notice a black cross on the door"))?;
                        if mourner.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                mourner,
                                &[
                                    "I'd stand away from there",
                                    "That black cross means that house has been touched by the plague",
                                ],
                            )
                            .await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WARRANT.id(), Some(false))? {
                                say(cx, Some(player), mourner, &["I have a warrant from Bravek to enter here"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    mourner,
                                    &["this is highly irregular", "Please wait while I speak to the head mourner"],
                                )
                                .await?;
                                player.message(
                                    cx,
                                    Some("You wait until the mourner's back is turned and sneak into the building"),
                                )?;
                                do_door(cx, obj, player)?;
                                return Ok(());
                            }
                            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)?
                                == 7
                            {
                                let menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    mourner,
                                    false,
                                    &[
                                        "but I think a kidnap victim is in here",
                                        "I fear not a mere plague",
                                        "thanks for the warning",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if menu == 0 {
                                    say(cx, Some(player), mourner, &["But I think a kidnap victim is in here"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        mourner,
                                        &[
                                            "Sounds unlikely",
                                            "Even kidnappers wouldn't go in there",
                                            "even if someone is in there",
                                            "They're probably dead by now",
                                        ],
                                    )
                                    .await?;
                                    let menu2: i32 =
                                        multi(cx, player, mourner, &["Good point", "I want to check anyway"]).await?;
                                    if menu2 == 0 {
                                        // NOTHING
                                    } else if menu2 == 1 {
                                        npcsay(cx, Some(player), mourner, &["You don't have clearance to go in there"])
                                            .await?;
                                        say(cx, Some(player), mourner, &["How do I get clearance?"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            mourner,
                                            &[
                                                "Well you'd need to apply to the head mourner",
                                                "Or I suppose Bravek the city warder",
                                                "I wouldn't get your hopes up though",
                                            ],
                                        )
                                        .await?;
                                        player.update_quest_stage(
                                            cx,
                                            fastrsc_content_api::api::constants::quests::PLAGUE_CITY,
                                            8,
                                        )?;
                                    }
                                } else if menu == 1 {
                                    say(cx, Some(player), mourner, &["I fear not a mere plague"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        mourner,
                                        &["that's irrelevant", "You don't have clearance to go in there"],
                                    )
                                    .await?;
                                    say(cx, Some(player), mourner, &["How do I get clearance?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        mourner,
                                        &[
                                            "Well you'd need to apply to the head mourner",
                                            "Or I suppose Bravek the city warder",
                                            "I wouldn't get your hopes up though",
                                        ],
                                    )
                                    .await?;
                                    player.update_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::PLAGUE_CITY,
                                        8,
                                    )?;
                                } else if menu == 2 {
                                    say(cx, Some(player), mourner, &["thanks for the warning"]).await?;
                                }
                            }
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_TO_BRAVEK => {
                    // Plague City
                    let bravek: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BRAVEK.id(), 8)?;
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? >= 9)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)?
                            == (-1))
                    {
                        do_door(cx, obj, player)?;
                        return Ok(());
                    }
                    if player.get_x(cx)? >= 648 {
                        if bravek.is_some() {
                            npcsay(cx, Some(player), bravek, &["Go away,I'm busy", "I'm", "um", "In a meeting"])
                                .await?;
                        }
                        player.message(cx, Some("The door won't open"))?;
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_KHAZARD_BATTLE_FIELD => {
                    do_door(cx, obj, player)?;
                }
                /* Guild Doors */
                BoundaryId::DOOR_FISHING_GUILD => {
                    // Fishing Guild Door
                    if (obj.get_x(cx)? != 586) || (obj.get_y(cx)? != 524) {
                        break 'sw1;
                    }
                    if get_current_level(cx, Some(player), skill::fishing(cx)?.id(cx)?)? < 68 {
                        let master_fisher: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::MASTER_FISHER.id(), 582, 588, 524, 527)?;
                        if master_fisher.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                master_fisher,
                                &["Hello only the top fishers are allowed in here"],
                            )
                            .await?;
                        }
                        delay(cx, 2).await?;
                        player.message(cx, Some("You need a fishing level of 68 to enter"))?;
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_MINING_GUILD => {
                    // Mining Guild Door
                    if (obj.get_x(cx)? != 268) || (obj.get_y(cx)? != 3381) {
                        break 'sw1;
                    }
                    if player.get_y(cx)? < 3381 {
                        if get_current_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? < 60 {
                            let dwarf: Option<Npc> = player.get_world(cx)?.get_npc(
                                cx,
                                NpcId::DWARF_MINING_GUILD.id(),
                                265,
                                270,
                                3379,
                                3380,
                            )?;
                            if dwarf.is_some() {
                                npcsay(cx, Some(player), dwarf, &["Sorry only the top miners are allowed in there"])
                                    .await?;
                            }
                            delay_none(cx).await?;
                            player.message(cx, Some("The door won't open - you need a mining of level 60 to enter"))?;
                        } else {
                            do_door(cx, obj, player)?;
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_CRAFTING_GUILD => {
                    // Crafting Guild Door
                    if (obj.get_x(cx)? != 347) || (obj.get_y(cx)? != 601) {
                        return Ok(());
                    }
                    if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 40 {
                        let master: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::MASTER_CRAFTER.id(), 341, 349, 599, 612)?;
                        if master.is_some() {
                            npcsay(cx, Some(player), master, &["Sorry only experienced craftsmen are allowed in here"])
                                .await?;
                        }
                        delay_none(cx).await?;
                        player.message(cx, Some("You need a crafting level of 40 to enter the guild"))?;
                    } else if !(player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::BROWN_APRON.id())?
                        || player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::CRAFTING_CAPE.id())?)
                    {
                        let master: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::MASTER_CRAFTER.id(), 341, 349, 599, 612)?;
                        if master.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                master,
                                &[
                                    "Where's your brown apron?",
                                    "You can't come in here unless you're wearing a brown apron",
                                ],
                            )
                            .await?;
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_COOKING_GUILD => {
                    // Cooking Guild Door
                    if (obj.get_x(cx)? != 179) || (obj.get_y(cx)? != 488) {
                        break 'sw1;
                    }
                    if get_current_level(cx, Some(player), skill::cooking(cx)?.id(cx)?)? < 32 {
                        let chef: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::HEAD_CHEF.id(), 176, 181, 480, 487)?;
                        if chef.is_some() {
                            npcsay(cx, Some(player), chef, &["Sorry. Only the finest chefs are allowed in here"])
                                .await?;
                        }
                        delay_none(cx).await?;
                        player.message(cx, Some("You need a cooking level of 32 to enter"))?;
                    } else if (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::CHEFS_HAT.id())?)
                        && (!player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::COOKING_CAPE.id())?)
                    {
                        let chef: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::HEAD_CHEF.id(), 176, 181, 480, 487)?;
                        if chef.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                chef,
                                &[
                                    "Where's your chef's hat",
                                    "You can't come in here unless you're wearing a chef's hat",
                                ],
                            )
                            .await?;
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_WIZARDS_GUILD => {
                    // Magic Guild Door
                    if (obj.get_x(cx)? != 599) || (obj.get_y(cx)? != 757) {
                        break 'sw1;
                    }
                    if get_current_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? < 66 {
                        let wizard: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::HEAD_WIZARD.id(), 596, 597, 755, 758)?;
                        if wizard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                wizard,
                                &[
                                    "You need a magic level of 66 to get in here",
                                    "The magical energy in here is unsafe for those below that level",
                                ],
                            )
                            .await?;
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::ODD_LOOKING_WALL => {
                    // Odd looking wall (545, 3283) & (219, 3282)
                    player.play_sound(cx, "secretdoor")?;
                    do_door_game_object_player_i32(cx, obj, player, BoundaryId::NOTHING.id())?;
                    player.message(cx, Some("You just went through a secret door"))?;
                }
                BoundaryId::DOOR_BLACK_KNIGHT_GUARD_ENTRANCE => {
                    // Black Knight Guard Door
                    if (obj.get_x(cx)? != 271) || (obj.get_y(cx)? != 441) {
                        return Ok(());
                    }
                    if player.get_x(cx)? <= 270 {
                        if (!player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::IRON_CHAIN_MAIL_BODY.id())?)
                            || (!player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::MEDIUM_BRONZE_HELMET.id())?)
                        {
                            player.message(cx, Some("Only guards are allowed in there!"))?;
                            return Ok(());
                        }
                        do_door(cx, obj, player)?;
                    }
                }
                BoundaryId::DOOR_DRAYNOR_MANOR_LOBBY => {
                    // Draynor mansion front door
                    if (obj.get_x(cx)? != 210) || (obj.get_y(cx)? != 553) {
                        return Ok(());
                    }
                    if player.get_y(cx)? >= 553 {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door won't open"))?;
                    }
                }
                BoundaryId::DOOR_DRAYNOR_MANOR_BACK_DOOR => {
                    // Draynor mansion back door
                    if (obj.get_x(cx)? != 199) || (obj.get_y(cx)? != 551) {
                        return Ok(());
                    }
                    do_door(cx, obj, player)?;
                    player.message(cx, Some("You go through the door"))?;
                }
                BoundaryId::DOOR_ERNEST_CENTER_MIDDLE_NORTH_OR_LOCKED => {
                    // Locked Doors
                    player.message(cx, Some("The door is locked"))?;
                }
                BoundaryId::DOOR_CHAMPIONS_GUILD => {
                    // champs guild door
                    if (obj.get_x(cx)? != 150) && (obj.get_y(cx)? != 554) {
                        // champs guild door
                        return Ok(());
                    }
                    if ((!player.get_config(cx)?.influence_instead_qp(cx)?) && (player.get_quest_points(cx)? < 32))
                        || (player.get_config(cx)?.influence_instead_qp(cx)?
                            && (player.get_skills(cx)?.get_level(cx, skill::influence(cx)?.id(cx)?)? < 20))
                    {
                        let champy: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GUILDMASTER.id(), 20)?;
                        if champy.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                champy,
                                &["You have not proven yourself worthy to enter here yet"],
                            )
                            .await?;
                            if (!player.get_config(cx)?.influence_instead_qp(cx)?)
                                && (player.get_quest_points(cx)? < 32)
                            {
                                mes(cx, &["The door won't open - you need at least 32 quest points"])?;
                            } else {
                                mes(cx, &["The door won't open - you need the highest available influence"])?;
                            }
                            delay(cx, 3).await?;
                        }
                        return Ok(());
                    }
                    do_door(cx, obj, player)?;
                }
                BoundaryId::DOOR_LOST_CITY_MARKETPLACE => {
                    // Lost City Market Door (117, 3539), (116, 3537) NPC: 221
                    if (nn(&player.get_location(cx)?)?.get_x(cx)? == 115)
                        || (nn(&player.get_location(cx)?)?.get_y(cx)? == 3539)
                    {
                        let n: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::DOORMAN.id(), 105, 116, 3536, 3547)?;
                        if n.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["You cannot go through this door without paying the trading tax"],
                            )
                            .await?;
                            say(cx, Some(player), n, &["What do I need to pay?"]).await?;
                            npcsay(cx, Some(player), n, &["One diamond"]).await?;
                            let m: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                n,
                                false,
                                &["Okay", "A diamond, are you crazy?", "I haven't brought my diamonds with me"],
                            )
                            .await?;
                            //do not send over
                            if m == 0 {
                                say(cx, Some(player), n, &["Okay"]).await?;
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DIAMOND.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), n, &["I haven't brought my diamonds with me"]).await?;
                                } else {
                                    player.message(cx, Some("You give the doorman a diamond"))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::DIAMOND.id())?))?;
                                    do_door(cx, obj, player)?;
                                }
                            } else if m == 1 {
                                say(cx, Some(player), n, &["A diamond?", "are you crazy?"]).await?;
                                npcsay(cx, Some(player), n, &["Nope those are the rules"]).await?;
                            } else if m == 2 {
                                say(cx, Some(player), n, &["I haven't brought my diamonds with me"]).await?;
                            }
                        }
                        break 'sw1;
                    }
                    if (nn(&player.get_location(cx)?)?.get_x(cx)? == 116)
                        || (nn(&player.get_location(cx)?)?.get_y(cx)? == 3538)
                    {
                        let n: Option<Npc> =
                            player.get_world(cx)?.get_npc(cx, NpcId::DOORMAN.id(), 117, 125, 3531, 3538)?;
                        if n.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["You cannot go through this door without paying the trading tax"],
                            )
                            .await?;
                            say(cx, Some(player), n, &["What do I need to pay?"]).await?;
                            npcsay(cx, Some(player), n, &["One diamond"]).await?;
                            let m: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                n,
                                false,
                                &["Okay", "A diamond, are you crazy?", "I haven't brought my diamonds with me"],
                            )
                            .await?;
                            //do not send over
                            if m == 0 {
                                say(cx, Some(player), n, &["Okay"]).await?;
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DIAMOND.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), n, &["I haven't brought my diamonds with me"]).await?;
                                } else {
                                    player.message(cx, Some("You give the doorman a diamond"))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::DIAMOND.id())?))?;
                                    do_door(cx, obj, player)?;
                                }
                            } else if m == 1 {
                                say(cx, Some(player), n, &["A diamond?", "are you crazy?"]).await?;
                                npcsay(cx, Some(player), n, &["Nope those are the rules"]).await?;
                            } else if m == 2 {
                                say(cx, Some(player), n, &["I haven't brought my diamonds with me"]).await?;
                            }
                        }
                    }
                }
                BoundaryId::DOOR_TRAINING_OGRES_AND_PRACTICE_ZOMBIES => {
                    // Fight Arena: Ogre Cage (?)
                    do_door(cx, obj, player)?;
                }
                BoundaryId::DOOR_MOURNER_HEADQUARTERS => {
                    // Biohazard
                    if (!player.get_cache(cx)?.has_key(cx, Some("rotten_apples"))?)
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 4)
                    {
                        mes(cx, &["the door is locked"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["inside you can hear the mourners eating"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you need to distract them from their stew"])?;
                        delay(cx, 3).await?;
                    } else if player.get_cache(cx)?.has_key(cx, Some("rotten_apples"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 5)
                    {
                        if player.get_y(cx)? <= 572 {
                            do_door(cx, obj, player)?;
                            player.player_server_message(cx, MessageType::QUEST, Some("you open the door"))?;
                            player.player_server_message(cx, MessageType::QUEST, Some("You go through the door"))?;
                            return Ok(());
                        }
                        let door_mourner: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MOURNER_DOOR.id(), 10)?;
                        if door_mourner.is_some() {
                            if player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::DOCTORS_GOWN.id())?
                            {
                                npcsay(cx, Some(player), door_mourner, &["in you go doc"]).await?;
                                do_door(cx, obj, player)?;
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("You go through the door"),
                                )?;
                            } else {
                                npcsay(cx, Some(player), door_mourner, &["keep away from there"]).await?;
                                say(cx, Some(player), door_mourner, &["why?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    door_mourner,
                                    &["several mourners are ill with food poisoning", "we're waiting for a doctor"],
                                )
                                .await?;
                            }
                        }
                    } else if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)?
                        > 5)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)?
                            == (-1)))
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::DOCTORS_GOWN.id())?
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("the door is locked"))?;
                    }
                }
                BoundaryId::DOOR_SICK_MOURNER => {
                    // Biohazard
                    if player.get_y(cx)? >= 1513 {
                        do_door(cx, obj, player)?;
                        player.player_server_message(cx, MessageType::QUEST, Some("You go through the door"))?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::DOCTORS_GOWN.id())? {
                        do_door(cx, obj, player)?;
                        player.player_server_message(cx, MessageType::QUEST, Some("You go through the door"))?;
                    } else {
                        player.message(cx, Some("the mourner is refusing to open the door"))?;
                    }
                }
                BoundaryId::DOOR_GUIDOR_ROOM => {
                    // Biohazard
                    if (((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 7)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 8))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 9))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == (-1))
                    {
                        if player.get_x(cx)? <= 82 {
                            player.player_server_message(cx, MessageType::QUEST, Some("You go through the door"))?;
                            do_door(cx, obj, player)?;
                            return Ok(());
                        }
                        if player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::PRIEST_ROBE.id())?
                            && player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::PRIEST_GOWN.id())?
                        {
                            player.message(cx, Some("guidors wife allows you to go in"))?;
                            player.player_server_message(cx, MessageType::QUEST, Some("You go through the door"))?;
                            do_door(cx, obj, player)?;
                        } else {
                            player.message(cx, Some("guildors wife refuses to let you enter"))?;
                        }
                    } else {
                        player.message(cx, Some("the door is locked"))?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn send_to_port_sarim(&self, cx: &Cx, player: Player, n: Option<Npc>, path: i32) -> Result<()> {
        if path == 0 {
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "You are to be transported to a maximum security prison in Port Sarim.",
                    "I hope you've learnt an important lesson from this.",
                ],
            )
            .await?;
        } else if path == 1 {
            npcsay(
                cx,
                Some(player),
                n,
                &["Very well, I grow tired of you, you'll be taken to a new jail in Port Sarim."],
            )
            .await?;
        }
        player.teleport_i32_i32_bool(cx, 281, 665, false)?;
        player.get_cache(cx)?.remove(cx, Some("shantay_jail"))?;
        Ok(())
    }
    pub fn block_inv_use_on_wall_object(
        &self,
        cx: &Cx,
        obj: GameObject,
        item: Option<Item>,
        player: Player,
    ) -> Result<bool> {
        /* Ernest the Chicken */
        if (obj.get_id(cx)? == BoundaryId::DOOR_DRAYNOR_MANOR_CLOSET_KEY.id()) && (obj.get_y(cx)? == 545) {
            return Ok(true);
        }
        if obj.get_id(cx)? == BoundaryId::DOOR_SHINY_KEY.id() {
            return Ok(true);
        }
        /* Dragon Slayer Maze Doors */
        if ((obj.get_id(cx)? >= BoundaryId::DOOR_MELZAR_RED_KEY.id())
            && (obj.get_id(cx)? <= BoundaryId::DOOR_MELZAR_MAGENTA_KEY.id()))
            || (obj.get_id(cx)? == BoundaryId::DOOR_MAZE_KEY.id())
        {
            return Ok(true);
        }
        /* Shield of arrav */
        if obj.get_id(cx)? == BoundaryId::DOOR_PHOENIX_WEAPON_KEY.id() {
            return Ok(true);
        }
        /* witches house door */
        if obj.get_id(cx)? == BoundaryId::DOOR_WITCHS_FRONT_KEY.id() {
            return Ok(true);
        }
        /* varrocks shortcut to edgeville dung*/
        if obj.get_id(cx)? == BoundaryId::DOOR_BRASS_KEY.id() {
            return Ok(true);
        }
        /* taverly dungeon door near jailer */
        if (((obj.get_id(cx)? == BoundaryId::DOOR_JAIL_KEY.id()) && (obj.get_x(cx)? == 360))
            && (obj.get_y(cx)? == 3428))
            || (((obj.get_id(cx)? == BoundaryId::DOOR_JAIL_KEY.id()) && (obj.get_x(cx)? == 360))
                && (obj.get_y(cx)? == 3425))
        {
            return Ok(true);
        }
        /* Door to enter blue dragons in taverly dungeon */
        if ((obj.get_id(cx)? == BoundaryId::DOOR_DUSTY_KEY.id()) && (obj.get_x(cx)? == 355)) && (obj.get_y(cx)? == 3353)
        {
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn on_inv_use_on_wall_object(&self, cx: &Cx, obj: GameObject, item: Item, player: Player) -> Result<()> {
        let mut key_item: i32 = ItemId::NOTHING.id();
        let mut remove: bool = false;
        let mut shows_bubble: bool = false;
        match BoundaryId::get_by_id(cx, obj.get_id(cx)?)? {
            //Brass key
            BoundaryId::DOOR_BRASS_KEY => {
                key_item = ItemId::BRASS_KEY.id();
                shows_bubble = true;
            }
            /* Ernest the Chicken */
            BoundaryId::DOOR_DRAYNOR_MANOR_CLOSET_KEY => {
                key_item = ItemId::CLOSET_KEY.id();
                shows_bubble = true;
            }
            BoundaryId::DOOR_WITCHS_FRONT_KEY => {
                // Witches house
                key_item = ItemId::FRONT_DOOR_KEY.id();
                if player.get_cache(cx)?.has_key(cx, Some("witch_spawned"))? {
                    player.get_cache(cx)?.remove(cx, Some("witch_spawned"))?;
                }
                shows_bubble = false;
            }
            //Jail door in Taverley Dungeon
            BoundaryId::DOOR_JAIL_KEY => {
                key_item = ItemId::JAIL_KEYS.id();
                shows_bubble = true;
            }
            //Dusty key
            BoundaryId::DOOR_DUSTY_KEY => {
                key_item = ItemId::DUSTY_KEY.id();
                shows_bubble = true;
            }
            /* Dragon Slayer maze doors */
            BoundaryId::DOOR_MELZAR_RED_KEY => {
                /* Red door */
                key_item = ItemId::RED_KEY.id();
                remove = true;
                shows_bubble = false;
            }
            BoundaryId::DOOR_MELZAR_ORANGE_KEY => {
                /* Orange door */
                key_item = ItemId::ORANGE_KEY.id();
                remove = true;
                shows_bubble = false;
            }
            BoundaryId::DOOR_MELZAR_YELLOW_KEY => {
                /* Yellow door */
                key_item = ItemId::YELLOW_KEY.id();
                remove = true;
                shows_bubble = false;
            }
            BoundaryId::DOOR_MELZAR_BLUE_KEY => {
                /* Blue door */
                key_item = ItemId::BLUE_KEY.id();
                remove = true;
                shows_bubble = false;
            }
            BoundaryId::DOOR_MELZAR_MAGENTA_KEY => {
                /* Magenta door */
                key_item = ItemId::MAGENTA_KEY.id();
                remove = true;
                shows_bubble = false;
            }
            BoundaryId::DOOR_MELZAR_BLACK_KEY => {
                /* Black door */
                key_item = ItemId::BLACK_KEY.id();
                remove = true;
                shows_bubble = false;
            }
            BoundaryId::DOOR_MAZE_KEY => {
                /* Maze entrace */
                key_item = ItemId::MAZE_KEY.id();
                remove = false;
                shows_bubble = false;
            }
            /* End of dragon slayer maze */
            // Temple of Ikov
            BoundaryId::DOOR_SHINY_KEY => {
                key_item = ItemId::SHINY_KEY.id();
                remove = false;
                shows_bubble = true;
            }
            _ => {}
        }
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, key_item)? && (item.get_catalog_id(cx)? == key_item) {
            if (key_item == ItemId::FRONT_DOOR_KEY.id())
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WITCHS_HOUSE)? == 0)
            {
                say(cx, Some(player), None, &["It'd be rude to break into this house"]).await?;
                return Ok(());
            }
            if shows_bubble {
                thinkbubble(cx, Some(item))?;
            }
            player.message(cx, Some("you unlock the door"))?;
            do_door(cx, obj, player)?;
            player.message(cx, Some("you go through the door"))?;
            if remove {
                player.message(
                    cx,
                    Some(&format!(
                        "Your {} has gone!",
                        fastrsc_java::string::to_lower_case(
                            &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                        )
                    )),
                )?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, key_item)?))?;
                if obj.get_id(cx)? == BoundaryId::DOOR_MELZAR_BLACK_KEY.id() {
                    player.get_cache(cx)?.store(cx, Some("melzar_unlocked"), true)?;
                }
            }
        } else {
            player.message(cx, Some("Nothing interesting happens"))?;
        }
        Ok(())
    }
    pub fn block_object_action(&self, cx: &Cx, obj: GameObject, command: String, player: Player) -> Result<bool> {
        if fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?).contains("gate")
            || fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
                .contains("door")
        {
            if fastrsc_java::string::equals_ignore_case(&command, "close")
                || fastrsc_java::string::equals_ignore_case(&command, "open")
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub async fn on_object_action(&self, cx: &Cx, obj: GameObject, command: String, player: Player) -> Result<()> {
        if fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?).contains("gate")
        {
            self.handle_gates(cx, obj, player).await?;
        } else if fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
            .contains("door")
        {
            self.handle_object_door(cx, obj, player)?;
        }
        Ok(())
    }
    pub fn handle_object_door(&self, cx: &Cx, obj: GameObject, player: Player) -> Result<()> {
        if self.block_inv_use_on_wall_object(cx, obj, None, player)? {
            player.message(cx, Some("the door is locked"))?;
            return Ok(());
        }
        'sw4: {
            match SceneryId::get_by_id(cx, obj.get_id(cx)?)? {
                SceneryId::BLACK_KNIGHTS_FORTRESS_DOORS => {
                    // Black Knight Big Door
                    player.message(cx, Some("the doors are locked"))?;
                }
                /* Regular Doors */
                SceneryId::CHEST_GENERIC_CLOSED => {
                    self.replace_game_object(cx, SceneryId::CHEST_GENERIC_OPEN.id(), true, player, obj)?;
                }
                SceneryId::CHEST_GENERIC_OPEN => {
                    self.replace_game_object(cx, SceneryId::CHEST_GENERIC_CLOSED.id(), false, player, obj)?;
                }
                SceneryId::GATE_METAL_GENERIC_OPEN => {
                    self.replace_game_object(cx, SceneryId::GATE_METAL_GENERIC_CLOSED.id(), false, player, obj)?;
                }
                SceneryId::GATE_METAL_GENERIC_CLOSED => {
                    self.replace_game_object(cx, SceneryId::GATE_METAL_GENERIC_OPEN.id(), true, player, obj)?;
                }
                SceneryId::DOOR_BANK_OPEN => {
                    self.replace_game_object(cx, SceneryId::DOOR_BANK_CLOSED.id(), false, player, obj)?;
                }
                SceneryId::DOOR_BANK_CLOSED => {
                    if (obj.get_x(cx)? == 467) && (obj.get_y(cx)? == 518) {
                        player.message(cx, Some("The doors are locked"))?;
                        break 'sw4;
                    } else if (obj.get_x(cx)? == 558) && (obj.get_y(cx)? == 587) {
                        player.message(cx, Some("The doors are locked"))?;
                        break 'sw4;
                    } else {
                        self.replace_game_object(cx, SceneryId::DOOR_BANK_OPEN.id(), true, player, obj)?;
                    }
                }
                SceneryId::MANHOLE_OPEN => {
                    self.replace_game_object(cx, SceneryId::MANHOLE_CLOSED.id(), false, player, obj)?;
                }
                SceneryId::MANHOLE_CLOSED => {
                    self.replace_game_object(cx, SceneryId::MANHOLE_OPEN.id(), true, player, obj)?;
                }
                SceneryId::COFFIN_DRAYNOR_MANOR_CLOSED => {
                    self.replace_game_object(cx, SceneryId::COFFIN_DRAYNOR_MANOR_OPEN.id(), true, player, obj)?;
                }
                SceneryId::COFFIN_DRAYNOR_MANOR_OPEN => {
                    self.replace_game_object(cx, SceneryId::COFFIN_DRAYNOR_MANOR_CLOSED.id(), false, player, obj)?;
                }
                _ => {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
        }
        Ok(())
    }
    pub async fn handle_gates(&self, cx: &Cx, obj: GameObject, player: Player) -> Result<()> {
        let mut members: bool = false;
        match SceneryId::get_by_id(cx, obj.get_id(cx)?)? {
            SceneryId::GATE_WOODEN_GENERIC_CLOSED => {
                self.replace_game_object(cx, SceneryId::GATE_WOODEN_GENERIC_OPEN.id(), true, player, obj)?;
                return Ok(());
            }
            SceneryId::GATE_WOODEN_GENERIC_OPEN => {
                self.replace_game_object(cx, SceneryId::GATE_WOODEN_GENERIC_CLOSED.id(), false, player, obj)?;
                return Ok(());
            }
            SceneryId::GATE_METAL_GENERIC_CLOSED => {
                self.replace_game_object_game_object_player_i32_bool(
                    cx,
                    obj,
                    player,
                    SceneryId::GATE_METAL_GENERIC_OPEN.id(),
                    true,
                )?;
                return Ok(());
            }
            SceneryId::GATE_METAL_GENERIC_OPEN => {
                self.replace_game_object_game_object_player_i32_bool(
                    cx,
                    obj,
                    player,
                    SceneryId::GATE_METAL_GENERIC_CLOSED.id(),
                    false,
                )?;
                return Ok(());
            }
            /* Gnome glider Karamja gate **/
            SceneryId::GATE_WOODEN_KARAMJA_GLIDER_CLOSED => {
                // (387, 760)
                if (obj.get_x(cx)? != 387) || (obj.get_y(cx)? != 760) {
                    return Ok(());
                }
                player.message(cx, Some("you open the gate"))?;
                do_gate(cx, player, obj, SceneryId::GATE_WOODEN_FISHING_CONTEST_KARAMJA_GLIDER_OPEN.id()).await?;
                delay(cx, 2).await?;
                player.message(cx, Some("and walk through"))?;
                return Ok(());
            }
            SceneryId::GATE_MCGRUBORS_WOOD => {
                // McGrouber's Wood (560, 472)
                if (obj.get_x(cx)? != 560) || (obj.get_y(cx)? != 472) {
                    return Ok(());
                }
                if player.get_y(cx)? <= 472 {
                    if !nn(&config(cx)?)?.want_woodcutting_guild(cx)? {
                        player.player_server_message(cx, MessageType::QUEST, Some("the gate is locked"))?;
                    } else {
                        do_gate_player_game_object(cx, player, obj).await?;
                    }
                } else {
                    if nn(&config(cx)?)?.want_woodcutting_guild(cx)? {
                        WoodcuttingGuild::front_gate(cx, player).await?;
                        return Ok(());
                    }
                    // 8 is the authentic radius for ifnearvisnpc, however this could have used ifnearnpc which has a radius of 16
                    let forester: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::FORESTER.id(), 8)?;
                    if forester.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            forester,
                            &["Hey you can't come through here", "This is private land"],
                        )
                        .await?;
                        delay(cx, 2).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You will need to find another way in"),
                        )?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You will need to find another way in"),
                        )?;
                        delay(cx, 2).await?;
                        player.player_server_message(cx, MessageType::QUEST, Some("the gate is locked"))?;
                    }
                }
                return Ok(());
            }
            SceneryId::WOODEN_GATE_SHILO_VILLAGE_CLOSED => {
                // Shilo inside gate
                if (obj.get_x(cx)? != 394) || (obj.get_y(cx)? != 851) {
                    return Ok(());
                }
                if player.get_x(cx)? >= 394 {
                    mes(cx, &["The gate opens smoothly"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 381, 851)?;
                    player.message(cx, Some("You make your way out of Shilo Village."))?;
                } else {
                    player.message(cx, Some("The gate won't open"))?;
                }
                return Ok(());
            }
            SceneryId::METAL_GATE_SHILO_VILLAGE_CLOSED => {
                // Shilo outside gate
                if (obj.get_x(cx)? != 388) || (obj.get_y(cx)? != 851) {
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.teleport(cx, 395, 851)?;
                    player.message(cx, Some("You open the gates and make your way through into"))?;
                    player.message(cx, Some("the village."))?;
                    return Ok(());
                }
                mes(cx, &["The gate feels very cold to your touch!"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("Are you sure you want to go through?"))?;
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Yes, I am fearless!", "No, actually, I have a bad feeling about this!"],
                )
                .await?;
                if menu == 0 {
                    changeloc(
                        cx,
                        Some(obj),
                        nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
                        SceneryId::METAL_GATE_SHILO_VILLAGE_OPEN.id(),
                    )?;
                    if player.get_x(cx)? >= 388 {
                        mes(cx, &["The gates open very slowly."])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 387, 852)?;
                        player.message(cx, Some("You manage to drag your battered body back through the gates."))?;
                    } else {
                        mes(cx, &["The gates open very slowly..."])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 389, 852)?;
                        mes(cx, &["As soon as the gates open, the Zombies grab you and start dragging you inside!"])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 391, 852)?;
                        say(cx, Some(player), None, &["Oh no, I'm done for!"]).await?;
                    }
                } else if menu == 1 {
                    mes(cx, &["You drag your quivering body  away from the gates."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("You look around, but you don't think anyone saw you."))?;
                }
                return Ok(());
            }
            SceneryId::GATE_VARROCK_BIOHAZARD_CLOSED => {
                // eastern Varrock gate for family crest or biohazard or just wanna go in :)
                if (obj.get_x(cx)? != 93) || (obj.get_y(cx)? != 521) {
                    return Ok(());
                }
                if !nn(&config(cx)?)?.member_world(cx)? {
                    player.message(cx, Some("You need to be a member to use this gate"))?;
                    return Ok(());
                }
                if player.get_x(cx)? >= 94 {
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? >= 6)
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? < 8)
                    {
                        let guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GUARD_VARROCKGATE.id(), 10)?;
                        if guard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                guard,
                                &[
                                    "Halt. I need to conduct a search on you",
                                    "There have been reports of a someone bringing a virus into Varrock",
                                ],
                            )
                            .await?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ETHENEA.id(), Some(false))? {
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ETHENEA.id())?))?;
                            player.message(cx, Some("He takes the vial of ethenea from you"))?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SULPHURIC_BROLINE.id(),
                            Some(false),
                        )? {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::SULPHURIC_BROLINE.id())?))?;
                            player.message(cx, Some("He takes the vial of sulphuric broline from you"))?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIQUID_HONEY.id(), Some(false))? {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::LIQUID_HONEY.id())?))?;
                            player.message(cx, Some("He takes the vial of liquid honey from you"))?;
                        }
                    }
                    player.message(cx, Some("you open the gate and pass through"))?;
                    do_gate_player_game_object_i32_point(
                        cx,
                        player,
                        obj,
                        SceneryId::GATE_VARROCK_BIOHAZARD_OPEN.id(),
                        Some(Point::new(cx, 92, 522)?),
                    )
                    .await?;
                } else {
                    player.message(cx, Some("you open the gate and pass through"))?;
                    do_gate(cx, player, obj, SceneryId::GATE_VARROCK_BIOHAZARD_OPEN.id()).await?;
                }
                return Ok(());
            }
            SceneryId::GATE_MEMBERS_RED_DRAGONS_AND_RETRO_PLAYER_HOUSES => {
                // Red dragon gate (140, 180)
                members = true;
            }
            SceneryId::GATE_MEMBERS_TAVERLY_AND_RETRO_ASGARNIA => {
                // Members Gate near Doric (341, 487)
                members = true;
            }
            SceneryId::GATE_MEMBERS_WILDERNESS_ICE_GIANT => {
                // Members Gate of Frozen Waste Plateau (331,142)
                members = true;
            }
            SceneryId::GATE_MEMBERS_NE_WILDERNESS => {
                // Members Gate NW of Greaters (111,142)
                members = true;
            }
            SceneryId::GATE_MEMBERS_CRAFTING_GUILD_RETRO_BANK_VAULT => {
                // Members Gate near Crafting Guild (343, 581)
                members = true;
            }
            SceneryId::GATE_MEMBERS_KARAMJA => {
                // Members Gate near Brimhaven (434, 682)
                members = true;
            }
            SceneryId::GATE_COMBAT_CAMP => {
                // King Lathas Training Area (660, 551)
                let lathas_guard: Option<Npc> =
                    ifnearvisnpc(cx, Some(player), NpcId::GUARD_GATE_TRAINING_CAMP.id(), 10)?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == (-1) {
                    if player.get_y(cx)? <= 551 {
                        do_gate_player_game_object(cx, player, obj).await?;
                    } else {
                        if lathas_guard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                lathas_guard,
                                &[
                                    "the king has granted you access to this training area",
                                    "make good use of it, soon all you strength will be needed",
                                ],
                            )
                            .await?;
                        }
                        do_gate_player_game_object(cx, player, obj).await?;
                    }
                    player.message(cx, Some("you open the gate"))?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        lathas_guard,
                        &["this is a restricted area", "you can only enter under the authority of king lathas"],
                    )
                    .await?;
                }
                return Ok(());
            }
            SceneryId::GNOME_STRONGHOLD_GATE => {
                // Gnome Stronghold Gate (703, 531)
                if (player.get_y(cx)? <= 531)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? == 8)
                {
                    let mut spawned: bool = false;
                    let mut n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GNOME_GUARD.id(), 15)?;
                    if n.is_none() {
                        n = addnpc(cx, player.get_world(cx)?, NpcId::GNOME_GUARD.id(), 705, 530, 30000)?;
                        nn(&n)?.set_busy(cx, true)?;
                        spawned = true;
                    }
                    npcsay(cx, Some(player), n, &["halt human"]).await?;
                    say(cx, Some(player), n, &["what?, why?"]).await?;
                    npcsay(cx, Some(player), n, &["from order of the head tree guardian...", "..you cannot leave"])
                        .await?;
                    say(cx, Some(player), n, &["that's crazy, why?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["humans are planning to attack our stronghold", "you could be a spy"],
                    )
                    .await?;
                    say(cx, Some(player), n, &["that's ridiculous"]).await?;
                    npcsay(cx, Some(player), n, &["maybe, but that's the orders, I'm sorry"]).await?;
                    mes(cx, &["the gnome refuses to open the gate"])?;
                    delay(cx, 3).await?;
                    if spawned {
                        nn(&n)?.set_busy(cx, false)?;
                        nn(&n)?.remove(cx)?;
                    }
                    return Ok(());
                } else if (player.get_y(cx)? >= 532)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? == 10)
                {
                    let mut n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GNOME_GUARD.id(), 15)?;
                    npcsay(cx, Some(player), n, &["i'm afraid that we have orders not to let you in"]).await?;
                    say(cx, Some(player), n, &["orders from who?"]).await?;
                    npcsay(cx, Some(player), n, &["the head tree guardian, he say's you're a spy"]).await?;
                    say(cx, Some(player), n, &["glough!"]).await?;
                    npcsay(cx, Some(player), n, &["i'm sorry but you'll have to leave"]).await?;
                    return Ok(());
                }
                members = true;
            }
            SceneryId::GATE_BANK_VAULT => {
                // Bank Vault Gate
                members = false;
                player.player_server_message(cx, MessageType::QUEST, Some("the gate is locked"))?;
                return Ok(());
            }
            SceneryId::GATE_MEMBERS_EDGEVILLE_DUNGEON => {
                // Members Gate in Edgeville Dungeon (196, 1266)
                members = true;
            }
            SceneryId::GATE_MEMBERS_DIGSITE => {
                // Members Gate near Dig Site (59, 573)
                members = true;
            }
            SceneryId::GATE_MEMBERS_WILDERNESS_KBD => {
                // Members Gate near King Black Dragon ladder (285, 185)
                members = true;
            }
            SceneryId::GATE_MEMBERS_WILDERNESS_BLACK_DRAGON => {
                // Members Gate near Lava Maze Dungeon ladder (243, 178)
                members = true;
            }
            _ => {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
        }
        if members && (!nn(&config(cx)?)?.member_world(cx)?) {
            player.message(cx, Some("You need to be a member to use this gate"))?;
            return Ok(());
        }
        player.message(cx, Some("you go through the gate"))?;
        do_gate_player_game_object(cx, player, obj).await?;
        Ok(())
        /*if(player.getY() >= 141 && obj.getID() == 347) { // Not authentic
            // Unwield so they cannot be stationary with it
            player.unwieldMembersItems();
        }*/
    }
    // replaces but does not notify the player of the action
    pub fn replace_game_object(
        &self,
        cx: &Cx,
        new_id: i32,
        open: bool,
        player: Player,
        object: GameObject,
    ) -> Result<()> {
        player.get_world(cx)?.replace_game_object(
            cx,
            Some(object),
            Some(GameObject::new(
                cx,
                object.get_world(cx)?,
                object.get_location(cx)?,
                new_id,
                object.get_direction(cx)?,
                object.get_type(cx)?,
            )?),
        )?;
        player.play_sound(cx, if open { "opendoor" } else { "closedoor" })?;
        Ok(())
    }
    // replaces and notifies player on action taken
    pub fn replace_game_object_game_object_player_i32_bool(
        &self,
        cx: &Cx,
        obj: GameObject,
        owner: Player,
        new_id: i32,
        open: bool,
    ) -> Result<()> {
        if open {
            owner.message(
                cx,
                Some(&format!(
                    "The {} swings open",
                    (if fastrsc_java::string::equals_ignore_case(
                        &nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?,
                        "gate"
                    ) {
                        "gate".to_string()
                    } else {
                        "door".to_string()
                    })
                )),
            )?;
        } else {
            owner.message(
                cx,
                Some(&format!(
                    "The {} creaks shut",
                    (if fastrsc_java::string::equals_ignore_case(
                        &nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?,
                        "gate"
                    ) {
                        "gate".to_string()
                    } else {
                        "door".to_string()
                    })
                )),
            )?;
        }
        owner.play_sound(cx, if open { "opendoor" } else { "closedoor" })?;
        owner.get_world(cx)?.replace_game_object(
            cx,
            Some(obj),
            Some(GameObject::new(
                cx,
                obj.get_world(cx)?,
                obj.get_location(cx)?,
                new_id,
                obj.get_direction(cx)?,
                obj.get_type(cx)?,
            )?),
        )?;
        Ok(())
    }
}
/*
 * Handle unlocking doors with keys here.
 */
