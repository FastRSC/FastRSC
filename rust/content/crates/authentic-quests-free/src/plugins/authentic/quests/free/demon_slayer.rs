// Translated from fastrsc/content/plugins/authentic/quests/free/DemonSlayer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct DemonSlayer {
    me: Weak<DemonSlayer>,
}
impl DemonSlayer {
    pub fn new(cx: &Cx) -> Result<Rc<DemonSlayer>> {
        Ok(Rc::new_cyclic(|me| DemonSlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DemonSlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn captain_rovin_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        let quest_stage: i32 = player.get_quest_stage_quest_interface(cx, self.rc())?;
        if c_id == (-1) {
            let choices: List<String> = List::new();
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["What are you doing up here?", "Only the palace guards are allowed up here"],
            )
            .await?;
            choices.add("I am one of the palace guards".to_string());
            choices.add("What about the king?".to_string());
            if quest_stage >= 2 {
                choices.add("Yes I know but this important".to_string());
            }
            if nn(&config(cx)?)?.want_custom_quests(cx)?
                && (get_max_level(cx, Some(player), skill::attack(cx)?.id(cx)?)? >= 99)
            {
                choices.add("Attack Skillcape".to_string());
            }
            let choice: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &choices.to_array().to_vec()).await?; // Do not send choice to client
            if choice == 0 {
                say(cx, Some(player), Some(n), &["I am one of the palace guard"]).await?;
                Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::PALACE)).await?;
            } else if choice == 1 {
                say(cx, Some(player), Some(n), &["What about the king?"]).await?;
                Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::KING)).await?;
            } else {
                if (choice != (-1))
                    && fastrsc_java::string::equals_ignore_case(&choices.get(choice)?, "Attack Skillcape")
                {
                    if nn(&config(cx)?)?.want_custom_sprites(cx)?
                        && (get_max_level(cx, Some(player), skill::attack(cx)?.id(cx)?)? >= 99)
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I see you too are a master of attack",
                                "You are worthy to wield the Attack Skillcape",
                                "The cost is 99,000 coins",
                            ],
                        )
                        .await?;
                        let choice2: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            true,
                            &["I'll buy one", "Not at the moment"],
                        )
                        .await?;
                        if choice2 == 0 {
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                                >= 99000
                            {
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                    > ((-1) as i64)
                                {
                                    give(cx, Some(player), ItemId::ATTACK_CAPE.id(), 1)?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Congratulations",
                                            "Wearing this cape in battle",
                                            "will increase to your accuracy",
                                        ],
                                    )
                                    .await?;
                                }
                            } else {
                                npcsay(cx, Some(player), Some(n), &["You don't have the money?", "Get lost"]).await?;
                            }
                        }
                    }
                } else if (choice != (-1))
                    && fastrsc_java::string::equals_ignore_case(&choices.get(choice)?, "Yes I know but this important")
                {
                    // An unanswered menu ends the dialogue, a deliberate deviation (design §2, U12).
                    if quest_stage > 1 {
                        say(cx, Some(player), Some(n), &["Yes, I know, but this is important"]).await?;
                        Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::IMPORTANT)).await?;
                    }
                }
            }
        }
        match c_id {
            CaptainRovin::PALACE => {
                npcsay(cx, Some(player), Some(n), &["No, you're not. I know all the palace guard"]).await?;
                let choice2: i32 =
                    multi(cx, player, Some(n), &["I'm a new recruit", "I've had extensive plastic surgery"]).await?;
                if choice2 == 0 {
                    Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::RECRUIT)).await?;
                } else if choice2 == 1 {
                    Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::SURGERY)).await?;
                }
            }
            CaptainRovin::SURGERY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "What sort of surgery is that?",
                        "Never heard of it",
                        "Besides, you look reasonably healthy",
                        "Why is this relevant anyway?",
                        "You still shouldn't be here",
                    ],
                )
                .await?;
            }
            CaptainRovin::KING => {
                say(cx, Some(player), Some(n), &["Surely you'd let him up here?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, yes, I suppose we'd let him up",
                        "He doesn't generally want to come up here",
                        "But if he did want to",
                        "He could come up",
                        "Anyway, you're not the king either",
                        "So get out of my sight",
                    ],
                )
                .await?;
            }
            CaptainRovin::IMPORTANT => {
                npcsay(cx, Some(player), Some(n), &["Ok, I'm listening", "Tell me what's so important"]).await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "There's a demon who wants to invade this city",
                        "Erm I forgot",
                        "The castle has just received it's ale delivery",
                    ],
                )
                .await?;
                if choice == 0 {
                    Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::DEMON_INVASION)).await?;
                } else if choice == 1 {
                    Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::I_FORGOT)).await?;
                } else if choice == 2 {
                    Box::pin(self.captain_rovin_dialogue(cx, player, n, CaptainRovin::DELIVERY)).await?;
                }
            }
            CaptainRovin::DEMON_INVASION => {
                npcsay(cx, Some(player), Some(n), &["Is it a powerful demon?"]).await?;
                say(cx, Some(player), Some(n), &["Yes, very"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well as good as the palace guards are",
                        "I don't think they're up to taking on a very powerful demon",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["No no, it's not them who's going to fight the demon", "It's me"])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["What all by yourself?"]).await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well I am going to use the powerful sword silverlight",
                        "Which I believe you have one of the keys for",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["Yes you're right", "Here you go"]).await?;
                // The key with the line, a deliberate deviation (design §2, U216).
                mes(cx, &["Captain Rovin hands you a key"])?;
                give(cx, Some(player), ItemId::SILVERLIGHT_KEY_2.id(), 1)?;
            }
            CaptainRovin::I_FORGOT => {
                npcsay(cx, Some(player), Some(n), &["Well it can't be that important then"]).await?;
                say(cx, Some(player), Some(n), &["How do you know?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Just go away"]).await?;
            }
            CaptainRovin::DELIVERY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Now that is important",
                        "However, I'm the wrong person to speak to about it",
                        "Go talk to the kitchen staff",
                    ],
                )
                .await?;
            }
            CaptainRovin::RECRUIT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I interview all the new recruits", "I'd know if you were one of them"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["That blows that story out of the window then"]).await?;
                npcsay(cx, Some(player), Some(n), &["Get out of my sight"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn traiborn_the_wiz_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                -1 | 0 | 1 => {
                    npcsay(cx, Some(player), Some(n), &["Ello young thingummywut"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Whats a thingummywut?", "Teach me to be a mighty and powerful wizard"],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::THINGWUT)).await?;
                        let choice2: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Err you just called me thingummywut", "Tell me what they look like and I'll mash 'em"],
                        )
                        .await?;
                        if choice2 == 0 {
                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::CALLEDME)).await?;
                            let choice3: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Err I'd better be off really", "They're right, you are mad"],
                            )
                            .await?;
                            if choice3 == 0 {
                                Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::BEOFF)).await?;
                            } else if choice3 == 1 {
                                Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::MAD)).await?;
                            }
                        } else if choice2 == 1 {
                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::MASHEM)).await?;
                        }
                    } else if choice == 1 {
                        Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::TEACHME)).await?;
                    }
                }
                //stage of not having obtained silverlight and having obtained it
                3 | 4 => {
                    //key obtained, present in inventory
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_1.id())? {
                        npcsay(cx, Some(player), Some(n), &["Ello young thingummywut"]).await?;
                        let choice3: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Whats a thingummywut?", "Teach me to be a mighty and powerful wizard"],
                        )
                        .await?;
                        if choice3 == 0 {
                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::THINGWUT)).await?;
                        } else if choice3 == 1 {
                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::TEACHME)).await?;
                        }
                    } else {
                        //cache of bone task done
                        if player.get_cache(cx)?.has_key(cx, Some("done_bone_task"))? {
                            say(cx, Some(player), Some(n), &["I've lost the key you gave me"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Yes I know",
                                    "It was returned to me",
                                    "If you want it back",
                                    "you're going to have to collect another 25 sets of bones",
                                ],
                            )
                            .await?;
                            //player needs to redo bone task
                            player.get_cache(cx)?.remove(cx, Some("done_bone_task"))?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["How are you doing finding bones?"]).await?;
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BONES.id())?
                                <= 0
                            {
                                say(cx, Some(player), Some(n), &["I haven't got any at the moment"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Never mind. Keep working on it"]).await?;
                                return Ok(());
                            }
                            say(cx, Some(player), Some(n), &["I have some bones"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Give 'em here then"]).await?;
                            let mut bone_count: i32 = 0;
                            if !player.get_cache(cx)?.has_key(cx, Some("traiborn_bones"))? {
                                player.get_cache(cx)?.set(cx, "traiborn_bones", bone_count)?;
                            } else {
                                bone_count = player.get_cache(cx)?.get_int(cx, "traiborn_bones")?;
                            }
                            // Each bone's line, then 4 ticks, then the bone, a deliberate deviation (design §2, U216). A bone gone by the
                            // end of the wait ends the hand-in uncounted; each bone taken is counted in its tick.
                            while player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .count_id_i32(cx, ItemId::BONES.id())?
                                > 0
                            {
                                player.message(cx, Some("You give Traiborn a set of bones"))?;
                                delay(cx, 4).await?;
                                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BONES.id())?))?
                                    == ((-1) as i64)
                                {
                                    break;
                                }
                                bone_count += 1;
                                player.get_cache(cx)?.set(cx, "traiborn_bones", bone_count)?;
                                if bone_count >= 25 {
                                    break;
                                }
                            }
                            player.get_cache(cx)?.set(cx, "traiborn_bones", bone_count)?;
                            if bone_count >= 25 {
                                npcsay(cx, Some(player), Some(n), &["Hurrah! That's all 25 sets of bones"]).await?;
                                mes(cx, &["Traiborn places the bones in a circle on the floor"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Traiborn waves his arms about"])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Wings of dark and colour too", "Spreading in the morning dew"],
                                )
                                .await?;
                                mes(cx, &["The wizard waves his arms some more"])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Locked away I have a key", "Return it now unto me"],
                                )
                                .await?;
                                mes(cx, &["Traiborn smiles"])?;
                                delay(cx, 3).await?;
                                // The key with the line and the wait after it, a deliberate deviation (design §2, U216).
                                mes(cx, &["Traiborn hands you a key"])?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .add(cx, Some(Item::new_i32_i32(cx, ItemId::SILVERLIGHT_KEY_1.id(), 1)?))?;
                                player.get_cache(cx)?.store(cx, Some("done_bone_task"), true)?;
                                delay(cx, 3).await?;
                                say(cx, Some(player), Some(n), &["Thank you very much"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Not a problem for a friend of sir what's-his-face"],
                                )
                                .await?;
                                player.get_cache(cx)?.remove(cx, Some("traiborn_bones"))?;
                            } else {
                                say(cx, Some(player), Some(n), &["That's all of them"]).await?;
                                npcsay(cx, Some(player), Some(n), &["I still need more"]).await?;
                                say(cx, Some(player), Some(n), &["Ok, I'll look for some more"]).await?;
                            }
                        }
                    }
                }
                2 => {
                    npcsay(cx, Some(player), Some(n), &["Ello young thingummywut"]).await?;
                    let mut choice4: i32 = 0;
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_1.id())? {
                        choice4 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Whats a thingummywut?",
                                "Teach me to be a mighty and powerful wizard",
                                "I need to get a key given to you by Sir Prysin",
                            ],
                        )
                        .await?;
                    } else {
                        choice4 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Whats a thingummywut?", "Teach me to be a mighty and powerful wizard"],
                        )
                        .await?;
                    }
                    if choice4 == 0 {
                        Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::THINGWUT)).await?;
                    } else if choice4 == 1 {
                        Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::TEACHME)).await?;
                    } else if choice4 == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Sir Prysin?  Who's that?", "What would I want his key for?"],
                        )
                        .await?;
                        let choice5: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "He told me you were looking after it for him",
                                "He's one of the king's knights",
                                "Well, have you got any keys knocking around?",
                            ],
                        )
                        .await?;
                        if choice5 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "That wasn't very clever of him",
                                    "I'd lose my head if it wasn't screwed on properly",
                                    "Go tell him to find someone else",
                                    "to look after his valuables in future",
                                ],
                            )
                            .await?;
                            let choice6: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Ok, I'll go and tell him that", "Well, have you got any keys knocking around?"],
                            )
                            .await?;
                            if choice6 == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Oh that's great", "If it wouldn't be too much trouble"],
                                )
                                .await?;
                                let choice7: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Err I'd better be off really", "Well, have you got any keys knocking around?"],
                                )
                                .await?;
                                if choice7 == 0 {
                                    Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::BEOFF)).await?;
                                } else if choice7 == 1 {
                                    Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING)).await?;
                                }
                            } else if choice6 == 1 {
                                Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING)).await?;
                            }
                        } else if choice5 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Say, I remember a knight with a key",
                                    "He had nice shoes",
                                    "and didn't like my homemade spinach rolls",
                                    "Would you like a spinach roll?",
                                ],
                            )
                            .await?;
                            let choice8: i32 =
                                multi(cx, player, Some(n), &["Yes Please", "Just tell me if you have the key"]).await?;
                            if choice8 == 0 {
                                // Both lines and the roll in one tick, a deliberate deviation (design §2, U216).
                                mes(cx, &["Traiborn digs around in the pockets of his robes"])?;
                                mes(cx, &["Traiborn hands you a spinach roll"])?;
                                give(cx, Some(player), ItemId::SPINACH_ROLL.id(), 1)?;
                                say(cx, Some(player), Some(n), &["Thank you very much"]).await?;
                                let choice9: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Err I'd better be off really", "Well, have you got any keys knocking around?"],
                                )
                                .await?;
                                if choice9 == 0 {
                                    Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::BEOFF)).await?;
                                } else if choice9 == 1 {
                                    Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING)).await?;
                                }
                            } else if choice8 == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "The key?",
                                        "The key to what?",
                                        "There's more than one key in the world, don't you know?",
                                        "Would be a bit odd if there was only one",
                                    ],
                                )
                                .await?;
                                let choice9a: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["It's the key to get a sword called Silverlight", "You've lost it, haven't you?"],
                                )
                                .await?;
                                //do not send over
                                if choice9a == 0 {
                                    say(cx, Some(player), Some(n), &["Its the key to get a sword called Silverlight"])
                                        .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Silverlight? Never heard of that",
                                            "Sounds a good name for a ship",
                                            "Are you sure it's not the name of a ship, rather than a sword?",
                                        ],
                                    )
                                    .await?;
                                    let choice9b: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["Yeah, pretty sure", "Well, have you got any keys knocking around?"],
                                    )
                                    .await?;
                                    if choice9b == 0 {
                                        npcsay(cx, Some(player), Some(n), &["That's a pity", "Waste of a name"])
                                            .await?;
                                        let opts: i32 = multi(
                                            cx,
                                            player,
                                            Some(n),
                                            &[
                                                "Err I'd better be off really",
                                                "Well, have you got any keys knocking around?",
                                            ],
                                        )
                                        .await?;
                                        if opts == 0 {
                                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::BEOFF))
                                                .await?;
                                        } else if opts == 1 {
                                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING))
                                                .await?;
                                        }
                                    } else if choice9b == 1 {
                                        Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING))
                                            .await?;
                                    }
                                } else if choice9a == 1 {
                                    say(cx, Some(player), Some(n), &["You've lost it, haven't you?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Me?  Lose things?", "Thats a nasty accusation"],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["Well, have you got any keys knocking around?"])
                                        .await?;
                                    Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING)).await?;
                                }
                            }
                        } else if choice5 == 2 {
                            Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::KNOCKING)).await?;
                        }
                    }
                }
                _ => {}
            }
        }
        match c_id {
            Traiborn::TEACHME => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Wizard, Eh?",
                        "You don't want any truck with that sort",
                        "They're not to be trusted",
                        "That's what I've heard anyways",
                    ],
                )
                .await?;
                let mut choice4: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["So aren't you a wizard?", "Oh I'd better stop talking to you then"],
                )
                .await?;
                // Don't send to client
                if choice4 == 0 {
                    say(cx, Some(player), Some(n), &["So aren't you a wizard"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "How dare you?",
                            "Of course I'm a wizard",
                            "Now don't be so cheeky or I'll turn you into a frog",
                        ],
                    )
                    .await?;
                } else if choice4 == 1 {
                    say(cx, Some(player), Some(n), &["Oh I'd better stop talking to you then"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Cheerio then", "Was nice chatting to you"]).await?;
                }
            }
            Traiborn::THINGWUT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "A thingummywut?",
                        "Where? , Where?",
                        "Those pesky thingummywuts",
                        "They get everywhere",
                        "They leave a terrible mess too",
                    ],
                )
                .await?;
            }
            Traiborn::CALLEDME => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You're a thingummywut?",
                        "I've never seen one up close before",
                        "They said I was mad",
                        "Now you are my proof",
                        "There ARE thingummywuts in this tower",
                        "Now where can I find a cage big enough to keep you?",
                    ],
                )
                .await?;
            }
            Traiborn::MASHEM => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Don't be ridiculous",
                        "No-one has ever seen one",
                        "They're invisible",
                        "Or a myth",
                        "Or a figment of my imagination",
                        "Can't remember which right now",
                    ],
                )
                .await?;
            }
            Traiborn::BEOFF => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Oh ok have a good time", "and watch out for sheep!", "They're more cunning than they look"],
                )
                .await?;
            }
            Traiborn::MAD => {
                npcsay(cx, Some(player), Some(n), &["That's a pity", "I thought maybe they were winding me up"])
                    .await?;
            }
            Traiborn::KNOCKING => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Now you come to mention it - yes I do have a key",
                        "Its in my special closet of valuable stuff",
                        "Now how do I get into that?",
                    ],
                )
                .await?;
                mes(cx, &["The wizard scratches his head"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I sealed it using one of my magic rituals",
                        "so it would make sense that another ritual",
                        "Would open it again",
                    ],
                )
                .await?;
                mes(cx, &["The wizard beams"])?;
                delay(cx, 3).await?;
                say(cx, Some(player), Some(n), &["So do you know what ritual to use?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Let me think a second"]).await?;
                delay(cx, 2).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes a simple drazier style ritual should suffice",
                        "Hmm",
                        "Main problem with that is I'll need 25 sets of bones",
                        "Now where am I going to get hold of something like that",
                    ],
                )
                .await?;
                let choices: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Hmm, that's too bad. I really need that key", "I'll get the bones for you"],
                )
                .await?;
                if choices == 0 {
                    say(cx, Some(player), Some(n), &["Hmm, thats too bad. I really need that key"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Ah well sorry I couldn't be any more help"]).await?;
                } else if choices == 1 {
                    say(cx, Some(player), Some(n), &["I'll get the bones for you"]).await?;
                    Box::pin(self.traiborn_the_wiz_dialogue(cx, player, n, Traiborn::BONES)).await?;
                }
            }
            Traiborn::BONES => {
                npcsay(cx, Some(player), Some(n), &["Ooh that would very good of you"]).await?;
                say(cx, Some(player), Some(n), &["Ok I'll speak to you when I've got some bones"]).await?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn sir_prysin_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            let quest_stage: i32 = player.get_quest_stage_quest_interface(cx, self.rc())?;
            let mut choice: i32 = 0;
            match quest_stage {
                0 | 1 => {
                    npcsay(cx, Some(player), Some(n), &["Hello, who are you"]).await?;
                    let mut choices: Arr<Option<String>> = arr![
                        Some("I am a mighty adventurer. Who are you?".to_string()),
                        Some("I'm not sure, I was hoping you could tell me".to_string()),
                    ];
                    if quest_stage > 0 {
                        choices = arr![
                            Some("I am a mighty adventurer. Who are you?".to_string()),
                            Some("I'm not sure, I was hoping you could tell me".to_string()),
                            Some("Gypsy Aris said I should come and talk to you".to_string()),
                        ];
                    }
                    choice = multi_player_npc_bool_strs(cx, player, Some(n), false, &choices.to_vec()).await?; //do not send over
                    if choice == 0 {
                        say(cx, Some(player), Some(n), &["I am a mighty adventurer. Who are you?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I am Sir Prysin", "A bold and famous knight of the realm"],
                        )
                        .await?;
                    } else if choice == 1 {
                        say(cx, Some(player), Some(n), &["I'm not sure. I was hoping you could tell me"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Well I've never met you before"]).await?;
                    } else if (choice == 2) && (quest_stage > 0) {
                        say(cx, Some(player), Some(n), &["Gypsy Aris said I should come and talk to you"]).await?;
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::GYPSY)).await?;
                    }
                }
                2 | 3 | 4 => {
                    //if silverlight is lost, player needs to regain keys
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT.id())? {
                        npcsay(cx, Some(player), Some(n), &["So how are you doing with getting the keys?"]).await?;
                        if (player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_2.id())?
                            && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_1.id())?)
                            && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_3.id())?
                        {
                            say(cx, Some(player), Some(n), &["I've got them all"]).await?;
                            Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::GOT_THEM)).await?;
                            return Ok(());
                        } else if ((!player
                            .get_carried_items(cx)?
                            .has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_2.id())?)
                            && (!player
                                .get_carried_items(cx)?
                                .has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_1.id())?))
                            && (!player
                                .get_carried_items(cx)?
                                .has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_3.id())?)
                        {
                            say(cx, Some(player), Some(n), &["I've not found any of them yet"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["I've made a start"]).await?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_2.id())? {
                            say(cx, Some(player), Some(n), &["I've got the key off Wizard Traiborn"]).await?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_1.id())? {
                            say(cx, Some(player), Some(n), &["I've got the key off Captain Rovin"]).await?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT_KEY_3.id())? {
                            say(cx, Some(player), Some(n), &["I've got the key You dropped down the drain"]).await?;
                        }
                        choice = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Can you remind me where all the keys were again?", "I'm still looking"],
                        )
                        .await?;
                        if choice == 0 {
                            say(cx, Some(player), Some(n), &["Can you remind me where all the keys were again"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I kept one of the keys",
                                    "I gave the other two",
                                    "To other people for safe keeping",
                                    "One I gave to Rovin",
                                    "who is captain of the palace guard",
                                    "I gave the other to the wizard Traiborn",
                                ],
                            )
                            .await?;
                            choice = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Can you give me your key?",
                                    "Where can I find Captain Rovin?",
                                    "Where does the wizard live?",
                                ],
                            )
                            .await?;
                            if choice == 0 {
                                Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::YOUR_KEY)).await?;
                            } else if choice == 1 {
                                Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::ROVIN)).await?;
                            } else if choice == 2 {
                                Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::WIZARD)).await?;
                            }
                        } else if choice == 1 {
                            say(cx, Some(player), Some(n), &["I'm still looking"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Ok, tell me when you've got them all"]).await?;
                        }
                    } else {
                        npcsay(cx, Some(player), Some(n), &["You sorted that demon yet?"]).await?;
                        say(cx, Some(player), Some(n), &["No, not yet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well get on with it", "He'll be pretty powerful when he gets to full strength"],
                        )
                        .await?;
                    }
                }
                -1 => {
                    npcsay(cx, Some(player), Some(n), &["Hello. I've heard you stopped the demon well done"]).await?;
                    say(cx, Some(player), Some(n), &["Yes, that's right"]).await?;
                    npcsay(cx, Some(player), Some(n), &["A good job well done then"]).await?;
                    say(cx, Some(player), Some(n), &["Thank you"]).await?;
                }
                _ => {}
            }
        }
        let mut choice: i32;
        'sw5: {
            match c_id {
                SirPrysin::GOT_THEM => {
                    npcsay(cx, Some(player), Some(n), &["Excellent. Now I can give you Silverlight"]).await?;
                    // 5 ticks after each line, then Silverlight given and the keys taken in one tick,
                    // a deliberate deviation (design §2, U216).
                    mes(cx, &["You give all three keys to Sir Prysin"])?;
                    delay(cx, 5).await?;
                    mes(cx, &["Sir Prysin unlocks a long thin box"])?;
                    delay(cx, 5).await?;
                    mes(cx, &["Prysin hands you an impressive looking sword"])?;
                    // The keys may be gone by the end of the waits, a deliberate deviation (design §2, U179).
                    if ((!ifheld(cx, player, ItemId::SILVERLIGHT_KEY_1.id(), 1)?)
                        || (!ifheld(cx, player, ItemId::SILVERLIGHT_KEY_2.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::SILVERLIGHT_KEY_3.id(), 1)?)
                    {
                        return Ok(());
                    }
                    give(cx, Some(player), ItemId::SILVERLIGHT.id(), 1)?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::SILVERLIGHT_KEY_1.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::SILVERLIGHT_KEY_2.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::SILVERLIGHT_KEY_3.id())?))?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                }
                SirPrysin::GYPSY => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Gypsy Aris?  Is she still alive?",
                            "I remember her from when I was pretty young",
                            "Well what do you need to talk to me about?",
                        ],
                    )
                    .await?;
                    choice =
                        multi(cx, player, Some(n), &["I need to find Silverlight", "Yes, she is still alive"]).await?;
                    if choice == 0 {
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I would have thought she would have died by now",
                                "She was pretty old, when I was a lad",
                                "Anyway, what can I do for you?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I need to find Silverlight"]).await?;
                    } else {
                        break 'sw5;
                    }
                    Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::SILVERLIGHT)).await?;
                }
                SirPrysin::SILVERLIGHT => {
                    npcsay(cx, Some(player), Some(n), &["What do you need to find that for?"]).await?;
                    say(cx, Some(player), Some(n), &["I need it to fight Delrith"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Delrith?", "I thought the world was rid of him"]).await?;
                    choice = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Well, the gypsy's crystal ball seems to think otherwise",
                            "He's back and unfortunatly I've got to deal with him",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["Well if the ball says so, I'd better help you"]).await?;
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You don't look up to much",
                                "I suppose Silverlight may be good enough to carry you through though",
                            ],
                        )
                        .await?;
                    } else {
                        break 'sw5;
                    }
                    npcsay(cx, Some(player), Some(n), &["The problem is getting silverlight"]).await?;
                    say(cx, Some(player), Some(n), &["You mean you don't have it?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Oh I do have it",
                            "But it is so powerful",
                            "That I have put it in a special box",
                            "Which needs three different keys to open it",
                            "That way, it won't fall into the wrong hands",
                        ],
                    )
                    .await?;
                    choice = multi(cx, player, Some(n), &["So give me the keys", "And why is this a problem?"]).await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["Um", "Well, It's not so easy"]).await?;
                    } else if choice == 1 {
                    } else {
                        break 'sw5;
                    }
                    Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::PROBLEM)).await?;
                }
                SirPrysin::PROBLEM => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I kept one of the keys",
                            "I gave the other two",
                            "To other people for safe keeping",
                            "One I gave to Rovin",
                            "who is captain of the palace guard",
                            "I gave the other to the wizard Traiborn",
                        ],
                    )
                    .await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    let problem_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Can you give me your key?",
                            "Where can I find Captain Rovin?",
                            "Where does the wizard live?",
                        ],
                    )
                    .await?;
                    if problem_menu == 0 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::YOUR_KEY)).await?;
                    } else if problem_menu == 1 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::ROVIN)).await?;
                    } else if problem_menu == 2 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::WIZARD)).await?;
                    }
                }
                SirPrysin::YOUR_KEY => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Um",
                            "Ah",
                            "Well there's a problem there as well",
                            "I managed to drop the key in the drain",
                            "Just outside the palace kitchen",
                            "It is just inside and I can't reach it",
                        ],
                    )
                    .await?;
                    let your_key: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "So what does the drain lead to?",
                            "Where can I find Captain Rovin?",
                            "Where does the wizard live?",
                        ],
                    )
                    .await?;
                    //do not send over
                    if your_key == 0 {
                        say(cx, Some(player), Some(n), &["So what does the drain connect to?"]).await?;
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::DRAIN)).await?;
                    } else if your_key == 1 {
                        say(cx, Some(player), Some(n), &["Where can I find Captain Rovin?"]).await?;
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::ROVIN)).await?;
                    } else if your_key == 2 {
                        say(cx, Some(player), Some(n), &["Where does the wizard live?"]).await?;
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::WIZARD)).await?;
                    }
                }
                SirPrysin::DRAIN => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "It is the drain",
                            "For the drainpipe running from the sink in the kitchen",
                            "Down to the palace sewers",
                        ],
                    )
                    .await?;
                    let drain_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Where can I find Captain Rovin?",
                            "Where does the wizard live?",
                            "Well I'd better go key hunting",
                        ],
                    )
                    .await?;
                    if drain_menu == 0 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::ROVIN)).await?;
                    } else if drain_menu == 1 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::WIZARD)).await?;
                    } else if drain_menu == 2 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::STAGE2)).await?;
                    }
                }
                SirPrysin::STAGE2 => {
                    npcsay(cx, Some(player), Some(n), &["Ok goodbye"]).await?;
                }
                SirPrysin::ROVIN => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Captain Rovin lives at the top of the guards quarters",
                            "in the northwest wing of this palace",
                        ],
                    )
                    .await?;
                    let rovin_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Can you give me your key", "Where does the wizard live?", "Well I'd better go key hunting"],
                    )
                    .await?;
                    if rovin_menu == 0 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::YOUR_KEY)).await?;
                    } else if rovin_menu == 1 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::WIZARD)).await?;
                    } else if rovin_menu == 2 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::STAGE2)).await?;
                    }
                }
                SirPrysin::WIZARD => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Wizard Traiborn?",
                            "He is one of the wizards who lives in the tower",
                            "On the little island just off the south coast",
                            "I believe his quarters are on the first floor of the tower",
                        ],
                    )
                    .await?;
                    let wizard_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Can you give me your key?",
                            "Where can I find Captain Rovin?",
                            "Well I'd better go key hunting",
                        ],
                    )
                    .await?;
                    if wizard_menu == 0 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::YOUR_KEY)).await?;
                    } else if wizard_menu == 1 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::ROVIN)).await?;
                    } else if wizard_menu == 2 {
                        Box::pin(self.sir_prysin_dialogue(cx, player, n, SirPrysin::STAGE2)).await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn gypsy_dialogue(&self, cx: &Cx, player: Player, n: Npc, conversation_id: i32) -> Result<()> {
        if conversation_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::INTRO)).await?;
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["Greetings how goes thy quest?"]).await?;
                    say(cx, Some(player), Some(n), &["I'm still working on it"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Well if you need any advice I'm always here young one"])
                        .await?;
                    let mut choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "What is the magical incantation?",
                            "Where can I find Silverlight?",
                            "Well I'd better press on with it",
                            "Stop calling me that",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::INCANTATION)).await?;
                    } else if choice == 1 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::SILVERLIGHT)).await?;
                    } else if choice == 2 {
                        npcsay(cx, Some(player), Some(n), &["See you anon"]).await?;
                    } else if choice == 4 {
                        npcsay(cx, Some(player), Some(n), &["In the scheme of things you are very young"]).await?;
                        let choice2: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Ok but how old are you", "Oh if its in the scheme of things that's ok"],
                        )
                        .await?;
                        if choice2 == 0 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::HOW_OLD_TWO)).await?;
                        } else if choice2 == 1 {
                            npcsay(cx, Some(player), Some(n), &["You show wisdom for one so young"]).await?;
                        }
                    }
                }
                2 | 3 | 4 => {
                    npcsay(cx, Some(player), Some(n), &["How goes the quest?"]).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::SILVERLIGHT.id())? {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I found Sir Prysin. Unfortunately, I haven't got the sword yet"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["He's made it complicated for me!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Ok, hurry, we haven't much time"]).await?;
                    } else {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I have the sword, now. I just need to kill the demon I think"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Yep, that's right"]).await?;
                    }
                }
                -1 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Greetings young one", "You're a hero now", "That was a good bit of demonslaying"],
                    )
                    .await?;
                    let choice3: i32 =
                        multi(cx, player, Some(n), &["How do you know I killed it?", "Thanks", "Stop calling me that"])
                            .await?;
                    if choice3 == 0 {
                        npcsay(cx, Some(player), Some(n), &["You forget", "I'm good at knowing these things"]).await?;
                    } else if choice3 == 2 {
                        npcsay(cx, Some(player), Some(n), &["In the scheme of things you are very young"]).await?;
                        let choice2: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Ok but how old are you", "Oh if its in the scheme of things that's ok"],
                        )
                        .await?;
                        //do not send over
                        if choice2 == 0 {
                            say(cx, Some(player), Some(n), &["Ok but how old are you?"]).await?;
                            // goes to count the number of legs ...
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::HOW_OLD_TWO)).await?;
                        } else if choice2 == 1 {
                            say(cx, Some(player), Some(n), &["Oh if its in the scheme of things that's ok"]).await?;
                            npcsay(cx, Some(player), Some(n), &["You show wisdom for one so young"]).await?;
                        }
                    }
                }
                _ => {}
            }
        }
        let mut choice: i32;
        'sw7: {
            match conversation_id {
                GypsyConversation::INTRO => {
                    // Intro
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Hello, young one", "Cross my palm with silver and the future will be revealed to you"],
                    )
                    .await?;
                    let introduce_menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Ok, here you go", "Who are you calling young one?!", "No, I don't believe in that stuff"],
                    )
                    .await?;
                    if introduce_menu == 0 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::QUEST_START)).await?;
                    } else if introduce_menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You have been on this world",
                                "A relatively short time",
                                "At least compared to me",
                                "So do you want your fortune told or not?",
                            ],
                        )
                        .await?;
                        let mut choice: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Yes please", "No, I don't believe in that stuff", "Ooh how old are you then?"],
                        )
                        .await?;
                        if choice == 0 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::YES_PLEASE)).await?;
                        } else if choice == 1 {
                            npcsay(cx, Some(player), Some(n), &["Ok suit yourself"]).await?;
                        } else if choice == 2 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::HOW_OLD)).await?;
                        }
                    } else if introduce_menu == 2 {
                        npcsay(cx, Some(player), Some(n), &["Ok suit yourself"]).await?;
                    }
                }
                GypsyConversation::HOW_OLD => {
                    npcsay(cx, Some(player), Some(n), &["Older than you imagine"]).await?;
                    choice = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "Believe me, I have a good imagination",
                            "How do you know how old I think you are?",
                            "Oh pretty old then",
                        ],
                    )
                    .await?;
                    //do not send over
                    if choice == 0 {
                        // Believe me, I have a good imagination
                        say(cx, Some(player), Some(n), &["Believe me, I have a good imagination"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["You seem like just the sort of person", "Who would want their fortune told then"],
                        )
                        .await?;
                        choice =
                            multi(cx, player, Some(n), &["No, I don't believe in that stuff", "Yes please"]).await?;
                        if choice == 0 {
                            // No I don't believe in that stuff
                            npcsay(cx, Some(player), Some(n), &["Ok suit yourself"]).await?;
                        } else if choice == 1 {
                            // Yes please
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::YES_PLEASE)).await?;
                        }
                    } else if choice == 1 {
                        // How do you know how old I think you are?
                        say(cx, Some(player), Some(n), &["How do you know how old I think you are"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I have the power to know", "Just as I have the power to foresee the future"],
                        )
                        .await?;
                        choice = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Ok what am I thinking now?", "Ok but how old are you?", "Go on then, what's my future?"],
                        )
                        .await?;
                        //do not send over
                        if choice == 0 {
                            say(cx, Some(player), Some(n), &["Ok what am I thinking now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You are thinking that I'll never guess what you are thinking"],
                            )
                            .await?;
                        } else if choice == 1 {
                            say(cx, Some(player), Some(n), &["Ok but how old are you?"]).await?;
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::HOW_OLD_TWO)).await?;
                        } else if choice == 2 {
                            say(cx, Some(player), Some(n), &["Go on then what's my future"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Cross my palm with silver and I'll tell you"]).await?;
                            let crosspalm: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Ok here you go", "Oh you want me to pay. No thanks"],
                            )
                            .await?;
                            //do not send over
                            if crosspalm == 0 {
                                say(cx, Some(player), Some(n), &["Ok, here you go"]).await?;
                                Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::QUEST_START)).await?;
                            } else if crosspalm == 1 {
                                say(cx, Some(player), Some(n), &["Oh you want me to pay. No thanks"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Go away then"]).await?;
                            }
                        }
                    } else if choice == 2 {
                        // Oh pretty old then
                        say(cx, Some(player), Some(n), &["Oh pretty old then"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Yes I'm old", "Don't rub it in"]).await?;
                    }
                }
                GypsyConversation::HOW_OLD_TWO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Count the number of legs of the chairs in the blue moon inn",
                            "And multiply that number by seven",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Errr yeah whatever"]).await?;
                }
                GypsyConversation::YES_PLEASE => {
                    npcsay(cx, Some(player), Some(n), &["Cross my palm with silver then"]).await?;
                    let crosspalm: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Ok here you go", "Oh you want me to pay. No thanks"],
                    )
                    .await?;
                    //do not send over
                    if crosspalm == 0 {
                        say(cx, Some(player), Some(n), &["Ok, here you go"]).await?;
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::QUEST_START)).await?;
                    } else if crosspalm == 1 {
                        say(cx, Some(player), Some(n), &["Oh you want me to pay. No thanks"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Go away then"]).await?;
                    }
                }
                GypsyConversation::QUEST_START => {
                    // Quest Start
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::COINS.id())? {
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COINS.id())?))?;
                    } else {
                        say(cx, Some(player), Some(n), &["Oh dear. I don't have any money"]).await?;
                        break 'sw7;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Come closer",
                            "And listen carefully to what the future holds for you",
                            "As I peer into the swirling mists of the crystal ball",
                            "I can see images forming",
                            "I can see you",
                            "You are holding a very impressive looking sword",
                            "I'm sure I recognise that sword",
                            "There is a big dark shadow appearing now",
                            "Aaargh",
                        ],
                    )
                    .await?;
                    let aargh: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Very interesting what does the Aaargh bit mean?", "Are you alright?", "Aaargh?"],
                    )
                    .await?;
                    if aargh > (-1) {
                        npcsay(cx, Some(player), Some(n), &["Aaargh its Delrith", "Delrith is coming"]).await?;
                        choice = multi(cx, player, Some(n), &["Who's Delrith?", "Get a grip!"]).await?;
                        if choice == 0 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::WHO_IS_DELRITH)).await?;
                        } else if choice == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Sorry. I didn't expect to see Delrith",
                                    "I had to break away quickly in case he detected me",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Who's Delrith?"]).await?;
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::WHO_IS_DELRITH)).await?;
                        }
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                    }
                }
                GypsyConversation::WHO_IS_DELRITH => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Delrith",
                            "Delrtih is a powerfull demon",
                            "Oh I really hope he didn't see me",
                            "Looking at him through my crystal ball",
                            "He tried to destroy this city 150 years ago",
                            "He was stopped just in time, by the great hero Wally",
                            "Wally managed to trap the demon",
                            "In the stone circle just south of this city",
                            "Using his magic sword silverlight",
                            "Ye Gods",
                            "Silverlight was the sword you were holding in the ball vision",
                            "You are the one destined to try and stop the demon this time",
                        ],
                    )
                    .await?;
                    choice = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "How am I meant to fight a demon who can destroy cities?",
                            "Ok where is he? I'll kill him for you",
                            "Wally doesn't sound like a very heroic name",
                        ],
                    )
                    .await?;
                    //do not send over
                    if choice == 0 {
                        say(cx, Some(player), Some(n), &["How am I meant to fight a demon who can destroy cities"])
                            .await?;
                        npcsay(cx, Some(player), Some(n), &["I admit it won't be easy"]).await?;
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::DEFEATING_DELRITH)).await?;
                    } else if choice == 1 {
                        say(cx, Some(player), Some(n), &["Ok where is he? I'll kill him for you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well you can't just go and fight", "He can't be harmed by ordinary weapons"],
                        )
                        .await?;
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::DEFEATING_DELRITH)).await?;
                    } else if choice == 2 {
                        say(cx, Some(player), Some(n), &["Wally doesn't sound a very heroic name"]).await?;
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::WALLY)).await?;
                    }
                }
                GypsyConversation::DEFEATING_DELRITH => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Wally managed to arrive at the stone circle",
                            "Just as Delrith was summoned by a cult of chaos druids",
                            "By reciting the correct magical incantation",
                            "and thrusting Silverlight into Delrith, while he was newly summoned",
                            "Wally was able to imprison Delrith",
                            "in the stone block in the centre of the circle",
                            "Delrith will come forth from the stone circle again",
                            "I would imagine an evil sorcerer is already starting on the rituals",
                            "To summon Delrith as we speak",
                        ],
                    )
                    .await?;
                    Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::INCANTATION_SILVERLIGHT_MENU))
                        .await?;
                }
                GypsyConversation::INCANTATION => {
                    npcsay(cx, Some(player), Some(n), &["Oh yes let me think a second"]).await?;
                    mes(cx, &["The gypsy is thinking"])?;
                    // 15 ticks of thought, a deliberate deviation (design §2, U216).
                    delay(cx, 15).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Alright I've got it now I think",
                            "It goes",
                            "Carlem",
                            "Aber",
                            "Camerinthum",
                            "Purchai",
                            "Gabindo",
                            "Have you got that?",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I think so, yes"]).await?;
                    choice = multi(
                        cx,
                        player,
                        Some(n),
                        &["Ok thanks. I'll do my best to stop the Demon", "Where can I find Silverlight?"],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::ILL_DO_MY_BEST)).await?;
                    } else if choice == 1 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::SILVERLIGHT)).await?;
                    }
                }
                GypsyConversation::INCANTATION_SILVERLIGHT_MENU => {
                    choice = multi(
                        cx,
                        player,
                        Some(n),
                        &["What is the magical incantation?", "Where can I find Silverlight?"],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["Oh yes let me think a second"]).await?;
                        mes(cx, &["The gypsy is thinking"])?;
                        // 15 ticks of thought, a deliberate deviation (design §2, U216).
                        delay(cx, 15).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Alright I've got it now I think",
                                "It goes",
                                "Carlem",
                                "Aber",
                                "Camerinthum",
                                "Purchai",
                                "Gabindo",
                                "Have you got that?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I think so, yes"]).await?;
                        choice = multi(
                            cx,
                            player,
                            Some(n),
                            &["Ok thanks. I'll do my best to stop the Demon", "Where can I find Silverlight?"],
                        )
                        .await?;
                        if choice == 0 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::ILL_DO_MY_BEST)).await?;
                        } else if choice == 1 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::SILVERLIGHT)).await?;
                        }
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Silverlight has been passed down through Wally's descendents",
                                "I believe it is currently in the care of one of the king's knights",
                                "called Sir Prysin",
                                "He shouldn't be to hard to find he lives in the royal palace in this city",
                                "Tell him Gypsy Aris sent you",
                            ],
                        )
                        .await?;
                        choice = multi(
                            cx,
                            player,
                            Some(n),
                            &["Ok thanks. I'll do my best to stop the Demon", "What is the magical incantation?"],
                        )
                        .await?;
                        if choice == 0 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::ILL_DO_MY_BEST)).await?;
                        } else if choice == 1 {
                            Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::INCANTATION)).await?;
                        }
                    }
                }
                GypsyConversation::WALLY => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Yes I know. Maybe that is why history doesn't remember him",
                            "However he was a very great hero.",
                            "Who knows how much pain and suffering",
                            "Delrith would have brought forth without Wally to stop him",
                            "It looks like you are going to need to perform similar heroics",
                        ],
                    )
                    .await?;
                    choice = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "How am I meant to fight a demon who can destroy cities?",
                            "Ok where is he? I'll kill him for you",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["I admit it won't be easy"]).await?;
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::DEFEATING_DELRITH)).await?;
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well you can't just go and fight", "He can't be harmed by ordinary weapons"],
                        )
                        .await?;
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::DEFEATING_DELRITH)).await?;
                    }
                }
                GypsyConversation::SILVERLIGHT => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Silverlight has been passed down through Wally's descendents",
                            "I believe it is currently in the care of one of the king's knights",
                            "called Sir Prysin",
                            "He shouldn't be to hard to find he lives in the royal palace in this city",
                            "Tell him Gypsy Aris sent you",
                        ],
                    )
                    .await?;
                    choice = multi(
                        cx,
                        player,
                        Some(n),
                        &["Ok thanks. I'll do my best to stop the Demon", "What is the magical incantation?"],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::ILL_DO_MY_BEST)).await?;
                    } else if choice == 1 {
                        Box::pin(self.gypsy_dialogue(cx, player, n, GypsyConversation::INCANTATION)).await?;
                    }
                }
                GypsyConversation::ILL_DO_MY_BEST => {
                    npcsay(cx, Some(player), Some(n), &["Good luck, may Guthix be with you"]).await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl QuestInterface for DemonSlayer {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::DEMON_SLAYER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Demon slayer".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.demon_slayer.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("You have completed the demonslayer quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.demon_slayer.get().reward(cx)?;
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
impl AttackNpcTrigger for DemonSlayer {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::DELRITH.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 => {
                        say(cx, Some(player), None, &["I'd rather not. He looks scary"]).await?;
                        if !player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::SILVERLIGHT.id())?
                        {
                            say(cx, Some(player), None, &["Maybe I'd better wield silverlight first"]).await?;
                        } else {
                            // silverlight effect shared in its own file
                            affectedmob.get_skills(cx)?.set_level(
                                cx,
                                skill::hits(cx)?.id(cx)?,
                                nn(&affectedmob.get_def(cx)?)?.get_hits(cx)?,
                            )?;
                            player.reset_menu_handler(cx)?;
                            player.set_option(cx, -1)?;
                        }
                    }
                    4 => {
                        if !player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::SILVERLIGHT.id())?
                        {
                            say(cx, Some(player), None, &["Maybe I'd better wield silverlight first"]).await?;
                        } else {
                            affectedmob.get_skills(cx)?.set_level(
                                cx,
                                skill::hits(cx)?.id(cx)?,
                                nn(&affectedmob.get_def(cx)?)?.get_hits(cx)?,
                            )?;
                            player.reset_menu_handler(cx)?;
                            player.set_option(cx, -1)?;
                        }
                    }
                    -1 => {
                        player.message(cx, Some("You've already done that quest"))?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if n.get_id(cx)? == NpcId::DELRITH.id() {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 | 1 | 2 | 3 => {
                    return Ok(true);
                }
                4 => {
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::SILVERLIGHT.id())? {
                        return Ok(true);
                    }
                }
                -1 => {
                    return Ok(true);
                }
                _ => {}
            }
        }
        return Ok(false);
    }
}
impl KillNpcTrigger for DemonSlayer {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npc.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, nn(&npc.get_def(cx)?)?.get_hits(cx)?)?;
            if (player.get_menu_handler(cx)?.is_none()
                && player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::SILVERLIGHT.id())?)
                && player.in_combat(cx)?
            {
                mes(cx, &["As you strike Delrith a vortex opens up"])?;
                delay(cx, 3).await?;
                if !player.in_combat(cx)? {
                    npc.set_killed(cx, false)?;
                    return Ok(());
                }
                say(cx, Some(player), Some(npc), &["Now what was that incantation again"]).await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &[
                        "Carlem Gabindo Purchai Zaree Camerinthum",
                        "Purchai Zaree Gabindo Carlem Camerinthum",
                        "Purchai Camerinthum Aber Gabindo Carlem",
                        "Carlem Aber Camerinthum Purchai Gabindo",
                    ],
                )
                .await?;
                if choice == (-1) {
                    npc.set_killed(cx, false)?;
                } else if choice == 3 {
                    mes(cx, &["Delrith is sucked back into the dark dimension from which he came"])?;
                    delay(cx, 2).await?;
                    npc.remove(cx)?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DEMON_SLAYER)? != (-1) {
                        //remove flags in case they are present with drop trick
                        player.get_cache(cx)?.remove(cx, Some("done_bone_task"))?;
                        player.get_cache(cx)?.remove(cx, Some("traiborn_bones"))?;
                        player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
                    }
                    return Ok(());
                } else {
                    // 3 ticks after each line, a deliberate deviation (design §2, U216).
                    mes(cx, &["As you chant, Delrith is sucked towards the vortex"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Suddenly the vortex closes"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("And Delrith is still here"))?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("That was the wrong incantation"))?;
                }
            }
            npc.set_killed(cx, false)?;
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DELRITH.id());
    }
}
impl OpLocTrigger for DemonSlayer {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 77);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 77) && (obj.get_y(cx)? == 461) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        mes(cx, &["I can see a key but can't quite reach it..."])?;
                        delay(cx, 3).await?;
                    }
                    2 | 3 | 4 => {
                        mes(cx, &["This is the drainpipe"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Running from the kitchen sink to the sewer"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["I can see a key just inside the drain"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["That must be the key Sir Prysin dropped"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["I don't seem to be able to quite reach it"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["It's stuck part way down"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["I wonder if I can dislodge it somehow"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And knock it down into the sewers"])?;
                        delay(cx, 3).await?;
                    }
                    -1 => {
                        mes(cx, &["This is the drainpipe"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Running from the kitchen sink to the sewer"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["I can see a key just inside the drain"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["I don't seem to be able to quite reach it"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["It's stuck part way down"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["I wonder if I can dislodge it somehow"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And knock it down into the sewers"])?;
                        delay(cx, 3).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for DemonSlayer {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DELRITH.id());
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::DELRITH.id() {
                player.message(cx, Some("You cannot attack Delrith without the silverlight sword"))?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for DemonSlayer {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::GYPSY.id(),
                NpcId::SIR_PRYSIN.id(),
                NpcId::TRAIBORN_THE_WIZARD.id(),
                NpcId::CAPTAIN_ROVIN.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GYPSY.id() {
                self.gypsy_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::SIR_PRYSIN.id() {
                self.sir_prysin_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::TRAIBORN_THE_WIZARD.id() {
                self.traiborn_the_wiz_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::CAPTAIN_ROVIN.id() {
                self.captain_rovin_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for DemonSlayer {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 77);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 77 {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        mes(cx, &["I have no reason to do that."])?;
                        delay(cx, 3).await?;
                    }
                    2 | 3 | 4 | -1 => {
                        //even post-quest was the same thing
                        if item.get_catalog_id(cx)? == ItemId::BUCKET_OF_WATER.id() {
                            mes(cx, &["You pour the liquid down the drain"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Ok I think I've washed the key down into the sewer"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["I'd better go down and get it before someone else finds it"])?;
                            delay(cx, 3).await?;
                            // The water may be gone by the end of the wait, a deliberate deviation (design §2, U179).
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
                            player.get_world(cx)?.register_item(
                                cx,
                                GroundItem::new(
                                    cx,
                                    player.get_world(cx)?,
                                    ItemId::SILVERLIGHT_KEY_3.id(),
                                    117,
                                    3294,
                                    1,
                                    Some(player),
                                )?,
                            )?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
pub struct GypsyConversation {
    me: Weak<GypsyConversation>,
}
impl GypsyConversation {
    pub const INTRO: i32 = 0;
    pub const YES_PLEASE: i32 = 1;
    pub const QUEST_START: i32 = 2;
    pub const DEFEATING_DELRITH: i32 = 3;
    pub const WHO_IS_DELRITH: i32 = 4;
    pub const WALLY: i32 = 5;
    pub const INCANTATION_SILVERLIGHT_MENU: i32 = 6;
    pub const SILVERLIGHT: i32 = 7;
    pub const ILL_DO_MY_BEST: i32 = 8;
    pub const INCANTATION: i32 = 9;
    pub const HOW_OLD: i32 = 10;
    pub const HOW_OLD_TWO: i32 = 11;
    pub fn new(cx: &Cx) -> Result<Rc<GypsyConversation>> {
        Ok(Rc::new_cyclic(|me| GypsyConversation { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GypsyConversation> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct SirPrysin {
    me: Weak<SirPrysin>,
}
impl SirPrysin {
    pub const GOT_THEM: i32 = 9;
    pub const ALIVE: i32 = 8;
    pub const DRAIN: i32 = 7;
    pub const PROBLEM: i32 = 6;
    pub const WIZARD: i32 = 5;
    pub const ROVIN: i32 = 4;
    pub const YOUR_KEY: i32 = 3;
    pub const STAGE2: i32 = 2;
    pub const SILVERLIGHT: i32 = 1;
    pub const GYPSY: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<SirPrysin>> {
        Ok(Rc::new_cyclic(|me| SirPrysin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SirPrysin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Traiborn {
    me: Weak<Traiborn>,
}
impl Traiborn {
    pub const TEACHME: i32 = 0;
    pub const THINGWUT: i32 = 1;
    pub const CALLEDME: i32 = 2;
    pub const MASHEM: i32 = 3;
    pub const BEOFF: i32 = 4;
    pub const MAD: i32 = 5;
    pub const KNOCKING: i32 = 6;
    pub const BONES: i32 = 7;
    pub fn new(cx: &Cx) -> Result<Rc<Traiborn>> {
        Ok(Rc::new_cyclic(|me| Traiborn { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Traiborn> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct CaptainRovin {
    me: Weak<CaptainRovin>,
}
impl CaptainRovin {
    pub const PALACE: i32 = 7;
    pub const RECRUIT: i32 = 0;
    pub const DELIVERY: i32 = 1;
    pub const I_FORGOT: i32 = 2;
    pub const DEMON_INVASION: i32 = 3;
    pub const IMPORTANT: i32 = 4;
    pub const KING: i32 = 5;
    pub const SURGERY: i32 = 6;
    pub fn new(cx: &Cx) -> Result<Rc<CaptainRovin>> {
        Ok(Rc::new_cyclic(|me| CaptainRovin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CaptainRovin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
