// Translated from fastrsc/content/plugins/authentic/quests/members/TribalTotem.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct TribalTotem {
    me: Weak<TribalTotem>,
    pub first_opt: Field<bool>,
    pub second_opt: Field<bool>,
    pub third_opt: Field<bool>,
}
impl TribalTotem {
    pub const HANDELMORT_CHEST_OPEN: i32 = 332;
    pub const HANDELMORT_CHEST_CLOSED: i32 = 333;
    pub fn new(cx: &Cx) -> Result<Rc<TribalTotem>> {
        #[allow(unused_mut)]
        let mut this_first_opt: bool = false;
        #[allow(unused_mut)]
        let mut this_second_opt: bool = false;
        #[allow(unused_mut)]
        let mut this_third_opt: bool = false;
        Ok(Rc::new_cyclic(|me| TribalTotem {
            me: me.clone(),
            first_opt: Field::new(this_first_opt),
            second_opt: Field::new(this_second_opt),
            third_opt: Field::new(this_third_opt),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TribalTotem> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn invented_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "My latest inevention is my patent pending teleport block",
                "Stand on this block here",
                "I do a bit of the old hocus pocus",
                "And abracadabra you end up on the other teleport block",
            ],
        )
        .await?;
        let sub_menu1: i32 = multi(
            cx,
            player,
            Some(n),
            &["So where is the other block?", "Can I be teleported please?", "Well done, that's very clever"],
        )
        .await?;
        if sub_menu1 == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "I would guess somewhere between here and the wizards tower in Misthalin",
                    "All I know is it hasn't got there yet",
                    "Or the wizards there would have contacted me",
                    "I am using the RPDT to deliver it",
                ],
            )
            .await?;
            let menu3: i32 = multi(cx, player, Some(n), &["Can I be teleported please?", "Who are the RPDT?"]).await?;
            if menu3 == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "By all means",
                        "Though I don't know where you will come out",
                        "Wherever the other teleport block is I suppose",
                    ],
                )
                .await?;
                let tp: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Yes, that sounds good teleport me", "That sounds dangerous leave me here"],
                )
                .await?;
                //do not send over
                if tp == 0 {
                    say(cx, Some(player), Some(n), &["Yes, that sounds good", "teleport me"]).await?;
                    player.teleport_i32_i32_bool(cx, 545, 577, false)?;
                    mes(cx, &["Cromperty takes out a small box"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Cromperty presses a switch on the box"])?;
                    delay(cx, 3).await?;
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    {
                        player.teleport_i32_i32_bool(cx, 560, 588, true)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 558, 617, true)?;
                    }
                } else if tp == 1 {
                    say(cx, Some(player), Some(n), &["That sounds dangerous leave me here"]).await?;
                }
            } else if menu3 == 1 {
                npcsay(cx, Some(player), Some(n), &["The runescape parcel delivery team"]).await?;
            }
        } else if sub_menu1 == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "By all means",
                    "Though I don't know where you will come out",
                    "Wherever the other teleport block is I suppose",
                ],
            )
            .await?;
            let tp: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Yes, that sounds good teleport me", "That sounds dangerous leave me here"],
            )
            .await?;
            //do not send over
            if tp == 0 {
                say(cx, Some(player), Some(n), &["Yes, that sounds good", "teleport me"]).await?;
                player.teleport_i32_i32_bool(cx, 545, 577, false)?;
                mes(cx, &["Cromperty takes out a small box"])?;
                delay(cx, 3).await?;
                mes(cx, &["Cromperty presses a switch on the box"])?;
                delay(cx, 3).await?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.teleport_i32_i32_bool(cx, 560, 588, true)?;
                } else {
                    player.teleport_i32_i32_bool(cx, 558, 617, true)?;
                }
            } else if tp == 1 {
                say(cx, Some(player), Some(n), &["That sounds dangerous leave me here"]).await?;
            }
        }
        Ok(())
    }
}
impl QuestInterface for TribalTotem {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::TRIBAL_TOTEM);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Tribal totem (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.tribal_totem.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the tribal totem quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.tribal_totem.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for TribalTotem {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 98) && (obj.get_x(cx)? == 561)) && (obj.get_y(cx)? == 586));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((obj.get_id(cx)? == 98) && (obj.get_x(cx)? == 561)) && (obj.get_y(cx)? == 586)) && (click == 0) {
                player.message(cx, Some("choose a position for dial 1"))?;
                let dial: i32 =
                    multi_player_strs(cx, player, &["postition A", "position B", "Position C", "Position D"]).await?;
                if (dial >= 0) || (dial <= 3) {
                    if dial == 1 {
                        self.first_opt.set(true);
                    }
                    player.message(cx, Some("choose a position for dial 2"))?;
                    let dial2: i32 =
                        multi_player_strs(cx, player, &["position R", "position S", "position T", "Position U"])
                            .await?;
                    if (dial2 >= 0) || (dial2 <= 3) {
                        if dial2 == 0 {
                            self.second_opt.set(true);
                        }
                        player.message(cx, Some("choose a position for dial 3"))?;
                        let dial3: i32 =
                            multi_player_strs(cx, player, &["postition A", "position B", "Position C", "Position D"])
                                .await?;
                        if (dial3 >= 0) || (dial3 <= 3) {
                            if dial3 == 0 {
                                self.third_opt.set(true);
                            }
                            player.message(cx, Some("choose a position for dial 4"))?;
                            let dial4: i32 = multi_player_strs(
                                cx,
                                player,
                                &["postition A", "position B", "Position C", "Position D"],
                            )
                            .await?;
                            if (dial4 >= 0) || (dial4 <= 3) {
                                if ((self.first_opt.get() && self.second_opt.get()) && self.third_opt.get())
                                    && (dial4 == 3)
                                {
                                    player.message(cx, Some("You here a satisfying click"))?;
                                    player.message(cx, Some("You go through the door"))?;
                                    do_door(cx, obj, player)?;
                                } else {
                                    player.message(cx, Some("The door fails to open"))?;
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for TribalTotem {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((((((obj.get_id(cx)? == 290) && (obj.get_x(cx)? == 557)) && (obj.get_y(cx)? == 615))
            || (((obj.get_id(cx)? == 290) && (obj.get_x(cx)? == 557)) && (obj.get_y(cx)? == 614)))
            || (((obj.get_id(cx)? == 329) && (obj.get_x(cx)? == 559)) && (obj.get_y(cx)? == 617)))
            || (((obj.get_id(cx)? == 328) && (obj.get_x(cx)? == 558)) && (obj.get_y(cx)? == 617)))
            || (((obj.get_id(cx)? == 331) && (obj.get_x(cx)? == 563)) && (obj.get_y(cx)? == 587)))
            || ((((obj.get_id(cx)? == 332) || (obj.get_id(cx)? == 333)) && (obj.get_x(cx)? == 560))
                && (obj.get_y(cx)? == 1531)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((obj.get_id(cx)? == 290) && (obj.get_x(cx)? == 557)) && (obj.get_y(cx)? == 615))
                || (((obj.get_id(cx)? == 290) && (obj.get_x(cx)? == 557)) && (obj.get_y(cx)? == 614))
            {
                player.message(cx, Some("The crate is empty"))?;
            } else if ((obj.get_id(cx)? == 329) && (obj.get_x(cx)? == 559)) && (obj.get_y(cx)? == 617) {
                mes(cx, &["There is a label on this crate"])?;
                delay(cx, 3).await?;
                mes(cx, &["It says"])?;
                delay(cx, 3).await?;
                mes(cx, &["to Lord Handelmort"])?;
                delay(cx, 3).await?;
                mes(cx, &["Handelmort Mansion"])?;
                delay(cx, 3).await?;
                mes(cx, &["Ardougne"])?;
                delay(cx, 3).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ADDRESS_LABEL.id(), None)?
                    || player.get_cache(cx)?.has_key(cx, Some("label"))?
                {
                    mes(cx, &["It doesn't seem possible to open the crate"])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["You take the label"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::ADDRESS_LABEL.id(), 1)?;
                }
            } else if ((obj.get_id(cx)? == 328) && (obj.get_x(cx)? == 558)) && (obj.get_y(cx)? == 617) {
                if player.get_cache(cx)?.has_key(cx, Some("label"))? {
                    mes(cx, &["There is a label on this crate"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It says"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["to Lord Handelmort"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Handelmort Mansion"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Ardougne"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                mes(cx, &["Its ready to be delivered"])?;
                delay(cx, 3).await?;
                mes(cx, &["To the wizard's tower in Misthalin"])?;
                delay(cx, 3).await?;
                mes(cx, &["It doesn't seem possible to open the crate"])?;
                delay(cx, 3).await?;
            } else if ((obj.get_id(cx)? == 331) && (obj.get_x(cx)? == 563)) && (obj.get_y(cx)? == 587) {
                if fastrsc_java::string::equals_ignore_case(&command, "Search for traps") {
                    if get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? < 21 {
                        mes(cx, &["You don't find anything interesting"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["You find a trap in the stairs"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You make a note of the trap's location"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Ready for next time you go up the stairs"])?;
                        delay(cx, 3).await?;
                        player.get_cache(cx)?.store(cx, Some("trapy"), true)?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Go up") {
                    if player.get_cache(cx)?.has_key(cx, Some("trapy"))? {
                        player.message(cx, Some("You go up the stairs"))?;
                        player.get_cache(cx)?.remove(cx, Some("trapy"))?;
                        player.teleport_i32_i32_bool(cx, 563, 1534, false)?;
                    } else {
                        mes(cx, &["You here a click beneath you"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You feel yourself falling"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You have fallen through a trap"])?;
                        delay(cx, 3).await?;
                        player.teleport_i32_i32_bool(cx, 563, 3418, false)?;
                        player.damage(cx, 7)?;
                    }
                }
            } else if (((obj.get_id(cx)? == TribalTotem::HANDELMORT_CHEST_OPEN)
                || (obj.get_id(cx)? == TribalTotem::HANDELMORT_CHEST_CLOSED))
                && (obj.get_x(cx)? == 560))
                && (obj.get_y(cx)? == 1531)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_generic_object(cx, obj, player, TribalTotem::HANDELMORT_CHEST_OPEN, &["You open the chest"])?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_generic_object(
                        cx,
                        obj,
                        player,
                        TribalTotem::HANDELMORT_CHEST_CLOSED,
                        &["You close the chest"],
                    )?;
                } else {
                    player.message(cx, Some("You search the chest"))?;
                    delay(cx, 4).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TRIBAL_TOTEM.id(), None)? {
                        player.message(cx, Some("The chest is empty"))?;
                        delay(cx, 4).await?;
                    } else {
                        player.message(cx, Some("You find a tribal totem which you take"))?;
                        delay(cx, 4).await?;
                        give(cx, Some(player), ItemId::TRIBAL_TOTEM.id(), 1)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for TribalTotem {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::KANGAI_MAU.id(),
                NpcId::HORACIO.id(),
                NpcId::WIZARD_CROMPERTY.id(),
                NpcId::RPDT_EMPLOYEE.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KANGAI_MAU.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["Hello I Kangai Mau", "Of the Rantuki tribe"]).await?;
                        let opt: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "And what are you doing in Brimhaven?",
                                "I'm in search of adventure",
                                "Who are the Rantuki tribe?",
                            ],
                        )
                        .await?;
                        if opt == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I looking for someone brave",
                                    "To go on important mission for me",
                                    "Someone skilled in thievery and sneaking about",
                                    "I am told I can find such people in Brimhaven",
                                ],
                            )
                            .await?;
                            let sub_opt: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Tell me of this mission", "Yep I have heard there are many of that type here"],
                            )
                            .await?;
                            if sub_opt == 0 {
                                say(cx, Some(player), Some(n), &["I may be able to help"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I need someone to go on a mission",
                                        "To the city of Ardougne",
                                        "There you will need to find the house of Lord Handelmort",
                                        "In his house he has our tribal totem",
                                        "We need it back",
                                    ],
                                )
                                .await?;
                                let sub_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &[
                                        "Ok I will get it back",
                                        "Why does he have it?",
                                        "How can I find Handelmort's house?",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if sub_menu == 0 {
                                    say(cx, Some(player), Some(n), &["Ok I will get it back"]).await?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                                } else if sub_menu == 1 {
                                    say(cx, Some(player), Some(n), &["Why does he have it?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Lord Handelmort is an Ardougnese explorer",
                                            "Which mean he think he allowed to come and steal our stuff",
                                            "To put in his private museum",
                                        ],
                                    )
                                    .await?;
                                    let sub_opt1: i32 = multi_player_npc_bool_strs(
                                        cx,
                                        player,
                                        Some(n),
                                        false,
                                        &["Ok I will get it back", "How can I find Handlemort's house?"],
                                    )
                                    .await?;
                                    //do not send over
                                    if sub_opt1 == 0 {
                                        say(cx, Some(player), Some(n), &["Ok I will get it back"]).await?;
                                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                                    } else if sub_opt1 == 1 {
                                        say(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["How can I find Handelmort's house", "Ardougne is a big place"],
                                        )
                                        .await?;
                                        npcsay(cx, Some(player), Some(n), &["I don't know Ardougne"]).await?;
                                    }
                                } else if sub_menu == 2 {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["How can I find Handelmort's house", "Ardougne is a big place"],
                                    )
                                    .await?;
                                    npcsay(cx, Some(player), Some(n), &["I don't know Ardougne"]).await?;
                                }
                            }
                        } else if opt == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Adventure is something I may be able to give",
                                    "I need someone to go on a mission",
                                    "To the city of Ardougne",
                                    "There you will need to find the house of Lord Handelmort",
                                    "In his house he has our tribal totem",
                                    "We need it back",
                                ],
                            )
                            .await?;
                            let sub_opt: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "Ok I will get it back",
                                    "Why does he have it?",
                                    "How can I find Handelmort's house?",
                                ],
                            )
                            .await?;
                            //do not send over
                            if sub_opt == 0 {
                                say(cx, Some(player), Some(n), &["Ok I will get it back"]).await?;
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                            } else if sub_opt == 1 {
                                say(cx, Some(player), Some(n), &["Why does he have it?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Lord Handelmort is an Ardougnese explorer",
                                        "Which mean he think he allowed to come and steal our stuff",
                                        "To put in his private museum",
                                    ],
                                )
                                .await?;
                                let sub_opt1: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["Ok I will get it back", "How can I find Handelmort's house?"],
                                )
                                .await?;
                                //do not send over
                                if sub_opt1 == 0 {
                                    say(cx, Some(player), Some(n), &["Ok I will get it back"]).await?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                                } else if sub_opt1 == 1 {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["How can I find Handelmort's house", "Ardougne is a big place"],
                                    )
                                    .await?;
                                    npcsay(cx, Some(player), Some(n), &["I don't know Ardougne"]).await?;
                                }
                            } else if sub_opt == 2 {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["How can I find Handelmort's house", "Ardougne is a big place"],
                                )
                                .await?;
                                npcsay(cx, Some(player), Some(n), &["I don't know Ardougne"]).await?;
                            }
                        } else if opt == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "A proud and noble tribe of Karamja",
                                    "Now we are few",
                                    "Men come from across sea",
                                    "And settle on our hunting grounds",
                                ],
                            )
                            .await?;
                        }
                    }
                    1 | 2 => {
                        npcsay(cx, Some(player), Some(n), &["Have you got our totem back?"]).await?;
                        if player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .count_id_i32(cx, ItemId::TRIBAL_TOTEM.id())?
                            >= 1
                        {
                            say(cx, Some(player), Some(n), &["Yes I have"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Thank you brave adventurer"]).await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::TRIBAL_TOTEM)
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Here have some freshly cooked Karamja fish", "Caught specially by our people"],
                            )
                            .await?;
                            // The totem may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::TRIBAL_TOTEM.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            give(cx, Some(player), ItemId::SWORDFISH.id(), 5)?;
                        } else {
                            say(cx, Some(player), Some(n), &["No it's not that easy"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Bah, you no good"]).await?;
                        }
                    }
                    -1 => {
                        npcsay(cx, Some(player), Some(n), &["greetings esteemed thief"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::HORACIO.id() {
                npcsay(cx, Some(player), Some(n), &["It's a fine day to be out in the garden isn't it?"]).await?;
                let menu: i32 =
                    multi_player_npc_bool_strs(cx, player, Some(n), false, &["Yes, it's very nice", "So who are you?"])
                        .await?;
                //do not send over
                if menu == 0 {
                    say(cx, Some(player), Some(n), &["Yes, it's very nice"]).await?;
                } else if menu == 1 {
                    say(cx, Some(player), Some(n), &["So who are you"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "My name is Horacio Dobson",
                            "I am the gardener to Lord Handelmort",
                            "All this around you is my handywork",
                        ],
                    )
                    .await?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? != 0 {
                        let sub_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["So do you garden round the back too?", "Do you need any help?"],
                        )
                        .await?;
                        if sub_menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["That I do"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["Doesn't all this security in this house", "get in your way?"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Ah, I'm used to all that",
                                    "I have my keys, the dogs knows me",
                                    "And I know by heart the combination to the door lock",
                                    "It's rather easy, it's his middle name",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Who's middle name?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Hmm I shouldn't have said that", "Forget I said it"])
                                .await?;
                        } else if sub_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Trying to muscle in on my job ehh?", "I'm happy to do this all myself"],
                            )
                            .await?;
                        }
                    }
                }
            } else if n.get_id(cx)? == NpcId::WIZARD_CROMPERTY.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Hello there", "My name is Cromperty", "I am a wizard and an inventor"],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["Two jobs, thats got to be tough", "So what have you invented?"])
                        .await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Not when you combine them it isn't", "I invent magic things"])
                        .await?;
                    let sub_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["So what have you invented?", "Well I shall leave you to your inventing"],
                    )
                    .await?;
                    if sub_menu == 0 {
                        self.invented_dialogue(cx, player, n).await?;
                    }
                } else if menu == 1 {
                    self.invented_dialogue(cx, player, n).await?;
                }
            } else if n.get_id(cx)? == NpcId::RPDT_EMPLOYEE.id() {
                npcsay(cx, Some(player), Some(n), &["Welcome to RPDT"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("label"))?
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? == 1)
                {
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["So when are you going to deliver this crate?", "Thank you, it's interesting in here"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["I suppose I could do it now"]).await?;
                        n.teleport(cx, 558, 616)?;
                        let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?
                            .get_game_object_point(cx, Some(point::location(cx, 558, 617)?))?;
                        player.get_world(cx)?.unregister_game_object(cx, obj)?;
                        player.get_world(cx)?.delayed_spawn_object(
                            cx,
                            nn(&obj)?.get_loc(cx)?,
                            nn(&config(cx)?)?.scaled_game_ms(cx, 30000)? as i32,
                        )?;
                        mes(cx, &["The employee picks up the crate"])?;
                        delay(cx, 3).await?;
                        n.teleport(cx, 559, 612)?;
                        mes(cx, &["And takes it out to be delivered"])?;
                        delay(cx, 3).await?;
                        player.get_cache(cx)?.remove(cx, Some("label"))?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["Thank you very much"]).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for TribalTotem {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 328) && (item.get_catalog_id(cx)? == ItemId::ADDRESS_LABEL.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 328) && (item.get_catalog_id(cx)? == ItemId::ADDRESS_LABEL.id()) {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    player.message(cx, Some("You've already done this!"))?;
                } else {
                    player.message(cx, Some("You stick the label on the crate"))?;
                    say(cx, Some(player), None, &["Now I just need someone to deliver it for me"]).await?;
                    // The label may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ADDRESS_LABEL.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.get_cache(cx)?.store(cx, Some("label"), true)?;
                }
            }
            Ok(())
        })
    }
}
