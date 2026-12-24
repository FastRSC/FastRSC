// Translated from fastrsc/content/plugins/authentic/npcs/draynor/Aggie.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::minigames::micetomeetyou::mice_quest_states::MiceQuestStates;
use crate::plugins::custom::quests::free::peeling_the_onion::PeelingTheOnion;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Aggie {
    me: Weak<Aggie>,
}
impl Aggie {
    pub const SKIN_PASTE: i32 = 0;
    pub const FROGS: i32 = 1;
    pub const MADWITCH: i32 = 2;
    pub const RED_DYE: i32 = 4;
    pub const DONT_HAVE: i32 = 5;
    pub const WITHOUT_DYE: i32 = 6;
    pub const YELLOW_DYE: i32 = 7;
    pub const BLUE_DYE: i32 = 8;
    pub const DYES: i32 = 9;
    pub const MAKEME: i32 = 10;
    pub const HAPPY: i32 = 11;
    pub const OGRE_EARS: i32 = 12;
    pub fn new(cx: &Cx) -> Result<Rc<Aggie>> {
        Ok(Rc::new_cyclic(|me| Aggie { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Aggie> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn aggie_dialogue(cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            rune_script::npcsay(cx, &["What can I help you with?"]).await?;
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PRINCE_ALI_RESCUE)? == 2 {
                let choice: i32 = rune_script::multi(
                    cx,
                    &[
                        "Could you think of a way to make pink skin paste",
                        "What could you make for me",
                        "Cool, do you turn people into frogs?",
                        "You mad old witch, you can't help me",
                        "Can you make dyes for me please",
                    ],
                )
                .await?;
                if choice == 0 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::SKIN_PASTE)).await?;
                } else if choice == 1 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::MAKEME)).await?;
                } else if choice == 2 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::FROGS)).await?;
                } else if choice == 3 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::MADWITCH)).await?;
                } else if choice == 4 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::DYES)).await?;
                }
            } else {
                let choice_other: i32 = rune_script::multi(
                    cx,
                    &[
                        "What could you make for me",
                        "Cool, do you turn people into frogs?",
                        "You mad old witch, you can't help me",
                        "Can you make dyes for me please",
                    ],
                )
                .await?;
                if choice_other == 0 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::MAKEME)).await?;
                } else if choice_other == 1 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::FROGS)).await?;
                } else if choice_other == 2 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::MADWITCH)).await?;
                } else if choice_other == 3 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::DYES)).await?;
                }
            }
            return Ok(());
        }
        match c_id {
            Aggie::DYES => {
                rune_script::npcsay(cx, &["What sort of dye would you like? Red, yellow or Blue?"]).await?;
                let menu13: i32 = rune_script::multi(
                    cx,
                    &[
                        "What do you need to make some red dye please",
                        "What do you need to make some yellow dye please",
                        "What do you need to make some blue dye please",
                        "No thanks, I am happy the colour I am",
                    ],
                )
                .await?;
                if menu13 == 0 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::RED_DYE)).await?;
                } else if menu13 == 1 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::YELLOW_DYE)).await?;
                } else if menu13 == 2 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::BLUE_DYE)).await?;
                } else if menu13 == 3 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::HAPPY)).await?;
                }
            }
            Aggie::SKIN_PASTE => {
                if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ASHES.id(), Some(false))?
                    && (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POT_OF_FLOUR.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FLOUR.id(), Some(false))?))
                    && (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BUCKET_OF_WATER.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::JUG_OF_WATER.id(), Some(false))?))
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::REDBERRIES.id(), Some(false))?
                {
                    rune_script::npcsay(cx, &["Yes I can, you have the ingredients for it already"]).await?;
                    rune_script::npcsay(cx, &["Would you like me to mix you some?"]).await?;
                    let menu: i32 = rune_script::multi_bool_strs(
                        cx,
                        false,
                        &["Yes please, mix me some skin paste", "No thankyou, I don't need paste"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        rune_script::say(cx, &["Yes please, mix me some skin paste"]).await?;
                        rune_script::npcsay(cx, &["That should be simple, hand the things to Aggie then"]).await?;
                        rune_script::mes(cx, &["You hand ash, flour, water and redberries to Aggie"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["She tips it into a cauldron and mutters some words"])?;
                        rune_script::delay(cx, 3).await?;
                        // The ingredients may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if (((!rune_script::ifheld(cx, ItemId::ASHES.id(), 1)?)
                            || ((!rune_script::ifheld(cx, ItemId::POT_OF_FLOUR.id(), 1)?)
                                && (!rune_script::ifheld(cx, ItemId::FLOUR.id(), 1)?)))
                            || ((!rune_script::ifheld(cx, ItemId::BUCKET_OF_WATER.id(), 1)?)
                                && (!rune_script::ifheld(cx, ItemId::JUG_OF_WATER.id(), 1)?)))
                            || (!rune_script::ifheld(cx, ItemId::REDBERRIES.id(), 1)?)
                        {
                            return Ok(());
                        }
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ASHES.id())?))?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?
                            == ((-1) as i64)
                        {
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLOUR.id())?))?;
                        }
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BUCKET_OF_WATER.id())?))?
                            == ((-1) as i64)
                        {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::JUG_OF_WATER.id())?))?;
                        }
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::REDBERRIES.id())?))?;
                        rune_script::npcsay(cx, &["Tourniquet, Fenderbaum, Tottenham, MonsterMunch, MarbleArch"])
                            .await?;
                        rune_script::mes(cx, &["Aggie hands you the skin paste"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::give(cx, ItemId::PASTE.id(), 1)?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "There you go dearie, your skin potion",
                                "That will make you look good at the Varrock dances",
                            ],
                        )
                        .await?;
                    } else if menu == 1 {
                        rune_script::say(cx, &["No thank you, I don't need skin paste"]).await?;
                        rune_script::npcsay(cx, &["Okay dearie, thats always your choice"]).await?;
                    }
                } else {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Why, its one of my most popular potions",
                            "The women here, they like to have smooth looking skin",
                            "(and I must admit, some of the men buy it too)",
                            "I can make it for you, just get me whats needed",
                        ],
                    )
                    .await?;
                    rune_script::say(cx, &["What do you need to make it?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Well deary, you need a base for the paste",
                            "That's a mix of ash, flour and water",
                            "Then you need red berries to colour it as you want",
                            "bring me those four items and I will make you some",
                        ],
                    )
                    .await?;
                }
            }
            Aggie::FROGS => {
                rune_script::npcsay(
                    cx,
                    &[
                        "Oh, not for years, but if you meet a talking chicken,",
                        "You have probably met the professor in the Manor north of here",
                        "A few years ago it was flying fish, that machine is a menace",
                    ],
                )
                .await?;
            }
            Aggie::MADWITCH => {
                rune_script::npcsay(cx, &["Oh, you like to call a witch names, do you?"]).await?;
                if rune_script::ifheld(cx, ItemId::COINS.id(), 20)? {
                    rune_script::mes(cx, &["Aggie waves her hands about, and you seem to be 20 coins poorer"])?;
                    rune_script::delay(cx, 3).await?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
                    rune_script::npcsay(cx, &["Thats a fine for insulting a witch, you should learn some respect"])
                        .await?;
                } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POT_OF_FLOUR.id(), Some(false))? {
                    rune_script::mes(cx, &["Aggie waves her hands near you, and you seem to have lost some flour"])?;
                    rune_script::delay(cx, 3).await?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                    rune_script::npcsay(
                        cx,
                        &["Thankyou for your kind present of flour", "I am sure you never meant to insult me"],
                    )
                    .await?;
                } else {
                    rune_script::npcsay(
                        cx,
                        &[
                            "You should be careful about insulting a Witch",
                            "You never know what shape you could wake up in",
                        ],
                    )
                    .await?;
                }
            }
            Aggie::MAKEME => {
                rune_script::npcsay(
                    cx,
                    &[
                        "I mostly just make what I find pretty",
                        "I sometimes make dye for the womens clothes, brighten the place up",
                        "I can make red,yellow and blue dyes would u like some",
                    ],
                )
                .await?;
                let mut menu2: i32 = 0;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)? == (-1) {
                    menu2 = rune_script::multi(
                        cx,
                        &[
                            "What do you need to make some red dye please",
                            "What do you need to make some yellow dye please",
                            "What do you need to make some blue dye please",
                            "No thanks, I am happy the colour I am",
                            "Could you make me some more yellowgreen clay actually?",
                        ],
                    )
                    .await?;
                } else {
                    menu2 = rune_script::multi(
                        cx,
                        &[
                            "What do you need to make some red dye please",
                            "What do you need to make some yellow dye please",
                            "What do you need to make some blue dye please",
                            "No thanks, I am happy the colour I am",
                        ],
                    )
                    .await?;
                }
                if menu2 == 0 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::RED_DYE)).await?;
                } else if menu2 == 1 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::YELLOW_DYE)).await?;
                } else if menu2 == 2 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::BLUE_DYE)).await?;
                } else if menu2 == 3 {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::HAPPY)).await?;
                } else if (menu2 == 4)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?
                        == (-1))
                {
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::OGRE_EARS)).await?;
                }
            }
            Aggie::YELLOW_DYE => {
                rune_script::npcsay(
                    cx,
                    &[
                        "Yellow is a strange colour to get, comes from onion skins",
                        "I need 2 onions, and 5 coins to make yellow",
                    ],
                )
                .await?;
                let menu4: i32 = rune_script::multi_bool_strs(
                    cx,
                    false,
                    &[
                        "Okay, make me some yellow dye please",
                        "I don't think I have all the ingredients yet",
                        "I can do without dye at that price",
                    ],
                )
                .await?;
                //do not send over
                if menu4 == 0 {
                    if !rune_script::ifheld(cx, ItemId::ONION.id(), 2)? {
                        rune_script::mes(cx, &["You don't have enough onions to make the yellow dye!"])?;
                        rune_script::delay(cx, 3).await?;
                    } else if !rune_script::ifheld(cx, ItemId::COINS.id(), 5)? {
                        rune_script::mes(cx, &["You don't have enough coins to pay for the dye!"])?;
                        rune_script::delay(cx, 3).await?;
                    } else {
                        rune_script::say(cx, &["Okay, make me some yellow dye please"]).await?;
                        rune_script::mes(cx, &["You hand the onions and payment to Aggie"])?;
                        rune_script::delay(cx, 3).await?;
                        // The onions or the coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if (!rune_script::ifheld(cx, ItemId::ONION.id(), 2)?)
                            || (!rune_script::ifheld(cx, ItemId::COINS.id(), 5)?)
                        {
                            return Ok(());
                        }
                        for i in 0..2 {
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ONION.id())?))?;
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                        rune_script::mes(cx, &["she takes a yellow bottle from nowhere and hands it to you"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::give(cx, ItemId::YELLOWDYE.id(), 1)?;
                    }
                } else if menu4 == 1 {
                    rune_script::say(cx, &["I don't think I have all the ingredients yet"]).await?;
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::DONT_HAVE)).await?;
                } else if menu4 == 2 {
                    rune_script::say(cx, &["I can do without dye at that price"]).await?;
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::WITHOUT_DYE)).await?;
                }
            }
            Aggie::RED_DYE => {
                rune_script::npcsay(cx, &["3 lots of Red berries, and 5 coins, to you"]).await?;
                let menu3: i32 = rune_script::multi_bool_strs(
                    cx,
                    false,
                    &[
                        "Okay, make me some red dye please",
                        "I don't think I have all the ingredients yet",
                        "I can do without dye at that price",
                    ],
                )
                .await?;
                //do not send over
                if menu3 == 0 {
                    if !rune_script::ifheld(cx, ItemId::REDBERRIES.id(), 3)? {
                        rune_script::mes(cx, &["You don't have enough berries to make the red dye!"])?;
                        rune_script::delay(cx, 3).await?;
                    } else if !rune_script::ifheld(cx, ItemId::COINS.id(), 5)? {
                        rune_script::mes(cx, &["You don't have enough coins to pay for the dye!"])?;
                        rune_script::delay(cx, 3).await?;
                    } else {
                        rune_script::say(cx, &["Okay, make me some red dye please"]).await?;
                        rune_script::mes(cx, &["You hand the berries and payment to Aggie"])?;
                        rune_script::delay(cx, 3).await?;
                        // The berries or the coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if (!rune_script::ifheld(cx, ItemId::REDBERRIES.id(), 3)?)
                            || (!rune_script::ifheld(cx, ItemId::COINS.id(), 5)?)
                        {
                            return Ok(());
                        }
                        for i in 0..3 {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::REDBERRIES.id())?))?;
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                        rune_script::mes(cx, &["she takes a red bottle from nowhere and hands it to you"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::give(cx, ItemId::REDDYE.id(), 1)?;
                    }
                } else if menu3 == 1 {
                    rune_script::say(cx, &["I don't think I have all the ingredients yet"]).await?;
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::DONT_HAVE)).await?;
                } else if menu3 == 2 {
                    rune_script::say(cx, &["I can do without dye at that price"]).await?;
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::WITHOUT_DYE)).await?;
                }
            }
            Aggie::BLUE_DYE => {
                rune_script::npcsay(cx, &["2 woad leaves, and 5 coins, to you"]).await?;
                let menu6: i32 = rune_script::multi_bool_strs(
                    cx,
                    false,
                    &[
                        "Okay, make me some blue dye please",
                        "I don't think I have all the ingredients yet",
                        "I can do without dye at that price",
                    ],
                )
                .await?;
                //do not send over
                if menu6 == 0 {
                    if !rune_script::ifheld(cx, ItemId::WOAD_LEAF.id(), 2)? {
                        rune_script::mes(cx, &["You don't have enough woad leaves to make the blue dye!"])?;
                        rune_script::delay(cx, 3).await?;
                    } else if !rune_script::ifheld(cx, ItemId::COINS.id(), 5)? {
                        rune_script::mes(cx, &["You don't have enough coins to pay for the dye!"])?;
                        rune_script::delay(cx, 3).await?;
                    } else {
                        rune_script::say(cx, &["Okay, make me some blue dye please"]).await?;
                        rune_script::mes(cx, &["You hand the woad leaves and payment to Aggie"])?;
                        rune_script::delay(cx, 3).await?;
                        // The woad leaves or the coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if (!rune_script::ifheld(cx, ItemId::WOAD_LEAF.id(), 2)?)
                            || (!rune_script::ifheld(cx, ItemId::COINS.id(), 5)?)
                        {
                            return Ok(());
                        }
                        for i in 0..2 {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::WOAD_LEAF.id())?))?;
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                        rune_script::mes(cx, &["she takes a blue bottle from nowhere and hands it to you"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::give(cx, ItemId::BLUEDYE.id(), 1)?;
                    }
                } else if menu6 == 1 {
                    rune_script::say(cx, &["I don't think I have all the ingredients yet"]).await?;
                    rune_script::say(cx, &["Where on earth am I meant to find woad leaves?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "I'm not entirely sure",
                            "I used to go and nab the stuff from the public gardens in Falador",
                            "It hasn't been growing there recently though",
                        ],
                    )
                    .await?;
                } else if menu6 == 2 {
                    rune_script::say(cx, &["I can do without dye at that price"]).await?;
                    Box::pin(Aggie::aggie_dialogue(cx, player, npc, Aggie::WITHOUT_DYE)).await?;
                }
            }
            Aggie::DONT_HAVE => {
                rune_script::npcsay(
                    cx,
                    &["You know what you need to get now, come back when you have them", "goodbye for now"],
                )
                .await?;
            }
            Aggie::WITHOUT_DYE => {
                rune_script::npcsay(
                    cx,
                    &["Thats your choice, but I would think you have killed for less", "I can see it in your eyes"],
                )
                .await?;
            }
            Aggie::HAPPY => {
                rune_script::npcsay(
                    cx,
                    &["You are easily pleased with yourself then", "when you need dyes, come to me"],
                )
                .await?;
            }
            Aggie::OGRE_EARS => {
                PeelingTheOnion::make_another_clay(cx, player, npc, true).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn mice_to_meet_you(&self, cx: &Cx, player: Player, npc: Npc, queststate: i32) -> Result<()> {
        if !rune_script::ifheld(cx, ItemId::EAK_THE_MOUSE.id(), 1)? {
            rune_script::mes(cx, &["Oh no! You seem to have lost Eak!"])?;
            // TODO: hmm
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["Maybe you should go back to Hetty"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["And see if she knows where to find them"])?;
            return Ok(());
        }
        match queststate {
            MiceQuestStates::EAK_IS_IMMORTAL => {
                if player.get_cache(cx)?.has_key(cx, Some("aggie_met_eak_earlier"))? {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I don't know Death very well",
                            "So you had ought to go see if there's anything you can find",
                            "at their place to figure out why he's bumming around Varrock.",
                        ],
                    )
                    .await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: Okej then, thanks"])?;
                } else {
                    rune_script::npcsay(cx, &["What can I help you with?"]).await?;
                    rune_script::mes(cx, &["Before you can open your mouth, Eak starts talking"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: Hello!"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(
                        cx,
                        &["@yel@Eak the Mouse: Betty told us to come to you for ideas on how to get Death"],
                    )?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: to stop killing all the rats"])?;
                    rune_script::delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("aggie_met_eak_earlier"), true)?;
                    rune_script::npcsay(cx, &["Oh, yes, I can see that you have indeed met Betty."]).await?;
                    rune_script::npcsay(cx, &["And Hetty too it smells like."]).await?;
                    rune_script::npcsay(cx, &["Well. I would love if you were able to help us get"]).await?;
                    rune_script::npcsay(cx, &["a good supply of Rat tails again."]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "But I don't know Death very well.",
                            "So you had ought to go see if there's anything you can find",
                            "at their place to figure out why he's bumming around Varrock.",
                        ],
                    )
                    .await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: Okej then, thanks"])?;
                }
                return Ok(());
            }
            MiceQuestStates::EAK_HAS_COMPLETED_RECON => {
                rune_script::mes(cx, &["Surely, you're at least a little curious about what Eak has to say?"])?;
                return Ok(());
            }
            MiceQuestStates::EAK_HAS_TOLD_PLAYER_RECON_INFO => {
                rune_script::npcsay(cx, &["Hello, my precious", "How can I help you"]).await?;
                rune_script::mes(cx, &["Before you can open your mouth, Eak starts talking"])?;
                rune_script::delay(cx, 3).await?;
                rune_script::mes(cx, &["@yel@Eak the Mouse: Betty said that we should come to you"])?;
                rune_script::delay(cx, 3).await?;
                rune_script::mes(cx, &["@yel@Eak the Mouse: once we gathered some information on Death"])?;
                rune_script::delay(cx, 3).await?;
                if player.get_cache(cx)?.has_key(cx, Some("aggie_met_eak_earlier"))? {
                    rune_script::npcsay(cx, &["Yes indeed, my cute little friend", "Tell me what you found"]).await?;
                } else {
                    rune_script::npcsay(cx, &["Oh, yes, I can see that you have indeed met Betty."]).await?;
                    rune_script::npcsay(cx, &["And Hetty too it smells like"]).await?;
                    rune_script::npcsay(cx, &["Well. I would love if you were able to help us get"]).await?;
                    rune_script::npcsay(cx, &["a good supply of Rat tails again."]).await?;
                    rune_script::npcsay(cx, &["So then, my cute little friend,", "Tell me what you found"]).await?;
                }
                rune_script::mes(cx, &["Eak tells Aggie about the pumpkins and the bills"])?;
                rune_script::delay(cx, 3).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "I see",
                        "Well, it sounds to me like Death has hit a rough spot in life.",
                        "He used to live in a great mansion with his parents",
                        "But it seems like he's had to downsize",
                        "So he moved to the Varrock slums",
                        "And for whatever reason, started killing all the rodents",
                    ],
                )
                .await?;
                rune_script::mes(cx, &["Aggie thinks hard for a few moments"])?;
                rune_script::delay(cx, 3).await?;
                rune_script::npcsay(cx, &["There were a lot of pumpkins you say, Eak?"]).await?;
                rune_script::mes(cx, &["@yel@Eak the Mouse: Yes, those seemed to be some of his only possessions"])?;
                rune_script::delay(cx, 3).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "I've got it! What if you convinced Death to start selling pumpkin pies",
                        "That way he can make enough money to move out of the slums",
                        "We should whip one up so that we can pitch the idea to him",
                    ],
                )
                .await?;
                let option: i32 =
                    rune_script::multi(cx, &["Here it comes", "Alright, I'll go get the ingredients"]).await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(cx, &["Here what comes?"]).await?;
                    rune_script::say(cx, &["You're going to ask me to go and get the ingredients to make the pie"])
                        .await?;
                }
                rune_script::npcsay(
                    cx,
                    &["Oh I don't need you to do that", "As luck would have it, I just got done making one"],
                )
                .await?;
                rune_script::mes(cx, &["Aggie hands you a pumpkin pie"])?;
                rune_script::give(cx, ItemId::PUMPKIN_PIE.id(), 1)?;
                rune_script::delay(cx, 3).await?;
                rune_script::npcsay(
                    cx,
                    &["Take that on over to Death", "See if you can convince him to leave", "And don't eat it!"],
                )
                .await?;
                rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::AGGIE_HAS_GIVEN_PIE)?;
                rune_script::setvar(cx, "pumpkin_pies_given", 1)?;
                return Ok(());
            }
            MiceQuestStates::AGGIE_HAS_GIVEN_PIE => {
                if rune_script::ifheld(cx, ItemId::PUMPKIN_PIE.id(), 1)? {
                    rune_script::npcsay(cx, &["Take that on over to Death now, my dear", "Don't doddle"]).await?;
                } else {
                    let pies_given: i32 = player.get_cache(cx)?.get_int(cx, "pumpkin_pies_given")?;
                    if pies_given < 3 {
                        rune_script::say(cx, &["I accidentally lost the pie"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Lost it?!",
                                "You mean ate it, I'm sure!",
                                "Here, take another one",
                                "But don't lose it!",
                                "Pumpkins don't grow on trees, you know",
                            ],
                        )
                        .await?;
                        rune_script::give(cx, ItemId::PUMPKIN_PIE.id(), 1)?;
                        rune_script::setvar(cx, "pumpkin_pies_given", pies_given + 1)?;
                    } else if pies_given == 3 {
                        rune_script::say(cx, &["I accidentally lost the pie"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Lost it?!",
                                "Look, I'm not stupid.",
                                "I know what game you're playing.",
                                "The pies are great, but if you've lost this many of them",
                                "I really feel like you're just taking advantage of me",
                            ],
                        )
                        .await?;
                        rune_script::say(cx, &["No... I lost it..."]).await?;
                        rune_script::npcsay(cx, &["Look, this is your last one."]).await?;
                        rune_script::npcsay(cx, &["DO NOT LOSE IT."]).await?;
                        rune_script::give(cx, ItemId::PUMPKIN_PIE.id(), 1)?;
                        rune_script::setvar(cx, "pumpkin_pies_given", pies_given + 1)?;
                    } else {
                        rune_script::say(cx, &["I accidentally lost the pie"]).await?;
                        rune_script::npcsay(cx, &["No more freebies."]).await?;
                        if ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                            && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?)
                            && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PUMPKIN.id())?)
                            && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PIE_SHELL.id())?
                        {
                            rune_script::say(cx, &["But I have the ingredients to make another..."]).await?;
                            // The ingredients may be gone by the end of the line, a deliberate deviation (design §2, U179).
                            if (((!rune_script::ifheld(cx, ItemId::EGG.id(), 1)?)
                                || (!rune_script::ifheld(cx, ItemId::MILK.id(), 1)?))
                                || (!rune_script::ifheld(cx, ItemId::PUMPKIN.id(), 1)?))
                                || (!rune_script::ifheld(cx, ItemId::PIE_SHELL.id(), 1)?)
                            {
                                return Ok(());
                            }
                            if (((player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EGG.id())?))?
                                > ((-1) as i64))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?
                                    > ((-1) as i64)))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PUMPKIN.id())?))?
                                    > ((-1) as i64)))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PIE_SHELL.id())?))?
                                    > ((-1) as i64))
                            {
                                rune_script::mes(
                                    cx,
                                    &["Aggie waves her hands about, and all the ingredients merge together"],
                                )?;
                                rune_script::delay(cx, 3).await?;
                                rune_script::give(cx, ItemId::PUMPKIN_PIE.id(), 1)?;
                                rune_script::npcsay(cx, &["Get out of my sight."]).await?;
                                rune_script::npcsay(cx, &["You're lucky you're not a frog right now."]).await?;
                                rune_script::setvar(cx, "pumpkin_pies_given", pies_given + 1)?;
                            }
                        } else if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::POT_OF_FLOUR.id(),
                            Some(false),
                        )? {
                            rune_script::mes(
                                cx,
                                &["Aggie waves her hands near you, and you seem to have lost some flour"],
                            )?;
                            rune_script::delay(cx, 3).await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                            rune_script::npcsay(
                                cx,
                                &["Thankyou for your kind present of flour", "I am sure you never meant to insult me"],
                            )
                            .await?;
                        } else {
                            rune_script::npcsay(cx, &["I told you not to lose another one"]).await?;
                            rune_script::npcsay(cx, &["And you did."]).await?;
                            rune_script::mes(cx, &["Aggie seems to think a moment"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "If you bring me a Pumpkin, a pieshell, an egg, and a bucket of Milk",
                                    "I can maybe work something out.",
                                ],
                            )
                            .await?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Aggie {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if PeelingTheOnion::aggie_has_dialogue(cx, player)? {
                PeelingTheOnion::aggie_dialogue(cx, player, npc).await?;
                return Ok(());
            }
            if nn(&config(cx)?)?.mice_to_meet_you_event(cx)?
                && player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?
            {
                let queststate: i32 = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
                if (queststate >= MiceQuestStates::EAK_IS_IMMORTAL)
                    && (queststate <= MiceQuestStates::AGGIE_HAS_GIVEN_PIE)
                {
                    self.mice_to_meet_you(cx, player, npc, queststate).await?;
                    return Ok(());
                }
            }
            Aggie::aggie_dialogue(cx, player, npc, -1).await?;
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::AGGIE.id());
    }
}
