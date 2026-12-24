// Translated from fastrsc/content/plugins/authentic/misc/RandomObjects.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct RandomObjects {
    me: Weak<RandomObjects>,
}
impl RandomObjects {
    pub fn new(cx: &Cx) -> Result<Rc<RandomObjects>> {
        Ok(Rc::new_cyclic(|me| RandomObjects { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RandomObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for RandomObjects {
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (command == "search") && (object.get_id(cx)? == 17) {
                player.message(cx, Some("You search the chest, but find nothing"))?;
                return Ok(());
            }
            match object.get_id(cx)? {
                79 => {
                    if command == "close" {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You slide the cover back over the manhole"),
                        )?;
                        changeloc_game_object_game_object(
                            cx,
                            Some(object),
                            Some(GameObject::new(
                                cx,
                                object.get_world(cx)?,
                                object.get_location(cx)?,
                                78,
                                object.get_direction(cx)?,
                                object.get_type(cx)?,
                            )?),
                        )?;
                    } else {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
                78 => {
                    if command == "open" {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You slide open the manhole cover"),
                        )?;
                        changeloc_game_object_game_object(
                            cx,
                            Some(object),
                            Some(GameObject::new(
                                cx,
                                object.get_world(cx)?,
                                object.get_location(cx)?,
                                79,
                                object.get_direction(cx)?,
                                object.get_type(cx)?,
                            )?),
                        )?;
                    }
                }
                203 => {
                    if command == "close" {
                        changeloc_game_object_game_object(
                            cx,
                            Some(object),
                            Some(GameObject::new(
                                cx,
                                object.get_world(cx)?,
                                object.get_location(cx)?,
                                202,
                                object.get_direction(cx)?,
                                object.get_type(cx)?,
                            )?),
                        )?;
                    } else {
                        player.message(cx, Some("the coffin is empty."))?;
                    }
                }
                202 => {
                    changeloc_game_object_game_object(
                        cx,
                        Some(object),
                        Some(GameObject::new(
                            cx,
                            object.get_world(cx)?,
                            object.get_location(cx)?,
                            203,
                            object.get_direction(cx)?,
                            object.get_type(cx)?,
                        )?),
                    )?;
                }
                613 => {
                    // Shilo cart
                    if (object.get_x(cx)? != 384) || (object.get_y(cx)? != 851) {
                        return Ok(());
                    }
                    if player.get_x(cx)? >= 386 {
                        mes(cx, &["You climb up onto the cart."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You nimbly jump from one side of the cart..."])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 383, 852)?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("...to the other and climb down again."),
                        )?;
                        return Ok(());
                    }
                    if (fastrsc_java::string::to_lower_case(&command) == "search")
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == (-1))
                    {
                        mes(cx, &["It looks as if you can climb across."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You search the cart."])?;
                        delay(cx, 3).await?;
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too fatigued to attempt climb across"))?;
                            return Ok(());
                        }
                        mes(cx, &["You may be able to climb across the cart."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Would you like to try?"])?;
                        delay(cx, 3).await?;
                        let menu: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Yes, I am am very nimble and agile!", "No, I am happy where I am thanks!"],
                        )
                        .await?;
                        if menu == 0 {
                            mes(cx, &["You climb up onto the cart"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You nimbly jump from one side of the cart to the other."])?;
                            delay(cx, 3).await?;
                            player.teleport(cx, 386, 852)?;
                            player.player_server_message(cx, MessageType::QUEST, Some("And climb down again"))?;
                        } else if menu == 1 {
                            mes(cx, &["You think better of clambering over the cart, you might get dirty."])?;
                            delay(cx, 3).await?;
                            say(cx, Some(player), None, &["I'd probably have just scraped my knees up as well."])
                                .await?;
                        }
                    } else {
                        mes(cx, &["You approach the cart and see undead creatures gathering by the village gates."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["There is a note attached to the cart."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The note says,"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@Danger deadly green mist do not enter if you value your life"])?;
                        delay(cx, 3).await?;
                        let mosol: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MOSOL.id(), 15)?;
                        if mosol.is_some() {
                            npcsay(cx, Some(player), mosol, &["You must be a maniac to go in there!"]).await?;
                        }
                    }
                }
                643 => {
                    // Gnome tree stone
                    if (object.get_x(cx)? != 416) || (object.get_y(cx)? != 161) {
                        return Ok(());
                    }
                    player.message(cx, Some("You twist the stone tile to one side"))?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)? == (-1) {
                        delay(cx, 2).await?;
                        player.message(cx, Some("It reveals a ladder, you climb down"))?;
                        player.teleport_i32_i32_bool(cx, 703, 3284, false)?;
                    } else {
                        player.message(cx, Some("but nothing happens"))?;
                    }
                }
                417 => {
                    // CAVE ENTRANCE HAZEEL CULT
                    player.message(cx, Some("you enter the cave"))?;
                    player.teleport(cx, 617, 3479)?;
                    player.message(cx, Some("it leads downwards to the sewer"))?;
                }
                241 | 242 | 243 => {
                    mes(cx, &["You board the ship"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 263, 660, false)?;
                    delay(cx, 4).await?;
                    player.message(cx, Some("The ship arrives at Port Sarim"))?;
                }
                1241 => {
                    if player.get_cache(cx)?.has_key(cx, Some("scotruth_to_chaos_altar"))? {
                        player.message(cx, Some("You step into the tunnel..."))?;
                        player.teleport_i32_i32_bool(cx, 331, 213, false)?;
                        delay(cx, 4).await?;
                        player.message(cx, Some("And find your way into the wilderness"))?;
                    } else {
                        player.message(cx, Some("You don't have permission to use this"))?;
                    }
                }
                1242 => {
                    player.message(cx, Some("You enter the rowboat..."))?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 206, 449)?;
                    player.message(cx, Some("And stop in Edgeville"))?;
                }
                _ => {}
            }
            // SMUGGLING GATE VARROCK
            if ((object.get_x(cx)? == 94) && (object.get_y(cx)? == 521)) && (object.get_id(cx)? == 60) {
                let x: i32 = if player.get_x(cx)? == 94 { 93 } else { 94 };
                let y: i32 = player.get_y(cx)?;
                player.teleport_i32_i32_bool(cx, x, y, false)?;
            }
            // ARDOUGNE WALL GATEWAY FOR BIOHAZARD ETC...
            if object.get_id(cx)? == 450 {
                mes(cx, &["you pull on the large wooden doors"])?;
                delay(cx, 3).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == (-1) {
                    player.message(cx, Some("you open it and walk through"))?;
                    let gate_mourner: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MOURNER_BYENTRANCE.id(), 15)?;
                    if gate_mourner.is_some() {
                        npcsay(cx, Some(player), gate_mourner, &["go through"]).await?;
                    }
                    if player.get_x(cx)? >= 624 {
                        player.teleport(cx, 620, 589)?;
                    } else {
                        player.teleport(cx, 626, 588)?;
                    }
                } else {
                    player.message(cx, Some("but it will not open"))?;
                }
            }
            if object.get_id(cx)? == 400 {
                player.player_server_message(cx, MessageType::QUEST, Some("The plant takes a bite at you!"))?;
                player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 10) + 2)?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        if obj.get_id(cx)? == 417 {
            return Ok(true);
        }
        if ((obj.get_id(cx)? == 78) && (command == "open")) || ((obj.get_id(cx)? == 79) && (command == "close")) {
            return Ok(true);
        }
        if (obj.get_id(cx)? == 613) || (obj.get_id(cx)? == 643) {
            return Ok(true);
        }
        if ((obj.get_id(cx)? == 202) || (obj.get_id(cx)? == 203))
            || in_array_object_objects(
                cx,
                Obj::from(obj.get_id(cx)?),
                &[Obj::from(241), Obj::from(242), Obj::from(243)],
            )?
        {
            return Ok(true);
        }
        if ((nn(&obj.get_location(cx)?)?.get_x(cx)? == 94) && (nn(&obj.get_location(cx)?)?.get_y(cx)? == 521))
            && (obj.get_id(cx)? == 60)
        {
            if player.get_config(cx)?.member_world(cx)? {
                return Ok(true);
            }
        }
        if obj.get_id(cx)? == 400 {
            return Ok(true);
        }
        if obj.get_id(cx)? == 450 {
            return Ok(true);
        }
        if obj.get_id(cx)? == 1241 {
            // Scotruth to chaos altar shortcut
            return Ok(true);
        }
        if obj.get_id(cx)? == 1242 {
            //Rowboat with a travel option (used for Lum->Edge)
            return Ok(true);
        }
        return Ok(false);
    }
}
