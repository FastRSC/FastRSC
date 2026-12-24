// Translated from fastrsc/content/plugins/authentic/npcs/lumbridge/Urhney.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::army_of_obscurity::ArmyOfObscurity;

pub struct Urhney {
    me: Weak<Urhney>,
}
impl Urhney {
    pub fn new(cx: &Cx) -> Result<Rc<Urhney>> {
        Ok(Rc::new_cyclic(|me| Urhney { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Urhney> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn repossess_dialog(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Under what grounds?"]).await?;
        let option: i32 = multi(
            cx,
            player,
            Some(n),
            &["Repeated failure on mortgage payments", "I don't know, I just wanted this house"],
        )
        .await?;
        if option == 0 {
            npcsay(cx, Some(player), Some(n), &["I don't have a mortgage", "I built this house myself"]).await?;
            say(
                cx,
                Some(player),
                Some(n),
                &["Sorry I must have got the wrong address", "All the houses look the same around here"],
            )
            .await?;
        } else if option == 1 {
            npcsay(cx, Some(player), Some(n), &["Oh go away and stop wasting my time"]).await?;
        }
        Ok(())
    }
    pub async fn before_amulet_dialog(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["I suppose I'd better talk to you then", "What problems has he got himself into this time?"],
        )
        .await?;
        let option: i32 = multi(
            cx,
            player,
            Some(n),
            &["He's got a ghost haunting his graveyard", "You mean he gets himself into lots of problems?"],
        )
        .await?;
        if option == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Oh the silly fool",
                    "I leave town for just five months",
                    "and already he can't manage",
                    "Sigh",
                    "Well I can't go back and exorcise it",
                    "I vowed not to leave this place",
                    "Until I had done a full two years of prayer and meditation",
                    "Tell you what I can do though",
                    "Take this amulet",
                ],
            )
            .await?;
            mes(cx, &["Father Urhney hands you an amulet"])?;
            delay(cx, 3).await?;
            give(cx, Some(player), ItemId::AMULET_OF_GHOSTSPEAK.id(), 1)?; // AMULET OF GHOST SPEAK.
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "It is an amulet of Ghostspeak",
                    "So called because when you wear it you can speak to ghosts",
                    "A lot of ghosts are doomed to be ghosts",
                    "Because they have left some task uncompleted",
                    "Maybe if you know what this task is",
                    "You can get rid of the ghost",
                    "I'm not making any guarantees mind you",
                    "But it is the best I can do right now",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["Thank you, I'll give it a try"]).await?;
            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST, 2)?;
        } else if option == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Yeah. For example when we were trainee priests",
                    "He kept on getting stuck up bell ropes",
                    "Anyway I don't have time for chitchat",
                    "What's his problem this time?",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["He's got a ghost haunting his graveyard"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Oh the silly fool",
                    "I leave town for just five months",
                    "and already he can't manage",
                    "Sigh",
                    "Well I can't go back and exorcise it",
                    "I vowed not to leave this place",
                    "Until I had done a full two years of prayer and meditation",
                    "Tell you what I can do though",
                    "Take this amulet",
                ],
            )
            .await?;
            mes(cx, &["Father Urhney hands you an amulet"])?;
            delay(cx, 3).await?;
            give(cx, Some(player), ItemId::AMULET_OF_GHOSTSPEAK.id(), 1)?; // AMULET OF GHOST SPEAK.
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "It is an amulet of Ghostspeak",
                    "So called because when you wear it you can speak to ghosts",
                    "A lot of ghosts are doomed to be ghosts",
                    "Because they have left some task uncompleted",
                    "Maybe if you know what this task is",
                    "You can get rid of the ghost",
                    "I'm not making any guarantees mind you",
                    "But it is the best I can do right now",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["Thank you, I'll give it a try"]).await?;
            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST, 2)?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Urhney {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Go away, I'm meditating"]).await?;
            let options: List<String> = List::new();
            let sent_to_talk: String = "Father Aereck sent me to talk to you".to_string();
            let lost_amulet: String = "I've lost the amulet".to_string();
            let thats_friendly: String = "Well that's friendly".to_string();
            let repossess: String = "I've come to repossess your house".to_string();
            let mut army_of_obscurity: String = "Halloween event".to_string();
            let lost_boomstick: String = "I lost the Boomstick".to_string();
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? == 1)
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::AMULET_OF_GHOSTSPEAK.id(), None)?)
            {
                options.add(sent_to_talk.clone());
            } else if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)?
                >= 2)
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::AMULET_OF_GHOSTSPEAK.id(), None)?)
            {
                options.add(lost_amulet.clone());
            }
            options.add(thats_friendly.clone());
            options.add(repossess.clone());
            // Halloween 2024
            if nn(&config(cx)?)?.army_of_obscurity(cx)? {
                let stage: i32 = ArmyOfObscurity::get_stage(cx, player)?;
                if (stage >= ArmyOfObscurity::STAGE_NOT_STARTED)
                    && (stage <= ArmyOfObscurity::STAGE_ATTEMPTED_TO_TAKE_BOOK)
                {
                    army_of_obscurity = "Who is this guy in your house?".to_string();
                    options.add(army_of_obscurity.clone());
                } else if stage == ArmyOfObscurity::STAGE_TOLD_ASH_WORDS_BAD {
                    army_of_obscurity = "Do you know how to get the book".to_string();
                    options.add(army_of_obscurity.clone());
                } else if stage == ArmyOfObscurity::STAGE_GOT_NEW_WORD {
                    army_of_obscurity = "About the enchantment-breaking spell".to_string();
                    options.add(army_of_obscurity.clone());
                } else if stage == ArmyOfObscurity::STAGE_COMPLETED {
                    army_of_obscurity = "Where did Ash go?".to_string();
                    options.add(army_of_obscurity.clone());
                }
            }
            // Recover Boomstick if lost
            if (ArmyOfObscurity::get_stage(cx, player)? == ArmyOfObscurity::STAGE_COMPLETED)
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BOOMSTICK.id())?)
            {
                options.add(lost_boomstick.clone());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if option == (-1) {
                return Ok(());
            } else if options.get(option)? == sent_to_talk.as_str() {
                self.before_amulet_dialog(cx, player, n).await?;
            } else if options.get(option)? == lost_amulet.as_str() {
                mes(cx, &["Father Urhney sighs"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "How careless can you get",
                        "Those things aren't easy to come by you know",
                        "It's a good job I've got a spare",
                    ],
                )
                .await?;
                give(cx, Some(player), ItemId::AMULET_OF_GHOSTSPEAK.id(), 1)?;
                mes(cx, &["Father Urhney hands you an amulet"])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), Some(n), &["Be more careful this time"]).await?;
                say(cx, Some(player), Some(n), &["Ok I'll try to be"]).await?;
            } else if options.get(option)? == thats_friendly.as_str() {
                npcsay(cx, Some(player), Some(n), &["I said go away!"]).await?;
                say(cx, Some(player), Some(n), &["Ok, ok"]).await?;
            } else if options.get(option)? == repossess.as_str() {
                self.repossess_dialog(cx, player, n).await?;
            } else if nn(&config(cx)?)?.army_of_obscurity(cx)? && (options.get(option)? == army_of_obscurity.as_str()) {
                ArmyOfObscurity::father_urhney_dialogue(cx, player, n).await?;
            } else if options.get(option)? == lost_boomstick.as_str() {
                ArmyOfObscurity::recover_boomstick(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::URHNEY.id());
    }
}
