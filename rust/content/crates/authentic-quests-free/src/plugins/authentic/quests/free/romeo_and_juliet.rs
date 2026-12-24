// Translated from fastrsc/content/plugins/authentic/quests/free/RomeoAndJuliet.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct RomeoAndJuliet {
    me: Weak<RomeoAndJuliet>,
}
impl RomeoAndJuliet {
    pub fn new(cx: &Cx) -> Result<Rc<RomeoAndJuliet>> {
        Ok(Rc::new_cyclic(|me| RomeoAndJuliet { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RomeoAndJuliet> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn romeo_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Juliet, Juliet, Juliet!  Wherefore Art thou?",
                        "Kind friend, Have you seen Juliet?",
                        "Her and her Father seem to have disappeared",
                    ],
                )
                .await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Yes, I have seen her", "No, but that's girls for you", "Can I help find her for you?"],
                )
                .await?;
                if choice == 0 {
                    say(cx, Some(player), Some(n), &["I think it was her. Blond, stressed"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Yes, that sounds like her", "Please tell her I long to be with her"],
                    )
                    .await?;
                    let choice2: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Yes, I will tell her", "Sorry, I am too busy. Maybe later?"],
                    )
                    .await?;
                    //do not send over
                    if choice2 == 0 {
                        say(cx, Some(player), Some(n), &["Yes, I will tell her how you feel"]).await?;
                        npcsay(cx, Some(player), Some(n), &["You are the saviour of my heart, thank you."]).await?;
                        say(cx, Some(player), Some(n), &["err, yes. Ok. Thats.... nice. "]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                    } else if choice2 == 1 {
                        say(cx, Some(player), Some(n), &["Sorry, I am too busy. Maybe later?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Well if you do find her, I would be most grateful"])
                            .await?;
                    }
                } else if choice == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Not my dear Juliet. She is different",
                            "Could you find her for me?",
                            "Please tell her I long to be with her",
                        ],
                    )
                    .await?;
                    let choice3: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Yes, I will tell her how you feel", "I can't, it sounds like work to me"],
                    )
                    .await?;
                    if choice3 == 0 {
                        npcsay(cx, Some(player), Some(n), &["You are the saviour of my heart, thank you."]).await?;
                        say(cx, Some(player), Some(n), &["err, yes. Ok. Thats.... nice. "]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                    } else if choice3 == 1 {
                        npcsay(cx, Some(player), Some(n), &["Well, I guess you are not the romantic type", "Goodbye"])
                            .await?;
                    }
                } else if choice == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Oh would you? That would be wonderful!", "Please tell her I long to be with her"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Yes, I will tell her how you feel"]).await?;
                    npcsay(cx, Some(player), Some(n), &["You are the saviour of my heart, thank you."]).await?;
                    say(cx, Some(player), Some(n), &["err, yes. Ok. Thats.... nice. "]).await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                }
            }
            1 => {
                npcsay(cx, Some(player), Some(n), &["Please find my Juliet. I am so, so sad"]).await?;
            }
            2 => {
                let count: i32 = self.message_count(cx, player)?;
                if count < 2 {
                    say(cx, Some(player), Some(n), &["Romeo, I have a message from Juliet"]).await?;
                } else if count < 3 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Romeo, I have a message from Juliet", "Except that I seem to have lost it"],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ah, it seems that you can deliver a message after all", "My faith in you is restored!"],
                    )
                    .await?;
                }
                // 5 ticks to the message's removal and Romeo's answer, a deliberate deviation (design §2, U216). A message gone
                // by then gives nothing; the stage comes with the message.
                player.message(cx, Some("You pass Juliet's message to Romeo"))?;
                delay(cx, 5).await?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MESSAGE.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                player.get_cache(cx)?.remove(cx, Some("romeo_juliet_msgs"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Tragic news. Her father is opposing our marriage",
                        "If her father sees me, he will kill me",
                        "I dare not go near his lands",
                        "She says Father Lawrence can help us",
                        "Please find him for me. Tell him of our plight",
                    ],
                )
                .await?;
            }
            3 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Please friend, how goes our quest?", "Father Lawrence must be told. only he can help"],
                )
                .await?;
            }
            4 => {
                npcsay(cx, Some(player), Some(n), &["Did you find the Father? What did he suggest?"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["He sent me to the apothecary", "He seems keen for you to marry Juliet"],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I know him. He lives near the town square",
                            "the small house behind the sloped building",
                            "Good luck",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I think he wants some peace. He was our messenger",
                            "before you were kind enough to help us",
                        ],
                    )
                    .await?;
                }
            }
            5 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I hope the potion is near ready",
                        "It is the last step for the great plan",
                        "I hope I will be with my dear one soon",
                    ],
                )
                .await?;
            }
            6 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ah, you have the potion. I was told what to do by the good Father",
                        "Better get it to Juliet. She knows what is happening",
                    ],
                )
                .await?;
            }
            7 => {
                say(cx, Some(player), Some(n), &["Romeo, its all set. Juliet has the potion"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ah right", "What potion would that be then?"]).await?;
                say(cx, Some(player), Some(n), &["The one to get her to the crypt."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Ah right", "So she is dead then. Ah thats a shame", "Thanks for your help anyway."],
                )
                .await?;
                player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::ROMEO_N_JULIET).await?;
            }
            -1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I heard Juliet had died. Terrible business",
                        "Her cousin and I are getting on well though",
                        "Thanks for your help",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn juliet_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Romeo, Romeo, wherefore art thou Romeo?",
                        "Bold adventurer, have you seen Romeo on your travels?",
                        "Skinny guy, a bit wishy washy, head full of poetry",
                    ],
                )
                .await?;
                let choice: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Yes I have met him",
                        "No, I think I would have remembered if I had",
                        "I guess I could find him",
                        "I think you could do better",
                    ],
                )
                .await?;
                //do not send over
                if choice == 0 {
                    say(cx, Some(player), Some(n), &["I did see Romeo somewhere.", "He seemed a bit depressed."])
                        .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Yes, that would be him.", "Could you please deliver a messge to him?"],
                    )
                    .await?;
                    let sub_choice: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Certainly, I will do so straight away", "No, he was a little too weird for me"],
                    )
                    .await?;
                    //do not send over
                    if sub_choice == 0 {
                        say(cx, Some(player), Some(n), &["Certinly, I will deliver your message straight away"])
                            .await?;
                        npcsay(cx, Some(player), Some(n), &["It may be our only hope"]).await?;
                        player.message(cx, Some("Juliet gives you a message"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MESSAGE.id())?))?;
                        player.get_cache(cx)?.set(cx, "romeo_juliet_msgs", 1)?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                    } else if sub_choice == 1 {
                        say(cx, Some(player), Some(n), &["No"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh dear, that will be the ruin of our love",
                                "Well, I will just stay here and worry",
                                "You unromantic soul.",
                            ],
                        )
                        .await?;
                    }
                } else if choice == 1 {
                    say(cx, Some(player), Some(n), &["No, I think I would have remembered"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Could you please deliver a message to him?"]).await?;
                    let sub_choice: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Certinly, I will do so straight away", "No, I have better things to do"],
                    )
                    .await?;
                    //do not send over
                    if sub_choice == 0 {
                        say(cx, Some(player), Some(n), &["Certinly, I will deliver your message straight away"])
                            .await?;
                        npcsay(cx, Some(player), Some(n), &["It may be our only hope"]).await?;
                        player.message(cx, Some("Juliet gives you a message"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MESSAGE.id())?))?;
                        player.get_cache(cx)?.set(cx, "romeo_juliet_msgs", 1)?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                    } else if sub_choice == 1 {
                        say(cx, Some(player), Some(n), &["No, I have better things to do"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I will not keep you from them. Goodbye"]).await?;
                    }
                } else if choice == 2 {
                    say(cx, Some(player), Some(n), &["I guess I could find him"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["That is most kind of you", "Could you please deliver a message to him?"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Certinly, I will deliver your message straight away"]).await?;
                    npcsay(cx, Some(player), Some(n), &["It may be our only hope"]).await?;
                    player.message(cx, Some("Juliet gives you a message"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::MESSAGE.id())?))?;
                    player.get_cache(cx)?.set(cx, "romeo_juliet_msgs", 1)?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                } else if choice == 3 {
                    say(cx, Some(player), Some(n), &["I think you could do better"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["He has his good points", "He doesn't spend all day on the internet, at least"],
                    )
                    .await?;
                }
            }
            1 => {
                say(cx, Some(player), Some(n), &["Juliet, I come from Romeo", "He begs me tell you he cares still"])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["Please, Take this message to him"]).await?;
                say(cx, Some(player), Some(n), &["Certinly, I will deliver your message straight away"]).await?;
                npcsay(cx, Some(player), Some(n), &["It may be our only hope"]).await?;
                player.message(cx, Some("Juliet gives you a message"))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::MESSAGE.id())?))?;
                player.get_cache(cx)?.set(cx, "romeo_juliet_msgs", 1)?;
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
            }
            2 => {
                let count: i32 = self.message_count(cx, player)?;
                if (count <= 2)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MESSAGE.id(), Some(false))?
                {
                    npcsay(cx, Some(player), Some(n), &["Please, deliver the message to Romeo with all speed"]).await?;
                } else {
                    if count < 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "How could you lose this most important message?",
                                "Please, take this message to him, and please don't lose it",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("Juliet gives you another message"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MESSAGE.id())?))?;
                        player.get_cache(cx)?.set(cx, "romeo_juliet_msgs", 2)?;
                    } else if count < 3 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "It seems I cannot trust you with a simple message",
                                "I am sorry, I need a more reliable messenger",
                            ],
                        )
                        .await?;
                        //doesn't give another msg, just for dialogue purposes
                        player.get_cache(cx)?.set(cx, "romeo_juliet_msgs", 3)?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I am sorry, I do need a more reliable messenger",
                                "Can you send any friends my way?",
                                "Preferably tall, dark and handsome",
                            ],
                        )
                        .await?;
                    }
                }
            }
            3 => {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["I have passed on your message", "Now I go to Father Lawrence for help"],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Yes, he knows many things that can be done", "I hope you find him soon"],
                )
                .await?;
            }
            4 => {
                say(cx, Some(player), Some(n), &["I found the Father. Now I seek the apothecary"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I do not know where he lives", "but please, make haste. My father is close"],
                )
                .await?;
            }
            5 => {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["I have to get a potion made for you", "Not done that bit yet though. Still trying"],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["Fair luck to you, the end is close"]).await?;
            }
            6 => {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I have a potion from Father Lawrence",
                        "it should make you seem dead, and get you away from this place",
                    ],
                )
                .await?;
                // 5 ticks to the potion's removal and Juliet's answer, a deliberate deviation (design §2, U216).
                player.message(cx, Some("You pass the potion to Juliet"))?;
                delay(cx, 5).await?;
                // The potion may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CADAVA.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Wonderful. I just hope Romeo can remember to get me from the Crypt",
                        "Many thanks kind friend",
                        "Please go to Romeo, make sure he understands",
                        "He can be a bit dense sometimes",
                    ],
                )
                .await?;
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 7)?;
            }
            7 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Have you seen Romeo? He will reward you for your help",
                        "He is the wealth in this story",
                        "I am just the glamour",
                    ],
                )
                .await?;
            }
            -1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I sat in that cold crypt for ages waiting for Romeo",
                        "That useless fool never showed up",
                        "And all I got was indigestion. I am done with men like him",
                        "Now go away before I call my father!",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn message_count(&self, cx: &Cx, player: Player) -> Result<i32> {
        if !player.get_cache(cx)?.has_key(cx, Some("romeo_juliet_msgs"))? {
            return Ok(0);
        } else {
            return Ok(player.get_cache(cx)?.get_int(cx, "romeo_juliet_msgs")?);
        }
    }
    pub async fn lawrence_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 | 1 | 2 => {
                let count: i32 = self.message_count(cx, player)?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? < 2) || (count < 3) {
                    npcsay(cx, Some(player), Some(n), &["Hello adventurer, do you seek a quest?"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "I am always looking for a quest",
                            "No, I prefer just to kill things",
                            "Can you recommend a good bar?",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well, I see poor Romeo wandering around the square. I think he may need help",
                                "I was helping him and Juliet to meet, but it became impossible",
                                "I am sure he can use some help",
                            ],
                        )
                        .await?;
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["That's a fine career in these lands", "There is more that needs killing every day"],
                        )
                        .await?;
                    } else if choice == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Drinking will be the death of you",
                                "But the Blue Moon in the city is cheap enough",
                                "And providing you buy one drink an hour they let you stay all night",
                            ],
                        )
                        .await?;
                    }
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Oh to be a father in the times of whiskey",
                            "I sing and I drink and I wake up in gutters",
                            "To err is human, to forgive, quite difficult",
                        ],
                    )
                    .await?;
                }
            }
            3 => {
                say(cx, Some(player), Some(n), &["Romeo sent me. He says you can help"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ah Romeo, yes. A fine lad, but a little bit confused"]).await?;
                say(cx, Some(player), Some(n), &["Juliet must be rescued from her fathers control"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I know just the thing. A potion to make her appear dead",
                        "Then Romeo can collect her from the crypt",
                        "Go to the Apothecary, tell him I sent you",
                        "You need some Cadava Potion",
                    ],
                )
                .await?;
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
            }
            4 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Ah, have you found the Apothecary yet?", "Remember, Cadava potion, for Father Lawrence"],
                )
                .await?;
            }
            5 => {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MESSAGE.id(), Some(false))? {
                    npcsay(cx, Some(player), Some(n), &["Did you find the Apothecary?"]).await?;
                    say(cx, Some(player), Some(n), &["I am on my way back to him with the ingredients"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Good work. Get the potion to Juliet when you have it", "I will tell Romeo to be ready"],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Did you find the Apothecary?"]).await?;
                    say(cx, Some(player), Some(n), &["Yes, I must find some berries"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well, take care. They are poisonous to the touch", "You will need gloves"],
                    )
                    .await?;
                }
            }
            6 => {
                npcsay(cx, Some(player), Some(n), &["Did you find the Apothecary?"]).await?;
                say(cx, Some(player), Some(n), &["Yes, I must find some berries"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Well, take care. They are poisonous to the touch", "You will need gloves"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["I am on my way back to him with the ingredients"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Good work. Get the potion to Juliet when you have it", "I will tell Romeo to be ready"],
                )
                .await?;
            }
            7 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh to be a father in the times of whiskey",
                        "I sing and I drink and I wake up in gutters",
                        "Top of the morning to you",
                        "To err is human, to forgive, quite difficult",
                    ],
                )
                .await?;
            }
            -1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh to be a father in the times of whiskey",
                        "I sing and I drink and I wake up in gutters",
                        "I need a think I drink",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for RomeoAndJuliet {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::ROMEO_N_JULIET);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Romeo & Juliet".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.romeo_n_juliet.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("You have completed the quest of Romeo and Juliet"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.romeo_n_juliet.get().reward(cx)?;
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
impl TalkNpcTrigger for RomeoAndJuliet {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ROMEO.id() {
                self.romeo_dialogue(cx, player, n).await?;
            } else if n.get_id(cx)? == NpcId::JULIET.id() {
                self.juliet_dialogue(cx, player, n).await?;
            } else if n.get_id(cx)? == NpcId::FATHER_LAWRENCE.id() {
                self.lawrence_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::ROMEO.id()) || (n.get_id(cx)? == NpcId::JULIET.id()))
            || (n.get_id(cx)? == NpcId::FATHER_LAWRENCE.id()));
    }
}
