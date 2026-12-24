// Translated from fastrsc/content/plugins/authentic/quests/members/PlagueCity.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_gate;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct PlagueCity {
    me: Weak<PlagueCity>,
}
impl PlagueCity {
    pub const ALRENAS_CUPBOARD_OPEN: i32 = 452;
    pub const ALRENAS_CUPBOARD_CLOSED: i32 = 451;
    pub fn new(cx: &Cx) -> Result<Rc<PlagueCity>> {
        Ok(Rc::new_cyclic(|me| PlagueCity { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PlagueCity> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn post_bravek_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let finale: i32 = multi_player_npc_bool_strs(
            cx,
            player,
            Some(n),
            false,
            &["Ok I'll go speak to them", "Is that all anyone says around here?", "They won't listen to me"],
        )
        .await?;
        //do not send over
        if finale == 0 {
            say(cx, Some(player), Some(n), &["Ok I'll go speak to them"]).await?;
        } else if finale == 1 {
            say(cx, Some(player), Some(n), &["Is that all anyone says around here"]).await?;
            npcsay(cx, Some(player), Some(n), &["Well they know best about plague issues"]).await?;
            let last2: i32 = multi(
                cx,
                player,
                Some(n),
                &["Don't you want to take an interest in it at all?", "They won't listen to me"],
            )
            .await?;
            if last2 == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Nope I don't wish to take a deep interest in plagues", "That stuff is too scary for me"],
                )
                .await?;
                let last3: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "I see why people say you're a weak leader",
                        "Ok I'll talk to the mourners",
                        "they won't listen to me",
                    ],
                )
                .await?;
                //do not send over
                if last3 == 0 {
                    say(cx, Some(player), Some(n), &["I see why people say you're a weak leader"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "bah people always criticise their leaders",
                            "But delegating is the only way to lead",
                            "I delegate all plague issues to the mourners",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["this whole city is a plague issue"]).await?;
                } else if last3 == 1 {
                    say(cx, Some(player), Some(n), &["Ok I'll talk to the mourners"]).await?;
                } else if last3 == 2 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "They won't listen to me",
                            "They say I'm not properly equipped to go in the house",
                            "Though I do have a very effective gas mask",
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "hmm well I guess they're not taking the issue of a kidnap seriously enough",
                            "They do go a bit far sometimes",
                            "I've heard of Elena, she has helped us a lot",
                            "Ok I'll give you this warrant to enter the house",
                        ],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::WARRANT.id(), 1)?;
                }
            } else if last2 == 1 {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "They say I'm not properly equipped to go in the house",
                        "Though I do have a very effective gas mask",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "hmm well I guess they're not taking the issue of a kidnap seriously enough",
                        "They do go a bit far sometimes",
                        "I've heard of Elena, she has helped us a lot",
                        "Ok I'll give you this warrant to enter the house",
                    ],
                )
                .await?;
                give(cx, Some(player), ItemId::WARRANT.id(), 1)?;
            }
        } else if finale == 2 {
            say(
                cx,
                Some(player),
                Some(n),
                &[
                    "They won't listen to me",
                    "They say I'm not properly equipped to go in the house",
                    "Though I do have a very effective gas mask",
                ],
            )
            .await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "hmm well I guess they're not taking the issue of a kidnap seriously enough",
                    "They do go a bit far sometimes",
                    "I've heard of Elena, she has helped us a lot",
                    "Ok I'll give you this warrant to enter the house",
                ],
            )
            .await?;
            give(cx, Some(player), ItemId::WARRANT.id(), 1)?;
        }
        Ok(())
    }
}
impl QuestInterface for PlagueCity {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::PLAGUE_CITY);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Plague City (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.plague_city.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the plague city quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.plague_city.get().reward(cx)?;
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
impl OpLocTrigger for PlagueCity {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![448, 449, 456, 457, PlagueCity::ALRENAS_CUPBOARD_OPEN, PlagueCity::ALRENAS_CUPBOARD_CLOSED,]),
            obj.get_id(cx)?,
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == PlagueCity::ALRENAS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == PlagueCity::ALRENAS_CUPBOARD_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, PlagueCity::ALRENAS_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, PlagueCity::ALRENAS_CUPBOARD_CLOSED)?;
                } else {
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 2)
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    {
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GASMASK.id(), Some(false))? {
                            player.message(cx, Some("you find a protective mask"))?;
                            give(cx, Some(player), ItemId::GASMASK.id(), 1)?;
                        } else {
                            player.message(cx, Some("it's an old dusty cupboard"))?;
                        }
                    }
                }
            } else if obj.get_id(cx)? == 448 {
                player.message(cx, Some("you climb up the mud pile"))?;
                player.teleport_i32_i32_bool(cx, 620, 578, false)?;
            } else if obj.get_id(cx)? == 449 {
                //gasmask no longer needed only if plague city and biohazard are done
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == (-1))
                {
                    player.message(cx, Some("you climb through the sewer pipe"))?;
                    player.teleport_i32_i32_bool(cx, 632, 589, false)?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 5)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::GASMASK.id())? {
                        player.message(cx, Some("you climb through the sewer pipe"))?;
                        player.teleport_i32_i32_bool(cx, 632, 589, false)?;
                    } else {
                        player.message(cx, Some("You should wear your gasmask"))?;
                        player.message(cx, Some("Before entering west Ardougne"))?;
                    }
                    return Ok(());
                }
                player.message(cx, Some("the grill is too secure"))?;
                player.message(cx, Some("you can't pull it off alone"))?;
            } else if obj.get_id(cx)? == 456 {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 11)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.message(cx, Some("the barrel is empty"))?;
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LITTLE_KEY.id(), Some(false))? {
                    player.message(cx, Some("You find a small key in the barrel"))?;
                    give(cx, Some(player), ItemId::LITTLE_KEY.id(), 1)?;
                } else {
                    player.message(cx, Some("the barrel is empty"))?;
                }
            } else if obj.get_id(cx)? == 457 {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 11)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.message(cx, Some("you go through the gate"))?;
                    do_gate(cx, player, obj, 181).await?;
                    return Ok(());
                }
                if player.get_y(cx)? >= 3448 {
                    player.get_world(cx)?.replace_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            181,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 2000)? as i32,
                    )?;
                    player.message(cx, Some("you go through the gate"))?;
                    player.teleport_i32_i32_bool(cx, 637, 3447, false)?;
                } else {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LITTLE_KEY.id(), Some(false))? {
                        player.message(cx, Some("The gate is locked"))?;
                        player.message(cx, Some("Why don't you use your key on the gate?"))?;
                    } else {
                        let elena: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ELENA.id(), 10)?;
                        if elena.is_some() {
                            npcsay(cx, Some(player), elena, &["Hey get me out of here please"]).await?;
                            say(cx, Some(player), elena, &["I would do but I don't have a key"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                elena,
                                &[
                                    "I think there may be one around here somewhere",
                                    "I'm sure I saw them stashing it somewhere",
                                ],
                            )
                            .await?;
                            let menu: i32 =
                                multi(cx, player, elena, &["Have you caught the plague?", "Ok I will look for it"])
                                    .await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), elena, &["No, I have none of the symptoms"]).await?;
                                say(cx, Some(player), elena, &["Strange I was told this house was plague infected"])
                                    .await?;
                                npcsay(cx, Some(player), elena, &["I suppose that was a cover up by the kidnappers"])
                                    .await?;
                            } else if menu == 1 {
                                // Nothing
                            }
                        } else {
                            player.message(cx, Some("Elena is currently busy"))?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for PlagueCity {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::EDMOND.id(),
                NpcId::ALRENA.id(),
                NpcId::JETHICK.id(),
                NpcId::TED_REHNISON.id(),
                NpcId::MARTHA_REHNISON.id(),
                NpcId::MILLI_REHNISON.id(),
                NpcId::BILLY_REHNISON.id(),
                NpcId::CLERK.id(),
                NpcId::BRAVEK.id(),
                NpcId::ELENA.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ELENA.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 11)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.message(cx, Some("You have already rescued Elena"))?;
                    return Ok(());
                }
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["Hi, you're free to go", "Your kidnappers don't seem to be about right now"],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Thank you, Being kidnapped was so inconvenient",
                        "I was on my way back to East Ardougne with some samples",
                        "I want to see if I can diagnose a cure for this plague",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Well you can leave via the manhole cover near the gate"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["If you go and see my father", "I'll make sure he adequately rewards you"],
                )
                .await?;
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 11)?;
            } else if n.get_id(cx)? == NpcId::BRAVEK.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    8 => {
                        npcsay(cx, Some(player), Some(n), &["My head hurts", "I'll speak to you another day"]).await?;
                        let menu: i32 =
                            multi(cx, player, Some(n), &["This is really important though", "Ok goodbye"]).await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I can't possibly speak to you with my head spinning like this",
                                    "I went a bit heavy on the drink again last night",
                                    "curse my herbalist",
                                    "she made the best hang over cures",
                                    "Darn inconvenient of her catching the plague",
                                ],
                            )
                            .await?;
                            let menu2: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Ok goodbye", "You shouldn't drink so much then", "Do you know what is in the cure?"],
                            )
                            .await?;
                            if menu2 == 0 {
                                // nothing
                            } else if menu2 == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well positions of responsibility are hard",
                                        "I need something to take my mind off things",
                                        "especially with the problems this place has",
                                    ],
                                )
                                .await?;
                                let menu3: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &[
                                        "Ok goodbye",
                                        "Do you know what is in the cure?\"",
                                        "I don't think drink is the best solution",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if menu3 == 0 {
                                    say(cx, Some(player), Some(n), &["Ok goodbye"]).await?;
                                } else if menu3 == 1 {
                                    say(cx, Some(player), Some(n), &["Do you know what is in the cure?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Hmm let me think",
                                            "ouch - thinking not clever",
                                            "Ah here, she did scribble it down for me",
                                        ],
                                    )
                                    .await?;
                                    player.message(cx, Some("Bravek hands you a tatty piece of paper"))?;
                                    give(cx, Some(player), ItemId::SCRUFFY_NOTE.id(), 1)?;
                                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 9)?;
                                } else if menu3 == 2 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "uurgh",
                                            "My head still hurts too much to think straight",
                                            "Oh for one of Trudi's hangover cures",
                                        ],
                                    )
                                    .await?;
                                }
                            } else if menu2 == 2 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Hmm let me think",
                                        "ouch - thinking not clever",
                                        "Ah here, she did scribble it down for me",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("Bravek hands you a tatty piece of paper"))?;
                                give(cx, Some(player), ItemId::SCRUFFY_NOTE.id(), 1)?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 9)?;
                            }
                        } else if menu == 1 {
                            // nothing
                        }
                    }
                    9 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "uurgh",
                                "My head still hurts too much to think straight",
                                "Oh for one of Trudi's hangover cures",
                            ],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HANGOVER_CURE.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["Try this"]).await?;
                            mes(cx, &["You give Bravek the hangover cure"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Bravek gulps down the foul looking liquid"])?;
                            delay(cx, 3).await?;
                            // The cure may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::HANGOVER_CURE.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "grruurgh",
                                    "Ooh that's much better",
                                    "thanks that's the clearest my head has felt in a month",
                                    "Ah now what was it you wanted me to do for you?",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 10)?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I need to rescue a kidnap victim called Elena",
                                    "She's being held in a plague house I need permission to enter",
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Well the mourners deal with that sort of thing"])
                                .await?;
                            self.post_bravek_dialogue(cx, player, n).await?;
                        }
                    }
                    10 | 11 | -1 => {
                        npcsay(cx, Some(player), Some(n), &["thanks again for the hangover cure"]).await?;
                        if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WARRANT.id(), Some(false))?
                            || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 11))
                            || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                        {
                            say(cx, Some(player), Some(n), &["Not a problem, happy to help out"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I'm just having a little bit of whisky", "then I'll feel really good"],
                            )
                            .await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["Ah now what was it you wanted me to do for you?"])
                                .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I need to rescue Elena",
                                    "She's now a kidnap victim",
                                    "She's being held in a plague house I need permission to enter",
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Well the mourners deal with that sort of thing"])
                                .await?;
                            self.post_bravek_dialogue(cx, player, n).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::CLERK.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 10 | 11 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello welcome to the civic office of west Ardougne", "How can I help you?"],
                        )
                        .await?;
                        let menu_man: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["who is through that door?", "I'm just looking thanks"],
                        )
                        .await?;
                        //do not send over
                        if menu_man == 0 {
                            say(cx, Some(player), Some(n), &["Who is through that door?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["The city warder Bravek is in there"]).await?;
                            say(cx, Some(player), Some(n), &["Can i go in?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["He has asked not to be disturbed"]).await?;
                        } else if menu_man == 1 {
                            say(cx, Some(player), Some(n), &["I'm just looking thanks"]).await?;
                        }
                    }
                    8 | 9 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello welcome to the civic office of west Ardougne", "How can I help you?"],
                        )
                        .await?;
                        let first: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "I need permission to enter a plague house",
                                "who is through that door?",
                                "I'm just looking thanks",
                            ],
                        )
                        .await?;
                        //do not send over
                        if first == 0 {
                            say(cx, Some(player), Some(n), &["I need permission to enter a plague house"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Rather you than me",
                                    "Well the mourners normally deal with that stuff",
                                    "You should speak to them",
                                    "Their headquarters are right near the city gate",
                                ],
                            )
                            .await?;
                            let menu_menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "I'll try asking them then",
                                    "Surely you don't let them run everything for you?",
                                    "This is urgent though",
                                ],
                            )
                            .await?;
                            if menu_menu == 0 {
                                // nothing
                            } else if menu_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well they do know what they're doing there",
                                        "If they did start doing something badly",
                                        "Bravek the city warder",
                                        "would have the power to override",
                                        "I can't see that happening though",
                                    ],
                                )
                                .await?;
                                let second: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["I'll try asking them then", "Can i speak to Bravek anyway?"],
                                )
                                .await?;
                                //do not send over
                                if second == 0 {
                                    say(cx, Some(player), Some(n), &["I'll try asking them then"]).await?;
                                } else if second == 1 {
                                    say(cx, Some(player), Some(n), &["Can I speak to Bravek anyway?"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["He has asked not to be disturbed\""]).await?;
                                    let third: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["This is urgent though", "Ok I will leave him alone"],
                                    )
                                    .await?;
                                    if third == 0 {
                                        say(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["Someone's been kidnapped", "and is being held in a plague house"],
                                        )
                                        .await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                Some("I'll see what I can do I suppose".to_string()),
                                                Some(player.get_text(cx, "PlagueCityMrBravekTheresSomeoneHere")?),
                                            ],
                                        )
                                        .await?;
                                        let bravek: Option<Npc> =
                                            ifnearvisnpc(cx, Some(player), NpcId::BRAVEK.id(), 15)?;
                                        if bravek.is_some() {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                bravek,
                                                &["I suppose they can come in then", "If they keep it short"],
                                            )
                                            .await?;
                                            player.message(cx, Some("You go into the office"))?;
                                            player.teleport_i32_i32_bool(cx, 647, 585, false)?;
                                        }
                                    } else if third == 1 {
                                        // nothing
                                    }
                                }
                            } else if menu_menu == 2 {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Someone's been kidnapped", "and is being held in a plague house"],
                                )
                                .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        Some("I'll see what I can do I suppose".to_string()),
                                        Some(player.get_text(cx, "PlagueCityMrBravekTheresSomeoneHere")?),
                                    ],
                                )
                                .await?;
                                let bravek: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BRAVEK.id(), 15)?;
                                if bravek.is_some() {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        bravek,
                                        &["I suppose they can come in then", "If they keep it short"],
                                    )
                                    .await?;
                                    player.message(cx, Some("You go into the office"))?;
                                    player.teleport_i32_i32_bool(cx, 647, 585, false)?;
                                }
                            }
                        } else if first == 1 {
                            say(cx, Some(player), Some(n), &["Who is through that door?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["The city warder Bravek is in there"]).await?;
                            say(cx, Some(player), Some(n), &["Can i go in?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["He has asked not to be disturbed"]).await?;
                            let second: i32 =
                                multi(cx, player, Some(n), &["This is urgent though", "Ok I will leave him alone"])
                                    .await?;
                            if second == 0 {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Someone's been kidnapped", "and is being held in a plague house"],
                                )
                                .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        Some("I'll see what I can do I suppose".to_string()),
                                        Some(player.get_text(cx, "PlagueCityMrBravekTheresSomeoneHere")?),
                                    ],
                                )
                                .await?;
                                let bravek: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BRAVEK.id(), 15)?;
                                if bravek.is_some() {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        bravek,
                                        &["I suppose they can come in then", "If they keep it short"],
                                    )
                                    .await?;
                                    player.message(cx, Some("You go into the office"))?;
                                    player.teleport_i32_i32_bool(cx, 647, 585, false)?;
                                }
                            } else if second == 1 {
                                // nothing
                            }
                        } else if first == 2 {
                            say(cx, Some(player), Some(n), &["I'm just looking thanks"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::BILLY_REHNISON.id() {
                player.message(cx, Some("Billy is not interested in talking"))?;
            } else if n.get_id(cx)? == NpcId::MILLI_REHNISON.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    6 => {
                        say(cx, Some(player), Some(n), &["Hello", "Your parents say you saw what happened to Elena"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "sniff",
                                "Yes I was near the south east corner",
                                "When I saw Elena walking by",
                                "I was about to run to greet her",
                                "when some men jumped out",
                                "Shoved a sack over her head",
                                "and dragged her into a building",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Which building?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["It was the mossy windowless building", "In that south east corner of west Ardougne"],
                        )
                        .await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 7)?;
                    }
                    7 | 8 | 9 | 10 => {
                        npcsay(cx, Some(player), Some(n), &["Have you found Elena yet?"]).await?;
                        say(cx, Some(player), Some(n), &["No I am still looking"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I hope you find her", "She was nice"]).await?;
                    }
                    -1 => {
                        npcsay(cx, Some(player), Some(n), &["Have you found Elena yet?"]).await?;
                        say(cx, Some(player), Some(n), &["Yes she's safe at home"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I hope she comes and visits sometime"]).await?;
                        say(cx, Some(player), Some(n), &["Maybe"]).await?;
                    }
                    _ => {}
                }
            } else if (n.get_id(cx)? == NpcId::TED_REHNISON.id()) || (n.get_id(cx)? == NpcId::MARTHA_REHNISON.id()) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    6 => {
                        say(cx, Some(player), Some(n), &["Hi I hear a woman called Elena is staying here"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes she was staying here",
                                "but slightly over a week ago she was getting ready to go back",
                                "However she never managed to leave",
                                "My daughter Milli was playing near the west wall",
                                "When she saw some shadowy figures jump out and grab her",
                                "Milli is upstairs if you wish to speak to her",
                            ],
                        )
                        .await?;
                    }
                    7 => {
                        npcsay(cx, Some(player), Some(n), &["Any luck with finding Elena yet?"]).await?;
                        say(cx, Some(player), Some(n), &["Not yet"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I wish you luck she did a lot for us"]).await?;
                    }
                    11 | -1 => {
                        npcsay(cx, Some(player), Some(n), &["Any luck with finding Elena yet?"]).await?;
                        say(cx, Some(player), Some(n), &["Yes she is safe at home now"]).await?;
                        npcsay(cx, Some(player), Some(n), &["That's good to hear she helped us a lot"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::JETHICK.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    5 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello I don't recognise you", "We don't get many newcomers around here"],
                        )
                        .await?;
                        let first: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Hi I'm looking for a woman from east Ardougne", "So who's in charge here?"],
                        )
                        .await?;
                        if first == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "East Ardougnian women are easier to find in east Ardougne",
                                    "Not many would come to west ardougne to find one",
                                    "Any particular woman you have in mind?",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Yes a lady called Elena"]).await?;
                            npcsay(cx, Some(player), Some(n), &["What does she look like?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PICTURE.id(), Some(false))? {
                                player.message(cx, Some("You show the picture to Jethick"))?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Ah yes I recognise her",
                                        "She was over here to help aid plague victims",
                                        "I think she is staying over with the Rehnison family",
                                        "They live in the small timbered building at the far north side of town",
                                        "I've not seen her around here in a while mind you",
                                    ],
                                )
                                .await?;
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::PLAGUE_CITY_BOOK.id(),
                                    Some(false),
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "I don't suppose you could run me a little errand?",
                                            "While you are over there",
                                            "I borrowed this book from them",
                                            "can you return it?",
                                        ],
                                    )
                                    .await?;
                                    player.message(cx, Some("Jethick gives you a book"))?;
                                    give(cx, Some(player), ItemId::PLAGUE_CITY_BOOK.id(), 1)?;
                                }
                            } else {
                                say(cx, Some(player), Some(n), &["Um brown hair, in her twenties"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Hmm that doesn't narrow it down a huge amount",
                                        "I'll need to know more than that",
                                    ],
                                )
                                .await?;
                            }
                        } else if first == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well King tyras has wandered off in to the west kingdom",
                                    "He doesn't care about the mess he's left here",
                                    "The city warder Bravek is in charge at the moment",
                                    "He's not much better",
                                ],
                            )
                            .await?;
                        }
                    }
                    6 | 7 | 8 | 9 | 10 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello I don't recognise you", "We don't get many newcomers around here"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::ALRENA.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello madam"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh hello there"]).await?;
                        say(cx, Some(player), Some(n), &["are you ok?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["not too bad", "I've just got some troubles on my mind"])
                            .await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello, Edmond has asked me to help find your daughter"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "yes he told me",
                                "I've begun making your special gas mask",
                                "but i need some dwellberries to finish it",
                            ],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DWELLBERRIES.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["yes I've got some here"]).await?;
                            mes(cx, &["you give the dwellberries to alrena"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["alrena crushes the berries into a smooth paste"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["she then smears the paste over a strange mask"])?;
                            delay(cx, 3).await?;
                            // The berries may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::DWELLBERRIES.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            give(cx, Some(player), ItemId::GASMASK.id(), 1)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "there we go all done",
                                    "while in west ardougne you must wear this at all times",
                                    "or you'll never make it back",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("alrena gives you the mask"))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "while you two are digging I'll make a spare mask",
                                    "I'll hide it in the cupboard incase the mourners come in",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                        } else {
                            say(cx, Some(player), Some(n), &["I'll try to get some"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the best place to look is in mcgrubor's wood to the north"],
                            )
                            .await?;
                        }
                    }
                    2 => {
                        if player.get_cache(cx)?.has_key(cx, Some("soil_soften"))? {
                            say(cx, Some(player), Some(n), &["hello again alrena"]).await?;
                            npcsay(cx, Some(player), Some(n), &["how's the tunnel going?"]).await?;
                            say(cx, Some(player), Some(n), &["I'm getting there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "one of the mourners has been sniffing around",
                                    "asking questions about you and Edmond",
                                    "you should keep an eye out for him",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok, thanks alrena"]).await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hello alrena"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello darling", "how's that tunnel coming along?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["we're getting there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well I'm sure you're quicker than Edmond"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["i just need to soften the soil and then we'll start digging"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "if you lose your protective clothing I've made a spare set",
                                "they're hidden in the cupboard incase the mourners come in",
                            ],
                        )
                        .await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello alrena"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Hi, have you managed to get through to west ardougne?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["not yet, but i should be going through soon"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "make sure you wear your mask while you are over there",
                                "i can't think of a worse way to die",
                            ],
                        )
                        .await?;
                    }
                    4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                        say(cx, Some(player), Some(n), &["hello alrena"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello, any word on elena?"]).await?;
                        say(cx, Some(player), Some(n), &["not yet I'm afraid"]).await?;
                    }
                    11 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Thank you for rescuing my daughter",
                                "Elena has told me of your bravery",
                                "In entering a house that could have been plague infected",
                                "I can't thank you enough",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::EDMOND.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello old man"]).await?;
                        player.message(cx, Some("the man looks upset"))?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I've got to find my daughter", "i pray that she's still alive"],
                        )
                        .await?;
                        let first_menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["What's happened to her?", "Well, good luck with finding her"],
                        )
                        .await?;
                        //do not send over
                        if first_menu == 0 {
                            say(cx, Some(player), Some(n), &["what's happened to her?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "elena's a missionary and a healer",
                                    "three weeks ago she managed to cross the ardougne wall",
                                    "no one's allowed to cross the wall in case they spread the plague",
                                    "but after hearing the screams of suffering she felt she had to help",
                                    "she said she'd be gone for a few days but we've heard nothing since",
                                ],
                            )
                            .await?;
                            let second_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Tell me more about the plague", "Can i help find her?", "I'm sorry i have to go"],
                            )
                            .await?;
                            //do not send over
                            if second_menu == 0 {
                                say(cx, Some(player), Some(n), &["Tell me more about the plague"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "The mourners can tell you more than me",
                                        "they're the only ones allowed to cross the border",
                                        "I do know the plague is a horrible way to go",
                                        "that's why elena felt she had to go help",
                                    ],
                                )
                                .await?;
                                let third_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["Can I help find her?", "I'm sorry i have to go"],
                                )
                                .await?;
                                //do not send over
                                if third_menu == 0 {
                                    say(cx, Some(player), Some(n), &["can i help find her?"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["really, would you?", "I've been working on a plan to get over the wall", "but I'm too old and tired to carry it through", "if you're going over the first thing you'll need is protection from the plague", "My wife made a special gasmask  for elena", "with dwellberries rubbed into it", "Dwellberries help repel the virus", "We need some more though", ]).await?;
                                    say(cx, Some(player), Some(n), &["Where can I find these Dwellberries?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["the only place i know is mcgrubor's wood to the north"],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["ok I'll go get some"]).await?;
                                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                                } else if third_menu == 1 {
                                    say(cx, Some(player), Some(n), &["I'm sorry i have to go"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["ok then goodbye"]).await?;
                                }
                            } else if second_menu == 1 {
                                say(cx, Some(player), Some(n), &["can i help find her?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["really, would you?", "I've been working on a plan to get over the wall", "but I'm too old and tired to carry it through", "if you're going over the first thing you'll need is protection from the plague", "My wife made a special gasmask  for elena", "with dwellberries rubbed into it", "Dwellberries help repel the virus", "We need some more though", ]).await?;
                                say(cx, Some(player), Some(n), &["Where can I find these Dwellberries?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["the only place i know is mcgrubor's wood to the north"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["ok I'll go get some"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if second_menu == 2 {
                                say(cx, Some(player), Some(n), &["I'm sorry i have to go"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then goodbye"]).await?;
                            }
                        } else if first_menu == 1 {
                            say(cx, Some(player), Some(n), &["Well, good luck with finding her"]).await?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello Edmond"]).await?;
                        npcsay(cx, Some(player), Some(n), &["have you got the dwellberries?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DWELLBERRIES.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["yes i have some here"]).await?;
                            npcsay(cx, Some(player), Some(n), &["take them to my wife alrena"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["sorry I'm afraid not"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["you'll probably find them in mcgrubor's wood to the north"],
                            )
                            .await?;
                        }
                    }
                    2 => {
                        if player.get_cache(cx)?.has_key(cx, Some("soil_soften"))? {
                            say(cx, Some(player), Some(n), &["I've soaked the soil with water"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["that's great it should be soft enough to dig through now"],
                            )
                            .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hi Edmond, I've got the gasmask now"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "good stuff now for the digging",
                                "beneath are the ardougne sewers",
                                "there you'll find access to west ardougne",
                                "the problem is the soil is rock hard",
                                "you'll need to pour on some  buckets of water to soften it up",
                                "I'll keep an eye out for the mourners",
                            ],
                        )
                        .await?;
                    }
                    3 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Edmond, I can't get through to west ardougne",
                                "there's an iron grill blocking my way",
                                "i can't pull it off alone",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "if you get some rope you could tie it to the grill",
                                "then we could both pull it from here",
                            ],
                        )
                        .await?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["I've tied the other end of this rope to the grill"]).await?;
                        mes(cx, &["Edmond gets a good grip on the rope"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["together you tug the rope"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you hear a clunk as you both fly backwards"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that's done the job",
                                "Remember always wear the gasmask",
                                "otherwise you'll die over there for certain",
                                "and please bring my elena back safe and sound",
                            ],
                        )
                        .await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
                    }
                    5 | 6 | 7 | 8 | 9 | 10 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Have you found Elena yet?"]).await?;
                        say(cx, Some(player), Some(n), &["Not yet, it's big city over there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I hope it's not to late"]).await?;
                    }
                    11 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Thank you thank you",
                                "Elena beat you back by minutes",
                                "now I said I'd give you a reward",
                            ],
                        )
                        .await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "What can I give you as a reward I wonder?",
                                "Here take this magic scroll",
                                "I have little use for it, but it may help you",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::MAGIC_SCROLL.id(), 1)?;
                        player.message(cx, Some("This story is to be continued"))?;
                    }
                    -1 => {
                        if (nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::MAGIC_SCROLL.id())?
                            || player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MAGIC_SCROLL.id())?)
                            || player.get_cache(cx)?.has_key(cx, Some("ardougne_scroll"))?
                        {
                            npcsay(cx, Some(player), Some(n), &["Ah hello again", "And thank you again"]).await?;
                            say(cx, Some(player), Some(n), &["No problem"]).await?;
                        } else if ((!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::MAGIC_SCROLL.id())?)
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MAGIC_SCROLL.id())?))
                            && (!player.get_cache(cx)?.has_key(cx, Some("ardougne_scroll"))?)
                        {
                            let no_scroll: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Do you have any more of those scrolls?", "no problem"],
                            )
                            .await?;
                            //do not send over
                            if no_scroll == 0 {
                                say(cx, Some(player), Some(n), &["Do you have any more of those scrolls?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["yes here you go"]).await?;
                                give(cx, Some(player), ItemId::MAGIC_SCROLL.id(), 1)?;
                            } else {
                                say(cx, Some(player), Some(n), &["No problem"]).await?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for PlagueCity {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 447) || (obj.get_id(cx)? == 449))
            || ((obj.get_id(cx)? == 457) && (item.get_catalog_id(cx)? == ItemId::LITTLE_KEY.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 447 {
                if item.get_catalog_id(cx)? == ItemId::BUCKET_OF_WATER.id() {
                    if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2 {
                        let mut buckets: i32 = 0;
                        if player.get_cache(cx)?.has_key(cx, Some("soil_buckets"))? {
                            buckets = player.get_cache(cx)?.get_int(cx, "soil_buckets")?;
                        }
                        if buckets >= 3 {
                            // triggers on the fourth bucket
                            mes(cx, &["you poor the water onto the soil"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the soil softens slightly"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the soil is soft enough to dig into"])?;
                            delay(cx, 3).await?;
                            // The bucket of water may be gone by the end of the pour, a deliberate deviation (design §2, U179).
                            if !ifheld(cx, player, ItemId::BUCKET_OF_WATER.id(), 1)? {
                                return Ok(());
                            }
                            if !player.get_cache(cx)?.has_key(cx, Some("soil_soften"))? {
                                player.get_cache(cx)?.store(cx, Some("soil_soften"), true)?;
                            }
                        } else {
                            mes(cx, &["you poor the water onto the soil"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the soil softens slightly"])?;
                            delay(cx, 3).await?;
                        }
                        // The bucket of water may be gone by the end of the pour, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BUCKET_OF_WATER.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?;
                        buckets += 1;
                        player.get_cache(cx)?.set(cx, "soil_buckets", buckets)?;
                    } else {
                        player.message(cx, Some("You see no reason to do that at the moment"))?;
                    }
                }
                if item.get_catalog_id(cx)? == ItemId::SPADE.id() {
                    if (player.get_cache(cx)?.has_key(cx, Some("soil_soften"))?
                        || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 3))
                        || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                    {
                        mes(cx, &["you dig deep into the soft soil"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Suddenly it crumbles away"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you fall through"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["and land in the sewer"])?;
                        delay(cx, 3).await?;
                        player.teleport_i32_i32_bool(cx, 621, 3414, false)?;
                        player.message(cx, Some("Edmond follows you down the hole"))?;
                        if player.get_cache(cx)?.has_key(cx, Some("soil_soften"))? {
                            player.get_cache(cx)?.remove(cx, Some("soil_soften"))?;
                        }
                        if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 2 {
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                        }
                    } else {
                        mes(cx, &["you dig the soil"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The ground is rather hard"])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if obj.get_id(cx)? == 449 {
                if item.get_catalog_id(cx)? == ItemId::ROPE.id() {
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 4)
                        || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                    {
                        player.message(cx, Some("nothing interesting happens"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("you tie one end of the rope to the sewer pipe's grill"))?;
                    player.message(cx, Some("and hold the other end in your hand"))?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 3 {
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                    }
                }
            } else if (obj.get_id(cx)? == 457) && (item.get_catalog_id(cx)? == ItemId::LITTLE_KEY.id()) {
                player.message(cx, Some("you go through the gate"))?;
                do_gate(cx, player, obj, 181).await?;
            }
            Ok(())
        })
    }
}
