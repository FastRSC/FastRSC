// Translated from fastrsc/content/plugins/authentic/npcs/draynor/Ned.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Ned {
    me: Weak<Ned>,
}
impl Ned {
    pub fn new(cx: &Cx) -> Result<Rc<Ned>> {
        Ok(Rc::new_cyclic(|me| Ned { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Ned> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn make_choice(&self, cx: &Cx, player: Player, n: Npc, option: i32) -> Result<()> {
        if option == 0 {
            // Dragon Slayer
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Well I was a sailor",
                    "I've not been able to get work at sea these days though",
                    "They say I am too old",
                ],
            )
            .await?;
            mes(cx, &["There is a wistfull look in Ned's eyes"])?;
            delay(cx, 3).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["I miss those days", "If you could get me a ship I would take you anywhere"],
            )
            .await?;
            if player.get_cache(cx)?.has_key(cx, Some("ship_fixed"))? {
                say(cx, Some(player), Some(n), &["As it happens I do have a ship ready to sail"]).await?;
                npcsay(cx, Some(player), Some(n), &["That'd be grand, where is it"]).await?;
                say(cx, Some(player), Some(n), &["It's called the Lumbridge Lady and it's docked in Port Sarim"])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I'll go right over there and check her out then", "See you over there"],
                )
                .await?;
                player.get_cache(cx)?.store(cx, Some("ned_hired"), true)?;
            } else {
                say(cx, Some(player), Some(n), &["I will work on finding a sea worthy ship then"]).await?;
            }
        } else if option == 1 {
            // Buy Rope
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Well, I can sell you some rope for 15 coins",
                    "Or I can be making you some if you gets me 4 balls of wool",
                    "I strands them together I does, makes em strong",
                ],
            )
            .await?;
            let mut choice: i32 = 0;
            if !ifheld(cx, player, ItemId::BALL_OF_WOOL.id(), 4)? {
                choice = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Okay, please sell me some Rope",
                        "Thats a little more than I want to pay",
                        "I will go and get some wool",
                    ],
                )
                .await?;
            //do not send over
            } else {
                choice = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Okay, please sell me some Rope",
                        "Thats a little more than I want to pay",
                        "I have some balls of wool. could you make me some Rope?",
                    ],
                )
                .await?;
                //do not send over
            }
            if choice == 0 {
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? < 15 {
                    player.message(cx, Some("You Don't have enough coins to buy any rope!"))?;
                } else {
                    say(cx, Some(player), Some(n), &["Okay, please sell me some Rope"]).await?;
                    player.message(cx, Some("You hand Ned 15 coins"))?;
                    npcsay(cx, Some(player), Some(n), &["There you go, finest rope in Runescape"]).await?;
                    // The coins may be gone by the end of the dialogue, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::COINS.id(), 15)? {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 15)?))?;
                    player.message(cx, Some("Ned gives you a coil of rope"))?;
                }
            } else if choice == 1 {
                say(cx, Some(player), Some(n), &["Thats a little more than I want to pay"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, if you ever need rope. thats the price. sorry",
                        "An old sailor needs money for a little drop o rum.",
                    ],
                )
                .await?;
            } else if choice == 2 {
                if !ifheld(cx, player, ItemId::BALL_OF_WOOL.id(), 4)? {
                    say(cx, Some(player), Some(n), &["I will go and get some wool"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Aye, you do that", "Remember, it takes 4 balls of wool to make strong rope"],
                    )
                    .await?;
                } else {
                    say(cx, Some(player), Some(n), &["I have some balls of wool. could you make me some Rope?"])
                        .await?;
                    npcsay(cx, Some(player), Some(n), &["Sure I can."]).await?;
                    // The wool may be gone by the end of the dialogue, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::BALL_OF_WOOL.id(), 4)? {
                        return Ok(());
                    }
                    for i in 0..4 {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BALL_OF_WOOL.id())?))?;
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, ItemId::ROPE.id(), 1)?))?;
                }
            }
        } else if option == 2 {
            // Prince Ali's Rescue
            npcsay(cx, Some(player), Some(n), &["I am sure I can. What are you thinking of?"]).await?;
            let wool_menu: i32 = multi(
                cx,
                player,
                Some(n),
                &[
                    "Could you knit me a sweater?",
                    "How about some sort of a wig?",
                    "Could you repair the arrow holes in the back of my shirt?",
                ],
            )
            .await?;
            if wool_menu == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Do I look like a member of a sewing circle?",
                        "Be off wi' you, I have fought monsters that would turn your hair blue",
                        "I don't need to be laughed at just 'cos I am getting a bit old",
                    ],
                )
                .await?;
            } else if wool_menu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well... Thats an interesting thought",
                        "yes, I think I could do something",
                        "Give me 3 balls of wool and I might be able to do it",
                    ],
                )
                .await?;
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BALL_OF_WOOL.id())? >= 3 {
                    let mut choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I have that now. Please, make me a wig", "I will come back when I need you to make me one"],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["Okay, I will have a go."]).await?;
                        mes(cx, &["You hand Ned 3 balls of wool"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Ned works with the wool. His hands move with a speed you couldn't imagine"])?;
                        delay(cx, 3).await?;
                        // The wool may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if !ifheld(cx, player, ItemId::BALL_OF_WOOL.id(), 3)? {
                            return Ok(());
                        }
                        for i in 0..3 {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::BALL_OF_WOOL.id())?))?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Here you go, hows that for a quick effort? Not bad I think!"],
                        )
                        .await?;
                        player.message(cx, Some("Ned gives you a pretty good wig"))?;
                        give(cx, Some(player), ItemId::WOOL_WIG.id(), 1)?;
                        say(cx, Some(player), Some(n), &["Thanks Ned, theres more to you than meets the eye"]).await?;
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well, it sounds like a challenge", "come to me if you need one"],
                        )
                        .await?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["great, I will get some. I think a wig would be useful"]).await?;
                }
            } else if wool_menu == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ah yes, its a tough world these days",
                        "Theres a few brave enough to attack from 10 metres away",
                    ],
                )
                .await?;
                player.message(cx, Some("Ned pulls out a needle and attacks your shirt"))?;
                npcsay(cx, Some(player), Some(n), &["There you go, good as new"]).await?;
                say(cx, Some(player), Some(n), &["Thanks Ned, maybe next time they will attack me face to face"])
                    .await?;
            }
        } else if option == 3 {
            // No thanks
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Well, old Neddy is always here if you do", "Tell your friends, I can always be using the business"],
            )
            .await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Ned {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::NED.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Why hello there, me friends call me Ned",
                    "I was a man of the sea, but its past me now",
                    "Could I be making or selling you some Rope?",
                ],
            )
            .await?;
            let mut menu: Arr<Option<String>> = arr![
                Some("Yes, I would like some Rope".to_string()),
                Some("No thanks Ned, I don't need any".to_string()),
            ];
            // Default Menu
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 2)
                && (!player.get_cache(cx)?.has_key(cx, Some("ned_hired"))?)
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PRINCE_ALI_RESCUE)? == 2 {
                    menu = arr![
                        Some("You're a sailor? Could you take me to the Isle of Crandor".to_string()),
                        Some("Yes, I would like some Rope".to_string()),
                        Some("Ned, could you make other things from wool?".to_string()),
                        Some("No thanks Ned, I don't need any".to_string()),
                    ];
                    // Dragon Slayer + Prince Ali Rescue
                    let choice: i32 = multi(cx, player, Some(n), &menu.to_vec()).await?;
                    self.make_choice(cx, player, n, choice).await?;
                } else {
                    menu = arr![
                        Some("You're a sailor? Could you take me to the Isle of Crandor".to_string()),
                        Some("Yes, I would like some Rope".to_string()),
                        Some("No thanks Ned, I don't need any".to_string()),
                    ];
                    // Dragon Slayer
                    let choice: i32 = multi(cx, player, Some(n), &menu.to_vec()).await?;
                    if choice >= 2 {
                        self.make_choice(cx, player, n, 3).await?;
                    } else {
                        self.make_choice(cx, player, n, choice).await?;
                    }
                }
            } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PRINCE_ALI_RESCUE)? == 2 {
                menu = arr![
                    Some("Yes, I would like some Rope".to_string()),
                    Some("Ned, could you make other things from wool?".to_string()),
                    Some("No thanks Ned, I don't need any".to_string()),
                ];
                // Prince Ali Rescue
                let choice: i32 = multi(cx, player, Some(n), &menu.to_vec()).await?;
                if choice >= 0 {
                    self.make_choice(cx, player, n, choice + 1).await?;
                }
            } else {
                let choice: i32 = multi(cx, player, Some(n), &menu.to_vec()).await?;
                if choice == 0 {
                    self.make_choice(cx, player, n, 1).await?;
                } else if choice == 1 {
                    self.make_choice(cx, player, n, 3).await?;
                }
            }
            Ok(())
        })
    }
}
