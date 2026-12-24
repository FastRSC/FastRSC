// Translated from fastrsc/content/plugins/authentic/quests/members/ScorpionCatcher.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delnpc;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct ScorpionCatcher {
    me: Weak<ScorpionCatcher>,
}
impl ScorpionCatcher {
    pub fn new(cx: &Cx) -> Result<Rc<ScorpionCatcher>> {
        Ok(Rc::new_cyclic(|me| ScorpionCatcher { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ScorpionCatcher> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn seer_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 | -1 => {
                    Box::pin(self.seer_dialogue(cx, player, n, SEER_NPC::PRIMARY_DIALOGUE)).await?;
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["Many greetings"]).await?;
                    let first: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "I need to locate some scorpions",
                            "Your friend Thormac sent me to speak to you",
                            "I seek knowledge and power",
                        ],
                    )
                    .await?;
                    if first == 0 {
                        Box::pin(self.seer_dialogue(cx, player, n, SEER_NPC::LOCATE_SCORPIONS)).await?;
                    } else if first == 1 {
                        npcsay(cx, Some(player), Some(n), &["What does the old fellow want"]).await?;
                        say(cx, Some(player), Some(n), &["He's lost his valuable lesser kharid scorpions"]).await?;
                        Box::pin(self.seer_dialogue(cx, player, n, SEER_NPC::LOCATE_SCORPIONS)).await?;
                    } else if first == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Knowledge comes from experience, power comes from battleaxes"],
                        )
                        .await?;
                    }
                }
                2 => {
                    // Still needs first scorpion
                    if (((!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_ONE.id(),
                        Some(false),
                    )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_ONE_TWO.id(),
                        Some(false),
                    )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_ONE_TWO_THREE.id(),
                        Some(false),
                    )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_ONE_THREE.id(),
                        Some(false),
                    )?) {
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCORPION_CAGE_NONE.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["I need to locate some scorpions"]).await?;
                            Box::pin(self.seer_dialogue(cx, player, n, SEER_NPC::LOCATE_SCORPIONS)).await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["Many greetings"]).await?;
                            say(cx, Some(player), Some(n), &["Where did you say that scorpion was again?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Let me look into my looking glass"]).await?;
                            mes(cx, &["The seer produces a small mirror"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The seer gazes into the mirror"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The seer smoothes his hair with his hand"])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I can see a scorpion that you seek",
                                    "It would appear to be near some  nasty looking spiders",
                                    "I can see two coffins there as well",
                                    "The scorpion seems to be going through some crack in the wall",
                                    "He's gone into some sort of secret room",
                                    "Well see if you can find that scorpion then",
                                    "And I'll try and get you some information on the others",
                                ],
                            )
                            .await?;
                        }
                    } else {
                        // Still needs second scorpion
                        if (((!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCORPION_CAGE_TWO.id(),
                            Some(false),
                        )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCORPION_CAGE_ONE_TWO.id(),
                            Some(false),
                        )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCORPION_CAGE_TWO_THREE.id(),
                            Some(false),
                        )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCORPION_CAGE_ONE_TWO_THREE.id(),
                            Some(false),
                        )?) {
                            say(cx, Some(player), Some(n), &["Hi I have retrieved the scorpion from near the spiders"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well I've checked my looking glass",
                                    "There seems to be a kharid scorpion in a village full of  axe wielding warriors",
                                    "One of the warriors there, dressed mainly in black has picked it up",
                                    "That's all I can tell you about that scorpion",
                                ],
                            )
                            .await?;
                        } else {
                            // Still needs third scorpion
                            if (((!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SCORPION_CAGE_THREE.id(),
                                Some(false),
                            )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SCORPION_CAGE_ONE_THREE.id(),
                                Some(false),
                            )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SCORPION_CAGE_TWO_THREE.id(),
                                Some(false),
                            )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SCORPION_CAGE_ONE_TWO_THREE.id(),
                                Some(false),
                            )?) {
                                npcsay(cx, Some(player), Some(n), &["Many greetings"]).await?;
                                say(cx, Some(player), Some(n), &["I have retrieved a second scoprion"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "That's lucky because I've got some information on the last scorpion for you",
                                        "It seems to be in some sort of upstairs room",
                                        "There seems to be some sort of brown clothing lying on the floor",
                                    ],
                                )
                                .await?;
                            } else {
                                Box::pin(self.seer_dialogue(cx, player, n, SEER_NPC::PRIMARY_DIALOGUE)).await?;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        match c_id {
            SEER_NPC::LOCATE_SCORPIONS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well you have come to the right place",
                        "I am a master of animal detection",
                        "Do you need to locate any particular scorpion",
                        "Scorpions are a creature somewhat in abundance",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["I'm looking for some lesser kharid scorpions", "They belong to Thormac the sorceror"],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["Let me look into my looking glass"]).await?;
                mes(cx, &["The seer produces a small mirror"])?;
                delay(cx, 3).await?;
                mes(cx, &["The seer gazes into the mirror"])?;
                delay(cx, 3).await?;
                mes(cx, &["The seer smoothes his hair with his hand"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I can see a scorpion that you seek",
                        "It would appear to be near some  nasty looking spiders",
                        "I can see two coffins there as well",
                        "The scorpion seems to be going through some crack in the wall",
                        "He's gone into some sort of secret room",
                        "Well see if you can find that scorpion then",
                        "And I'll try and get you some information on the others",
                    ],
                )
                .await?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                }
            }
            SEER_NPC::PRIMARY_DIALOGUE => {
                // OG post-quest doesn't say this and jumps directly to menu
                if player.get_quest_stage_quest_interface(cx, self.rc())? != (-1) {
                    npcsay(cx, Some(player), Some(n), &["Many greetings"]).await?;
                }
                let menu: i32 = multi(cx, player, Some(n), &["Many greetings", "I seek knowledge and power"]).await?;
                if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Knowledge comes from experience, power comes from battleaxes"],
                    )
                    .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn velrak_dialogue(&self, cx: &Cx, player: Player, n: Npc, mut choice: i32) -> Result<()> {
        if choice == (-1) {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DUSTY_KEY.id(), Some(false))? {
                say(cx, Some(player), Some(n), &["Are you still here?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Yes, I'm still plucking up courage", "To run out past those black knights"],
                )
                .await?;
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Thankyou for rescuing me", "It isn't comfy in this cell"]).await?;
            choice =
                multi(cx, player, Some(n), &["So do you know anywhere good to explore?", "Do I get a reward?"]).await?;
            if choice > (-1) {
                Box::pin(self.velrak_dialogue(cx, player, n, choice)).await?;
            }
        } else if choice == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Well this dungeon was quite good to explore",
                    "Till I got captured",
                    "I got given a key to an inner part of this dungeon",
                    "By a mysterious cloaked stranger",
                    "It's rather to tough for me to get that far though",
                    "I keep getting captured",
                    "Would you like to give it a go",
                ],
            )
            .await?;
            choice = multi(cx, player, Some(n), &["Yes please", "No it's to dangerous for me too"]).await?;
            if choice == 0 {
                mes(cx, &["Velrak reaches inside his boot and passes you a key"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::DUSTY_KEY.id(), 1)?;
            }
        } else if choice == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Well not really the black knights took all my stuff before throwing me in here"],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn thormac_dialogue(&self, cx: &Cx, player: Player, n: Npc, mut choice: i32) -> Result<()> {
        if choice == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Hello I am Thormac the sorceror", "I don't suppose you could be of assistance to me?"],
                    )
                    .await?;
                    let first: i32 =
                        multi(cx, player, Some(n), &["What do you need assistance with?", "I'm a little busy"]).await?;
                    if first == 0 {
                        Box::pin(self.thormac_dialogue(cx, player, n, 0)).await?;
                    }
                }
                1 | 2 => {
                    npcsay(cx, Some(player), Some(n), &["How goes your quest?"]).await?;
                    if (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_NONE.id(),
                        Some(false),
                    )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_ONE_TWO_THREE.id(),
                        Some(false),
                    )?) {
                        // No empty cage, no full cage
                        let menu: i32 =
                            multi(cx, player, Some(n), &["I've lost my cage", "I've not caught all the scorpions yet"])
                                .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Ok here is another cage", "You're almost as bad at loosing things as me"],
                            )
                            .await?;
                            give(cx, Some(player), ItemId::SCORPION_CAGE_NONE.id(), 1)?;
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Well remember, go speak to the seers north of here if you need any help"],
                            )
                            .await?;
                        }
                    } else if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_ONE_TWO_THREE.id(),
                        Some(false),
                    )? {
                        // full cage
                        say(cx, Some(player), Some(n), &["I have retrieved all your scorpions"]).await?;
                        npcsay(cx, Some(player), Some(n), &["aha my little scorpions home at last"]).await?;
                        // The cage may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::SCORPION_CAGE_ONE_TWO_THREE.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::SCORPION_CATCHER)
                            .await?;
                    } else {
                        say(cx, Some(player), Some(n), &["I've not caught all the scorpions yet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well remember, go speak to the seers north of here if you need any help"],
                        )
                        .await?;
                    }
                }
                -1 => {
                    if (nn(&config(cx)?)?.want_combat_odyssey(cx)?
                        && (CombatOdyssey::get_current_tier(cx, player)? == 1))
                        && CombatOdyssey::is_tier_completed(cx, player)?
                    {
                        if CombatOdyssey::biggum_missing(cx).await? {
                            return Ok(());
                        }
                        let new_tier: i32 = 2;
                        CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello adventurer",
                                "I suppose you're here on Radimus' mission?",
                                "I have not forgotten your help in the past, and I wish you luck",
                                "Radimus has asked me to send you to kill the following",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                .get_tasks_and_counts(cx)?
                                .to_vec(),
                        )
                        .await?;
                        CombatOdyssey::biggum_say(
                            cx,
                            player,
                            arr![Some("Biggum keep track! Biggum help human!".to_string()),],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "...",
                                "A most peculiar friend you have there",
                                "Once done, you may seek out the ogre, Grew",
                                "He will send you on the next part of this bizarre quest",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["Thankyou for rescuing my scorpions"]).await?;
                    let four: i32 =
                        multi(cx, player, Some(n), &["That's ok", "You said you'd enchant my battlestaff for me"])
                            .await?;
                    if four == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes it'll cost you 40000 coins for the materials needed mind you",
                                "Which sort of staff did you want enchanting?",
                            ],
                        )
                        .await?;
                        let five: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "Battlestaff of fire",
                                "battlestaff of water",
                                "battlestaff of air",
                                "battlestaff of earth",
                                "I won't bother yet actually",
                            ],
                        )
                        .await?;
                        //do not send over
                        if five == 0 {
                            say(cx, Some(player), Some(n), &["battlestaff of fire please"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BATTLESTAFF_OF_FIRE.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["I don't have a battlestaff of fire yet though"])
                                    .await?;
                                return Ok(());
                            }
                            if !ifheld(cx, player, ItemId::COINS.id(), 40000)? {
                                say(cx, Some(player), Some(n), &["I'll just get the money for you"]).await?;
                                return Ok(());
                            }
                            if (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 40000)?))?
                                != ((-1) as i64))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::BATTLESTAFF_OF_FIRE.id())?))?
                                    != ((-1) as i64))
                            {
                                give(cx, Some(player), ItemId::ENCHANTED_BATTLESTAFF_OF_FIRE.id(), 1)?;
                                player.message(cx, Some("Thormac enchants your staff"))?;
                            }
                        } else if five == 1 {
                            say(cx, Some(player), Some(n), &["battlestaff of water please"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BATTLESTAFF_OF_WATER.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["I don't have a battlestaff of water yet though"])
                                    .await?;
                                return Ok(());
                            }
                            if !ifheld(cx, player, ItemId::COINS.id(), 40000)? {
                                say(cx, Some(player), Some(n), &["I'll just get the money for you"]).await?;
                                return Ok(());
                            }
                            if (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 40000)?))?
                                != ((-1) as i64))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::BATTLESTAFF_OF_WATER.id())?))?
                                    != ((-1) as i64))
                            {
                                give(cx, Some(player), ItemId::ENCHANTED_BATTLESTAFF_OF_WATER.id(), 1)?;
                                player.message(cx, Some("Thormac enchants your staff"))?;
                            }
                        } else if five == 2 {
                            say(cx, Some(player), Some(n), &["battlestaff of air please"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BATTLESTAFF_OF_AIR.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["I don't have a battlestaff of air yet though"])
                                    .await?;
                                return Ok(());
                            }
                            if !ifheld(cx, player, ItemId::COINS.id(), 40000)? {
                                say(cx, Some(player), Some(n), &["I'll just get the money for you"]).await?;
                                return Ok(());
                            }
                            if (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 40000)?))?
                                != ((-1) as i64))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::BATTLESTAFF_OF_AIR.id())?))?
                                    != ((-1) as i64))
                            {
                                give(cx, Some(player), ItemId::ENCHANTED_BATTLESTAFF_OF_AIR.id(), 1)?;
                                player.message(cx, Some("Thormac enchants your staff"))?;
                            }
                        } else if five == 3 {
                            say(cx, Some(player), Some(n), &["battlestaff of earth please"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BATTLESTAFF_OF_EARTH.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["I don't have a battlestaff of earth yet though"])
                                    .await?;
                                return Ok(());
                            }
                            if !ifheld(cx, player, ItemId::COINS.id(), 40000)? {
                                say(cx, Some(player), Some(n), &["I'll just get the money for you"]).await?;
                                return Ok(());
                            }
                            if (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 40000)?))?
                                != ((-1) as i64))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::BATTLESTAFF_OF_EARTH.id())?))?
                                    != ((-1) as i64))
                            {
                                give(cx, Some(player), ItemId::ENCHANTED_BATTLESTAFF_OF_EARTH.id(), 1)?;
                                player.message(cx, Some("Thormac enchants your staff"))?;
                            }
                        } else if five == 4 {
                            say(cx, Some(player), Some(n), &["I won't bother yet actually"]).await?;
                        }
                    }
                }
                _ => {}
            }
        } else {
            // What do you need assistance with?
            if choice == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I've lost my pet scorpions",
                        "They're lesser kharid scorpions, a very rare breed",
                        "I left there cage door open",
                        "now I don't know where they have gone",
                        "There's 3 of them and they're quick little beasties",
                        "They're all over runescape",
                    ],
                )
                .await?;
                choice = multi(
                    cx,
                    player,
                    Some(n),
                    &["So how would I go about catching them then?", "What's in it for me?", "I'm not interested then"],
                )
                .await?;
                if choice == 0 {
                    Box::pin(self.thormac_dialogue(cx, player, n, 1)).await?;
                } else if choice == 1 {
                    Box::pin(self.thormac_dialogue(cx, player, n, 2)).await?;
                } else if choice == 2 {
                    npcsay(cx, Some(player), Some(n), &["Blast, I suppose I will have to have find someone else then"])
                        .await?;
                }
            } else {
                // So how would I go about catching them then?
                if choice == 1 {
                    if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SCORPION_CAGE_NONE.id(),
                        Some(false),
                    )? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well I have a scorpion cage here", "Which you can use to catch them in"],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::SCORPION_CAGE_NONE.id(), 1)?;
                        mes(cx, &["Thormac gives you a cage"])?;
                        delay(cx, 3).await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well you have that scorpion cage I gave you", "Which you can use to catch them in"],
                        )
                        .await?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "If you go up to the village of seers to the north of here",
                            "One of them will be able to tell you where the scorpions are now",
                        ],
                    )
                    .await?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?; // STARTED QUEST
                    }
                    choice = multi(cx, player, Some(n), &["What's in it for me?", "Ok I will do it then"]).await?;
                    if choice == 0 {
                        Box::pin(self.thormac_dialogue(cx, player, n, 2)).await?;
                    }
                } else {
                    // What's in it for me?
                    if choice == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well I suppose I can aid you with my skills as a staff sorcerer",
                                "Most the battlestaffs around here are pretty puny",
                                "I can beef them up for you a bit",
                            ],
                        )
                        .await?;
                        choice = multi(
                            cx,
                            player,
                            Some(n),
                            &["So how would I go about catching them then?", "Ok I will do it then"],
                        )
                        .await?;
                        if choice == 0 {
                            Box::pin(self.thormac_dialogue(cx, player, n, 1)).await?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
impl QuestInterface for ScorpionCatcher {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::SCORPION_CATCHER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Scorpion catcher (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.scorpion_catcher.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the scorpion catcher quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.scorpion_catcher.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for ScorpionCatcher {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 87) && (obj.get_y(cx)? == 3353));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == 87) && (obj.get_y(cx)? == 3353))
                && (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
            {
                do_door(cx, obj, player)?;
                player.message(cx, Some("You just went through a secret door"))?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for ScorpionCatcher {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::THORMAC_THE_SORCEROR.id()) || (n.get_id(cx)? == NpcId::SEER.id()))
            || (n.get_id(cx)? == NpcId::VELRAK_THE_EXPLORER.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SEER.id() {
                self.seer_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::VELRAK_THE_EXPLORER.id() {
                self.velrak_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::THORMAC_THE_SORCEROR.id() {
                self.thormac_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for ScorpionCatcher {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((((obj.get_id(cx)? == 83) && (obj.get_y(cx)? == 3428))
            && (item.get_catalog_id(cx)? == ItemId::JAIL_KEYS.id()))
            || (((obj.get_id(cx)? == 83) && (obj.get_y(cx)? == 3425))
                && (item.get_catalog_id(cx)? == ItemId::JAIL_KEYS.id())))
            || (((obj.get_id(cx)? == 84) && (obj.get_y(cx)? == 3353))
                && (item.get_catalog_id(cx)? == ItemId::DUSTY_KEY.id())));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            /*
             * Velrak cell door
             */
            if ((obj.get_id(cx)? == 83) && (obj.get_y(cx)? == 3428))
                && (item.get_catalog_id(cx)? == ItemId::JAIL_KEYS.id())
            {
                thinkbubble(cx, Some(item))?;
                do_door(cx, obj, player)?;
            }
            /*
             * Below door infront of Velrak cell has nothing todo with quest or
             * anything important at all - replicated it anyway.
             */
            if ((obj.get_id(cx)? == 83) && (obj.get_y(cx)? == 3425))
                && (item.get_catalog_id(cx)? == ItemId::JAIL_KEYS.id())
            {
                thinkbubble(cx, Some(item))?;
                do_door(cx, obj, player)?;
            }
            /*
             * Dusty key door into blue dragons lair in Taverly dungeon
             */
            if ((obj.get_id(cx)? == 84) && (obj.get_y(cx)? == 3353))
                && (item.get_catalog_id(cx)? == ItemId::DUSTY_KEY.id())
            {
                thinkbubble(cx, Some(item))?;
                do_door(cx, obj, player)?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for ScorpionCatcher {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, i: Item) -> Result<bool> {
        let cage_id: i32 = i.get_catalog_id(cx)?;
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, cage_id)? <= 0 {
            return Ok(false);
        }
        if ((((n.get_id(cx)? == NpcId::KHARID_SCORPION_TAVERLEY.id()) && (cage_id != ItemId::SCORPION_CAGE_ONE.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO_THREE.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO_THREE.id())
        {
            // First Scorpion (Taverly)
            return Ok(true);
        } else if ((((n.get_id(cx)? == NpcId::KHARID_SCORPION_BARBARIAN.id())
            && (cage_id != ItemId::SCORPION_CAGE_TWO.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO.id()))
            && (cage_id != ItemId::SCORPION_CAGE_TWO_THREE.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO_THREE.id())
        {
            // Second Scorpion (Barbarian)
            return Ok(true);
        } else if ((((n.get_id(cx)? == NpcId::KHARID_SCORPION_MONASTERY.id())
            && (cage_id != ItemId::SCORPION_CAGE_THREE.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO_THREE.id()))
            && (cage_id != ItemId::SCORPION_CAGE_TWO_THREE.id()))
            && (cage_id != ItemId::SCORPION_CAGE_ONE_TWO_THREE.id())
        {
            // Third Scorpion (Monastery)
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, i: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                let cages: List<i32> = List::from_vec(
                    list![
                        ItemId::SCORPION_CAGE_NONE.id(),
                        ItemId::SCORPION_CAGE_ONE.id(),
                        ItemId::SCORPION_CAGE_TWO.id(),
                        ItemId::SCORPION_CAGE_THREE.id(),
                        ItemId::SCORPION_CAGE_ONE_TWO.id(),
                        ItemId::SCORPION_CAGE_ONE_THREE.id(),
                        ItemId::SCORPION_CAGE_TWO_THREE.id(),
                    ]
                    .to_vec(),
                );
                let item_id: i32 = i.get_catalog_id(cx)?;
                if !cages.contains(&item_id) {
                    player.message(cx, Some("Nothing interesting happens"))?;
                    return Ok(());
                }
                let mut to_remove: i32 = ItemId::NOTHING.id();
                let mut to_add: i32 = ItemId::NOTHING.id();
                // Taverly scorpion
                if n.get_id(cx)? == NpcId::KHARID_SCORPION_TAVERLEY.id() {
                    match ItemId::get_by_id(cx, item_id)? {
                        ItemId::SCORPION_CAGE_NONE => {
                            to_remove = item_id;
                            to_add = ItemId::SCORPION_CAGE_ONE.id();
                        }
                        ItemId::SCORPION_CAGE_TWO => {
                            to_remove = item_id;
                            to_add = ItemId::SCORPION_CAGE_ONE_TWO.id();
                        }
                        ItemId::SCORPION_CAGE_THREE => {
                            to_remove = item_id;
                            to_add = ItemId::SCORPION_CAGE_ONE_THREE.id();
                        }
                        ItemId::SCORPION_CAGE_TWO_THREE => {
                            to_remove = item_id;
                            to_add = ItemId::SCORPION_CAGE_ONE_TWO_THREE.id();
                        }
                        _ => {}
                    }
                } else {
                    // Barbarian scorpion
                    if n.get_id(cx)? == NpcId::KHARID_SCORPION_BARBARIAN.id() {
                        match ItemId::get_by_id(cx, item_id)? {
                            ItemId::SCORPION_CAGE_NONE => {
                                to_remove = item_id;
                                to_add = ItemId::SCORPION_CAGE_TWO.id();
                            }
                            ItemId::SCORPION_CAGE_ONE => {
                                to_remove = item_id;
                                to_add = ItemId::SCORPION_CAGE_ONE_TWO.id();
                            }
                            ItemId::SCORPION_CAGE_THREE => {
                                to_remove = item_id;
                                to_add = ItemId::SCORPION_CAGE_TWO_THREE.id();
                            }
                            ItemId::SCORPION_CAGE_ONE_THREE => {
                                to_remove = item_id;
                                to_add = ItemId::SCORPION_CAGE_ONE_TWO_THREE.id();
                            }
                            _ => {}
                        }
                    } else {
                        // Monastery scorpion
                        if n.get_id(cx)? == NpcId::KHARID_SCORPION_MONASTERY.id() {
                            match ItemId::get_by_id(cx, item_id)? {
                                ItemId::SCORPION_CAGE_NONE => {
                                    to_remove = item_id;
                                    to_add = ItemId::SCORPION_CAGE_THREE.id();
                                }
                                ItemId::SCORPION_CAGE_ONE => {
                                    to_remove = item_id;
                                    to_add = ItemId::SCORPION_CAGE_ONE_THREE.id();
                                }
                                ItemId::SCORPION_CAGE_TWO => {
                                    to_remove = item_id;
                                    to_add = ItemId::SCORPION_CAGE_TWO_THREE.id();
                                }
                                ItemId::SCORPION_CAGE_ONE_TWO => {
                                    to_remove = item_id;
                                    to_add = ItemId::SCORPION_CAGE_ONE_TWO_THREE.id();
                                }
                                _ => {}
                            }
                        }
                    }
                }
                player.message(cx, Some("You catch a scorpion"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                if to_remove > (-1) {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, to_remove)?))?;
                }
                if to_add > (-1) {
                    give(cx, Some(player), to_add, 1)?;
                }
                delnpc(cx, Some(n), true)?;
            } else {
                player.message(cx, Some("Talk to Seer before you attempt catching this scorpion"))?;
            }
            Ok(())
        })
    }
}
// items 679 (scorpion1 taverly), 686 (scorpion2 barbarian), 687 (scorpion3 monastery)
pub struct SEER_NPC {
    me: Weak<SEER_NPC>,
}
impl SEER_NPC {
    pub const LOCATE_SCORPIONS: i32 = 0;
    pub const PRIMARY_DIALOGUE: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<SEER_NPC>> {
        Ok(Rc::new_cyclic(|me| SEER_NPC { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SEER_NPC> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
