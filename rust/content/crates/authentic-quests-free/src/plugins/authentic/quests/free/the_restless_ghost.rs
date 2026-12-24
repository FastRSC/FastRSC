// Translated from fastrsc/content/plugins/authentic/quests/free/TheRestlessGhost.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct TheRestlessGhost {
    me: Weak<TheRestlessGhost>,
}
impl TheRestlessGhost {
    pub const GHOST_COFFIN_OPEN: i32 = 40;
    pub const GHOST_COFFIN_CLOSED: i32 = 39;
    pub fn new(cx: &Cx) -> Result<Rc<TheRestlessGhost>> {
        Ok(Rc::new_cyclic(|me| TheRestlessGhost { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TheRestlessGhost> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn ghost_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::GHOST_RESTLESS.id() {
            if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                player.message(cx, Some("The ghost doesn't appear interested in talking"))?;
                return Ok(());
            }
            if c_id == (-1) {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 3 {
                    say(cx, Some(player), Some(n), &["Hello ghost, how are you?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["How are you doing finding my skull?"]).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::QUEST_SKULL.id(), Some(false))? {
                        say(cx, Some(player), Some(n), &["Sorry, I can't find it at the moment"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah well keep on looking",
                                "I'm pretty sure it's somewhere in the tower south west from here",
                                "There's a lot of levels to the tower, though",
                                "I suppose it might take a little while to find",
                            ],
                        )
                        .await?;
                        // kosher: this condition made player need to restart skull process incl. skeleton fight
                        player.get_cache(cx)?.remove(cx, Some("tried_grab_skull"))?;
                    } else {
                        say(cx, Some(player), Some(n), &["I have found it"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hurrah now I can stop being a ghost",
                                "You just need to put it in my coffin over there",
                                "And I will be free",
                            ],
                        )
                        .await?;
                    }
                    return Ok(());
                }
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 0)
                    || (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::AMULET_OF_GHOSTSPEAK.id())?)
                {
                    say(cx, Some(player), Some(n), &["Hello ghost, how are you?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Wooo wooo wooooo"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Sorry I don't speak ghost",
                            "Ooh that's interesting",
                            "Any hints where I can find some treasure?",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.ghost_dialogue(cx, player, n, Ghost::DONTSPEAK)).await?;
                    } else if choice == 1 {
                        npcsay(cx, Some(player), Some(n), &["Woo wooo", "Woooooooooooooooooo"]).await?;
                        let choice2: i32 =
                            multi(cx, player, Some(n), &["Did he really?", "Yeah that's what I thought"]).await?;
                        if choice2 == 0 {
                            npcsay(cx, Some(player), Some(n), &["Woo"]).await?;
                            let choice3: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["My brother had exactly the same problem", "Goodbye. Thanks for the chat"],
                            )
                            .await?;
                            if choice3 == 0 {
                                npcsay(cx, Some(player), Some(n), &["Woo Wooooo", "Wooooo Woo woo woo"]).await?;
                                let choice4: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Goodbye. Thanks for the chat", "You'll have to give me the recipe some time"],
                                )
                                .await?;
                                if choice4 == 0 {
                                    Box::pin(self.ghost_dialogue(cx, player, n, Ghost::GOODBYE)).await?;
                                } else if choice4 == 1 {
                                    npcsay(cx, Some(player), Some(n), &["Wooooooo woo woooooooo"]).await?;
                                    let choice6: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["Goodbye. Thanks for the chat", "Hmm I'm not sure about that"],
                                    )
                                    .await?;
                                    if choice6 == 0 {
                                        Box::pin(self.ghost_dialogue(cx, player, n, Ghost::GOODBYE)).await?;
                                    } else if choice6 == 1 {
                                        Box::pin(self.ghost_dialogue(cx, player, n, Ghost::NOTSURE)).await?;
                                    }
                                }
                            } else if choice3 == 1 {
                                npcsay(cx, Some(player), Some(n), &["Wooo wooo", "Wooo woooooooooooooooo"]).await?;
                                let choice7: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Goodbye. Thanks for the chat", "Hmm I'm not sure about that"],
                                )
                                .await?;
                                if choice7 == 0 {
                                    Box::pin(self.ghost_dialogue(cx, player, n, Ghost::GOODBYE)).await?;
                                } else if choice7 == 1 {
                                    Box::pin(self.ghost_dialogue(cx, player, n, Ghost::NOTSURE)).await?;
                                }
                            }
                        } else if choice2 == 1 {
                            npcsay(cx, Some(player), Some(n), &["Wooo woooooooooooooo"]).await?;
                            let choice5: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Goodbye. Thanks for the chat", "Hmm I'm not sure about that"],
                            )
                            .await?;
                            if choice5 == 0 {
                                Box::pin(self.ghost_dialogue(cx, player, n, Ghost::GOODBYE)).await?;
                            } else if choice5 == 1 {
                                Box::pin(self.ghost_dialogue(cx, player, n, Ghost::NOTSURE)).await?;
                            }
                        }
                    } else if choice == 2 {
                        npcsay(cx, Some(player), Some(n), &["Wooooooo woo!"]).await?;
                        let choice8: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Sorry I don't speak ghost", "Thank you. You've been very helpful"],
                        )
                        .await?;
                        //do not send over
                        if choice8 == 0 {
                            say(cx, Some(player), Some(n), &["Sorry I don't speak ghost"]).await?;
                            Box::pin(self.ghost_dialogue(cx, player, n, Ghost::DONTSPEAK)).await?;
                        } else if choice8 == 1 {
                            say(cx, Some(player), Some(n), &["Thank you. You've been very helpfull"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Wooooooo"]).await?;
                        }
                    }
                } else {
                    say(cx, Some(player), Some(n), &["Hello ghost, how are you?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Not very good actually"]).await?;
                    say(cx, Some(player), Some(n), &["What's the problem then?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Did you just understand what I said?"]).await?;
                    let choice: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "Yep, now tell me what the problem is",
                            "No, you sound like you're speaking nonsense to me",
                            "Wow, this amulet works",
                        ],
                    )
                    .await?;
                    //do not send over
                    if choice == 0 {
                        say(cx, Some(player), Some(n), &["Yep, now tell me what the problem is"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Wow this is incredible, I didn't expect any one to understand me again"],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes, yes I can understand you",
                                "But have you any idea why you're doomed to be a ghost?",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["I'm not sure"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I've been told a certain task may need to be completed", "So you can rest in peace"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I should think it is probably because ",
                                "A warlock has come along and stolen my skull",
                                "If you look inside my coffin there",
                                "you'll find my corpse without a head on it",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Do you know where this warlock might be now?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I think it was one of the warlocks who lives in the big tower",
                                "In the sea southwest from here",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["Ok I will try and get the skull back for you, so you can rest in peace."],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Ooh thank you. That would be such a great relief", "It is so dull being a ghost"],
                        )
                        .await?;
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST,
                            3,
                        )?;
                    } else if choice == 1 {
                        say(cx, Some(player), Some(n), &["No"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Oh that's a pity. You got my hopes up there"]).await?;
                        say(cx, Some(player), Some(n), &["Yeah, it is pity. Sorry"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Hang on a second. You can understand me"]).await?;
                        let choice2: i32 = multi(cx, player, Some(n), &["No I can't", "Yep clever aren't I"]).await?;
                        if choice2 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I don't know, the first person I can speak to in ages is a moron"],
                            )
                            .await?;
                        } else if choice2 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I'm impressed",
                                    "You must be very powerfull",
                                    "I don't suppose you can stop me being a ghost?",
                                ],
                            )
                            .await?;
                            let choice3: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Yes, Ok. Do you know why you're a ghost?", "No, you're scary"],
                            )
                            .await?;
                            //do not send over
                            if choice3 == 0 {
                                say(cx, Some(player), Some(n), &["Yes, Ok do you know why you're a ghost?"]).await?;
                                Box::pin(self.ghost_dialogue(cx, player, n, Ghost::WHY)).await?;
                            } else if choice3 == 1 {
                                say(cx, Some(player), Some(n), &["No, you're scary"]).await?;
                                Box::pin(self.ghost_dialogue(cx, player, n, Ghost::SCARY)).await?;
                            }
                        }
                    } else if choice == 2 {
                        say(cx, Some(player), Some(n), &["Wow, this amulet works"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh its your amulet that's doing it. I did wonder",
                                "I don't suppose you can help me? I don't like being a ghost",
                            ],
                        )
                        .await?;
                        let choice3: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Yes, Ok. Do you know why you're a ghost?", "No, you're scary"],
                        )
                        .await?;
                        //do not send over
                        if choice3 == 0 {
                            say(cx, Some(player), Some(n), &["Yes, Ok do you know why you're a ghost?"]).await?;
                            Box::pin(self.ghost_dialogue(cx, player, n, Ghost::WHY)).await?;
                        } else if choice3 == 1 {
                            say(cx, Some(player), Some(n), &["No, you're scary"]).await?;
                            Box::pin(self.ghost_dialogue(cx, player, n, Ghost::SCARY)).await?;
                        }
                    }
                }
                return Ok(());
            }
            match c_id {
                Ghost::DONTSPEAK => {
                    npcsay(cx, Some(player), Some(n), &["Woo woo?"]).await?;
                    say(cx, Some(player), Some(n), &["Nope still don't understand you"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Woooooooo"]).await?;
                    say(cx, Some(player), Some(n), &["Never mind"]).await?;
                }
                Ghost::GOODBYE => {
                    npcsay(cx, Some(player), Some(n), &["Wooo wooo"]).await?;
                }
                Ghost::NOTSURE => {
                    npcsay(cx, Some(player), Some(n), &["Wooo woo"]).await?;
                    say(cx, Some(player), Some(n), &["Well if you insist"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Wooooooooo"]).await?;
                    say(cx, Some(player), Some(n), &["Ah well, better be off now"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Woo"]).await?;
                    say(cx, Some(player), Some(n), &["Bye"]).await?;
                }
                Ghost::WHY => {
                    npcsay(cx, Some(player), Some(n), &["No, I just know I can't do anything much like this"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["I've been told a certain task may need to be completed", "So you can rest in peace"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I should think it is probably because ",
                            "a warlock has come along and stolen my skull",
                            "If you look inside my coffin there",
                            "you'll find my corpse without a head on it",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Do you know where this warlock might be now?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I think it was one of the warlocks who lives in the big tower",
                            "In the sea southwest from here",
                        ],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ok I will try and get the skull back for you, so you can rest in peace."],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ooh thank you. That would be such a great relief", "It is so dull being a ghost"],
                    )
                    .await?;
                    player.update_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST,
                        3,
                    )?;
                }
                Ghost::SCARY => {}
                _ => {}
            }
        }
        Ok(())
    }
}
impl QuestInterface for TheRestlessGhost {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("The restless ghost".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.the_restless_ghost.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_config(cx)?.influence_instead_qp(cx)? {
                player.message(cx, Some("You have completed the ghost quest"))?;
            } else {
                player.message(cx, Some("You have completed the restless ghost quest"))?;
            }
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.the_restless_ghost.get().reward(cx)?;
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
impl OpLocTrigger for TheRestlessGhost {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == TheRestlessGhost::GHOST_COFFIN_OPEN)
                || (obj.get_id(cx)? == TheRestlessGhost::GHOST_COFFIN_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_generic_object(
                        cx,
                        obj,
                        player,
                        TheRestlessGhost::GHOST_COFFIN_OPEN,
                        &["You open the coffin"],
                    )?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_generic_object(
                        cx,
                        obj,
                        player,
                        TheRestlessGhost::GHOST_COFFIN_CLOSED,
                        &["You close the coffin"],
                    )?;
                } else {
                    if (obj.get_x(cx)? == 975) && player.get_config(cx)?.death_island(cx)? {
                        player.message(cx, Some("There's a small pillow and a book inside"))?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("The book's title is \"Basics of Caring for Livestock\""))?;
                        return Ok(());
                    }
                    if (obj.get_x(cx)? == 116) && nn(&config(cx)?)?.mice_to_meet_you_event(cx)? {
                        player.message(cx, Some("There's a small pillow and a book inside"))?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("The book's title is \"Basics of Saving and Investing\""))?;
                        return Ok(());
                    }
                    if player.get_quest_stage_quest_interface(cx, self.rc())? > 0 {
                        player.message(cx, Some("There's a skeleton without a skull in here"))?;
                    } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        player.message(cx, Some("Theres a nice and complete skeleton in here!"))?;
                    } else {
                        player.message(cx, Some("You search the coffin and find some human remains"))?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == TheRestlessGhost::GHOST_COFFIN_OPEN)
            || (obj.get_id(cx)? == TheRestlessGhost::GHOST_COFFIN_CLOSED));
    }
}
impl TakeObjTrigger for TheRestlessGhost {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(i.get_id(cx)? == ItemId::QUEST_SKULL.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::QUEST_SKULL.id() {
                // spawn-place
                if (i.get_x(cx)? == 218) && (i.get_y(cx)? == 3521) {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? != 3
                    {
                        say(
                            cx,
                            Some(player),
                            None,
                            &["That skull is scary", "I've got no reason to take it", "I think I'll leave it alone"],
                        )
                        .await?;
                        return Ok(());
                    } else if !player.get_cache(cx)?.has_key(cx, Some("tried_grab_skull"))? {
                        player.get_cache(cx)?.store(cx, Some("tried_grab_skull"), true)?;
                        player.get_world(cx)?.unregister_item(cx, Some(i))?;
                        give(cx, Some(player), ItemId::QUEST_SKULL.id(), 1)?;
                        let mut skeleton: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::SKELETON_RESTLESS.id(), 10)?;
                        if skeleton.is_none() {
                            //spawn skeleton and give message
                            player.message(cx, Some("Out of nowhere a skeleton appears"))?;
                            skeleton = addnpc_world_i32_i32_i32(
                                cx,
                                player.get_world(cx)?,
                                NpcId::SKELETON_RESTLESS.id(),
                                216,
                                3520,
                            )?;
                            nn(&skeleton)?.set_should_respawn(cx, false)?;
                            nn(&skeleton)?.set_chasing(cx, Some(player))?;
                        } else {
                            nn(&skeleton)?.set_chasing(cx, Some(player))?;
                        }
                    } else {
                        // allow if player had at least one time tried grab skull
                        player.get_world(cx)?.unregister_item(cx, Some(i))?;
                        give(cx, Some(player), ItemId::QUEST_SKULL.id(), 1)?;
                    }
                } else {
                    say(
                        cx,
                        Some(player),
                        None,
                        &["That skull is scary", "I've got no reason to take it", "I think I'll leave it alone"],
                    )
                    .await?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for TheRestlessGhost {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GHOST_RESTLESS.id() {
                self.ghost_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GHOST_RESTLESS.id());
    }
}
impl UseLocTrigger for TheRestlessGhost {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == TheRestlessGhost::GHOST_COFFIN_OPEN)
                && (player.get_quest_stage_quest_interface(cx, self.rc())? == 3))
                && (item.get_catalog_id(cx)? == ItemId::QUEST_SKULL.id())
            {
                mes(cx, &["You put the skull in the coffin"])?;
                delay(cx, 3).await?;
                // The skull may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::QUEST_SKULL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                //on completion cache key no longer needed
                player.get_cache(cx)?.remove(cx, Some("tried_grab_skull"))?;
                let npc: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GHOST_RESTLESS.id(), 8)?;
                if npc.is_some() {
                    nn(&npc)?.remove(cx)?;
                }
                mes(cx, &["The ghost has vanished"])?;
                delay(cx, 3).await?;
                mes(cx, &["You think you hear a faint voice in the air"])?;
                delay(cx, 3).await?;
                mes(cx, &["Thank you"])?;
                delay(cx, 3).await?;
                player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST).await?;
                return Ok(());
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::QUEST_SKULL.id())
            && (obj.get_id(cx)? == TheRestlessGhost::GHOST_COFFIN_OPEN));
    }
}
pub struct Ghost {
    me: Weak<Ghost>,
}
impl Ghost {
    pub const DONTSPEAK: i32 = 0;
    pub const GOODBYE: i32 = 1;
    pub const NOTSURE: i32 = 2;
    pub const WHY: i32 = 3;
    pub const SCARY: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<Ghost>> {
        Ok(Rc::new_cyclic(|me| Ghost { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Ghost> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
