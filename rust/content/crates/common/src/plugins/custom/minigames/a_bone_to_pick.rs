// Translated from fastrsc/content/plugins/custom/minigames/ABoneToPick.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_i32_i32_i32_i32_player;
use fastrsc_content_api::api::plugins::functions::addnpc_player_i32_i32_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifheld_player_i32;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::timed_event_trigger::TimedEventTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ABoneToPick {
    me: Weak<ABoneToPick>,
}
impl ABoneToPick {
    pub const NOT_STARTED: i32 = 0;
    pub const HECKLED_ONCE: i32 = 1;
    pub const HECKLED_TWICE: i32 = 2;
    pub const HECKLED_THRICE: i32 = 3;
    pub const SPOKE_TO_LILY: i32 = 4;
    pub const HEARD_AMAZING_SONG: i32 = 5;
    pub const TALKED_TO_ODDENSTEIN: i32 = 6;
    pub const FINISHED_BONECRUSHER: i32 = 7;
    pub const COMPLETED: i32 = -1;
    pub fn new(cx: &Cx) -> Result<Rc<ABoneToPick>> {
        Ok(Rc::new_cyclic(|me| ABoneToPick { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ABoneToPick> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn make_aluminium_cog(cx: &Cx, player: Player) -> Result<()> {
        if !ifheld_player_i32(cx, player, ItemId::HAMMER.id())? {
            mes(
                cx,
                &["Despite the apparent malleability of the strange metal", "You will still need a hammer to work it"],
            )?;
            return Ok(());
        }
        mes(cx, &["You hammer the strange metal"])?;
        delay(cx, 5).await?;
        mes(cx, &["It is surprisingly easy to work"])?;
        delay(cx, 5).await?;
        mes(cx, &["You manage to form the metal into a cog"])?;
        // The bar may be gone by the end of the hammering, a deliberate deviation (design §2, U179).
        if !ifheld(cx, player, ItemId::ALUMINIUM_BAR.id(), 1)? {
            return Ok(());
        }
        rune_script::remove(cx, ItemId::ALUMINIUM_BAR.id(), 1)?;
        give(cx, Some(player), ItemId::ALUMINIUM_COG.id(), 1)?;
        Ok(())
    }
    pub async fn apothecary_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "You're in luck",
                "Normally I would ask you to go fetch me some potion ingredients in exchange",
                "But I just recently picked up a brand new set and don't need my old one anymore",
                "Here you go!",
            ],
        )
        .await?;
        mes(cx, &["The apothecary hands you a worn-looking pestle and mortar"])?;
        give(cx, Some(player), ItemId::CHIPPED_PESTLE_AND_MORTAR.id(), 1)?;
        Ok(())
    }
    pub async fn lily_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        match ABoneToPick::get_stage(cx, player)? {
            ABoneToPick::NOT_STARTED
            | ABoneToPick::HECKLED_ONCE
            | ABoneToPick::HECKLED_TWICE
            | ABoneToPick::HECKLED_THRICE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Oh my gosh, yes",
                        "They have been causing so much trouble at my Rimmington patch",
                        "Can you please go there and get them to go away?",
                        "They harass anyone who tries to harvest the pumpkins!",
                    ],
                )
                .await?;
                ABoneToPick::update_stage(cx, player, ABoneToPick::SPOKE_TO_LILY)?;
            }
            ABoneToPick::SPOKE_TO_LILY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["I have a patch of land over by Rimmington", "Can you please try to make the skeletons go away?"],
                )
                .await?;
            }
            ABoneToPick::HEARD_AMAZING_SONG => {
                say(cx, Some(player), Some(npc), &["They just sang some silly song"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Yeah, I figured they might not leave so easily",
                        "Though I do think their song is kind of cute",
                        "Anyways, I've been asking around...",
                        "Perhaps you can go talk to Professor Oddenstein?",
                        "I've heard he has some experience dealing with odd things",
                    ],
                )
                .await?;
            }
            ABoneToPick::COMPLETED => {
                mes(cx, &["Lily beams at you"])?;
                delay(cx, 5).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Oh really?",
                        "Thank you so much",
                        "They have really been putting a damper on things",
                        "In return for getting rid of the skeletons...",
                        "You can harvest my pumpkins if you'd like",
                        "You can probably bake them into a pie or something",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn oddenstein_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        match ABoneToPick::get_stage(cx, player)? {
            ABoneToPick::HEARD_AMAZING_SONG => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Skeletons, you say?", "Usually giving them a good smack will do the trick"],
                )
                .await?;
                if multi(
                    cx,
                    player,
                    Some(npc),
                    &["These ones don't seem so easy to get rid of", "Okay, I'll go give that a try"],
                )
                .await?
                    != 0
                {
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Well then",
                        "Perhaps they are magic skeletons",
                        "As far as I know, there's really only one way to get rid of those",
                    ],
                )
                .await?;
                if multi(cx, player, Some(npc), &["What's that?", "Well are you going to tell me anytime soon?"])
                    .await?
                    == 1
                {
                    npcsay(cx, Some(player), Some(npc), &["I'm getting to it!", "No need to be rude!"]).await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "First, you will need to break them apart",
                        "This is pretty simple",
                        "Like I said earlier, you just need to give them a good whack",
                        "Secondly, you will need to crush their bones so they cannot reform",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["Crush their bones?", "How do I do that?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Luckily for you", "I've actually conceptualized something recently that can help us out"],
                )
                .await?;
                mes(cx, &["Professor Oddenstein shows you some blueprints for an odd-looking device"])?;
                delay(cx, 5).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "I call this device a \"Bonecrusher\"",
                        "It will allow you to crush bones down to basically nothing",
                        "I will need your help gathering the components though",
                    ],
                )
                .await?;
                let choices: List<String> = List::new();
                choices.add("What do you need?".to_string());
                choices.add("I don't have time for this".to_string());
                if player.get_quest_stage(cx, nn(&cx.statics::<QuestStatics>()?.ernest_the_chicken.get().id(cx)?)?)?
                    == fastrsc_content_api::api::constants::quests::QUEST_STAGE_COMPLETED
                {
                    choices.add("You need me to help you with one of your inventions again?".to_string());
                }
                let choice: i32 = multi(cx, player, Some(npc), &choices.to_array().to_vec()).await?;
                if (choice == (-1)) || (choice == 1) {
                    return Ok(());
                }
                if choice == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["I don't have the time to go out looking for things", "Nor the energy"],
                    )
                    .await?;
                    if multi(
                        cx,
                        player,
                        Some(npc),
                        &["Fair enough, what do you need?", "There's no way I'm doing this again"],
                    )
                    .await?
                        != 0
                    {
                        return Ok(());
                    }
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "I will need a pestle and mortar",
                        "A hammer",
                        "A wooden box",
                        "And a metal cog",
                        "If you bring me these three things I can make you a bonecrusher",
                        "That should help you get rid of those sardonic skeletons",
                    ],
                )
                .await?;
                ABoneToPick::update_stage(cx, player, ABoneToPick::TALKED_TO_ODDENSTEIN)?;
                // We want to fall through here
                // Check for all the things and intercept if they have them
                if (((ifheld_player_i32(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id())?
                    || ifheld_player_i32(cx, player, ItemId::PESTLE_AND_MORTAR.id())?)
                    && ifheld_player_i32(cx, player, ItemId::HAMMER.id())?)
                    && ifheld_player_i32(cx, player, ItemId::WOODEN_BOX.id())?)
                    && ifheld_player_i32(cx, player, ItemId::ALUMINIUM_COG.id())?
                {
                    say(cx, Some(player), Some(npc), &["I have all the components you asked for"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Give em here then"]).await?;
                    mes(cx, &["You hand all the components to Professor Oddenstein"])?;
                    // The components may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                    if (((!(ifheld(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id(), 1)?
                        || ifheld(cx, player, ItemId::PESTLE_AND_MORTAR.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::HAMMER.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::WOODEN_BOX.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::ALUMINIUM_COG.id(), 1)?)
                    {
                        return Ok(());
                    }
                    if ifheld_player_i32(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id())? {
                        rune_script::remove(cx, ItemId::CHIPPED_PESTLE_AND_MORTAR.id(), 1)?;
                    } else if ifheld_player_i32(cx, player, ItemId::PESTLE_AND_MORTAR.id())? {
                        rune_script::remove(cx, ItemId::PESTLE_AND_MORTAR.id(), 1)?;
                    }
                    rune_script::remove(cx, ItemId::HAMMER.id(), 1)?;
                    rune_script::remove(cx, ItemId::WOODEN_BOX.id(), 1)?;
                    rune_script::remove(cx, ItemId::ALUMINIUM_COG.id(), 1)?;
                    delay(cx, 5).await?;
                    mes(cx, &["Professor Oddenstein tinkers with the components for a moment"])?;
                    delay(cx, 5).await?;
                    mes(cx, &["He hands you a very odd-looking contraption"])?;
                    give(cx, Some(player), ItemId::BONECRUSHER.id(), 1)?;
                    delay(cx, 5).await?;
                    npcsay(cx, Some(player), Some(npc), &["There you are", "Try not to lose it", "It's one of a kind"])
                        .await?;
                    ABoneToPick::update_stage(cx, player, ABoneToPick::FINISHED_BONECRUSHER)?;
                    return Ok(());
                }
                let mut component_location: i32 = 0;
                loop {
                    component_location = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Where can I find a pestle and mortar?",
                            "Where can I find a hammer?",
                            "Where can I find a wooden box?",
                            "Where can I find a metal cog?",
                            "I'll get to looking then",
                        ],
                    )
                    .await?;
                    if component_location == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Perhaps you can go ask the apothecary in Varrock for one?"],
                        )
                        .await?;
                    } else if component_location == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "You can find one in any general store for pretty cheap",
                                "I think you can usually find them for a single coin",
                                "The closest general stores are in Rimmington or Lumbridge",
                            ],
                        )
                        .await?;
                    } else if component_location == 2 {
                        if player
                            .get_quest_stage(cx, nn(&cx.statics::<QuestStatics>()?.ernest_the_chicken.get().id(cx)?)?)?
                            == fastrsc_content_api::api::constants::quests::QUEST_STAGE_COMPLETED
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Huh",
                                    "You seemed so resourceful",
                                    "I'm surprised you don't know how to make one yourself",
                                    "Perhaps carpentry just isn't one of your strong suits.",
                                ],
                            )
                            .await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I would head to the Lumber Mill northeast of Varrock",
                                "I'm sure you can find someone there to help you",
                            ],
                        )
                        .await?;
                    } else if component_location == 3 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "The cog needs to be made out of a special metal",
                                "I have the metal, but I don't have the skill to work it into a cog",
                                "Maybe you can give it a try?",
                            ],
                        )
                        .await?;
                        if !ifheld_player_i32(cx, player, ItemId::ALUMINIUM_BAR.id())? {
                            npcsay(cx, Some(player), Some(npc), &["Here", "Take this and see what you can do with it"])
                                .await?;
                            mes(cx, &["Professor Oddenstein hands you a bar of a material you've never seen before"])?;
                            give(cx, Some(player), ItemId::ALUMINIUM_BAR.id(), 1)?;
                        }
                    }
                    if !((component_location != 4) && (component_location != (-1))) {
                        break;
                    }
                }
            }
            ABoneToPick::TALKED_TO_ODDENSTEIN => {
                if (((ifheld_player_i32(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id())?
                    || ifheld_player_i32(cx, player, ItemId::PESTLE_AND_MORTAR.id())?)
                    && ifheld_player_i32(cx, player, ItemId::HAMMER.id())?)
                    && ifheld_player_i32(cx, player, ItemId::WOODEN_BOX.id())?)
                    && ifheld_player_i32(cx, player, ItemId::ALUMINIUM_COG.id())?
                {
                    say(cx, Some(player), Some(npc), &["I have all the components you asked for"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Give em here then"]).await?;
                    mes(cx, &["You hand all the components to Professor Oddenstein"])?;
                    if (((!(ifheld(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id(), 1)?
                        || ifheld(cx, player, ItemId::PESTLE_AND_MORTAR.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::HAMMER.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::WOODEN_BOX.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::ALUMINIUM_COG.id(), 1)?)
                    {
                        return Ok(());
                    }
                    if ifheld_player_i32(cx, player, ItemId::CHIPPED_PESTLE_AND_MORTAR.id())? {
                        rune_script::remove(cx, ItemId::CHIPPED_PESTLE_AND_MORTAR.id(), 1)?;
                    } else if ifheld_player_i32(cx, player, ItemId::PESTLE_AND_MORTAR.id())? {
                        rune_script::remove(cx, ItemId::PESTLE_AND_MORTAR.id(), 1)?;
                    }
                    rune_script::remove(cx, ItemId::HAMMER.id(), 1)?;
                    rune_script::remove(cx, ItemId::WOODEN_BOX.id(), 1)?;
                    rune_script::remove(cx, ItemId::ALUMINIUM_COG.id(), 1)?;
                    delay(cx, 5).await?;
                    mes(cx, &["Professor Oddenstein tinkers with the components for a moment"])?;
                    delay(cx, 5).await?;
                    mes(cx, &["He hands you a very odd-looking contraption"])?;
                    give(cx, Some(player), ItemId::BONECRUSHER.id(), 1)?;
                    delay(cx, 5).await?;
                    npcsay(cx, Some(player), Some(npc), &["There you are", "Try not to lose it", "It's one of a kind"])
                        .await?;
                    ABoneToPick::update_stage(cx, player, ABoneToPick::FINISHED_BONECRUSHER)?;
                    return Ok(());
                }
                let mut component_location: i32 = 0;
                loop {
                    component_location = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Where can I find a pestle and mortar?",
                            "Where can I find a hammer?",
                            "Where can I find a wooden box?",
                            "Where can I find a metal cog?",
                            "I'll get to looking then",
                        ],
                    )
                    .await?;
                    if component_location == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Perhaps you can go ask the apothecary in Varrock for one?"],
                        )
                        .await?;
                    } else if component_location == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "You can find one in any general store for pretty cheap",
                                "I think you can usually find them for a single coin",
                                "The closest general stores are in Rimmington or Lumbridge",
                            ],
                        )
                        .await?;
                    } else if component_location == 2 {
                        if player
                            .get_quest_stage(cx, nn(&cx.statics::<QuestStatics>()?.ernest_the_chicken.get().id(cx)?)?)?
                            == fastrsc_content_api::api::constants::quests::QUEST_STAGE_COMPLETED
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Huh",
                                    "You seemed so resourceful",
                                    "I'm surprised you don't know how to make one yourself",
                                    "Perhaps carpentry just isn't one of your strong suits.",
                                ],
                            )
                            .await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I would head to the Lumber Mill northeast of Varrock",
                                "I'm sure you can find someone there to help you",
                            ],
                        )
                        .await?;
                    } else if component_location == 3 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "The cog needs to be made out of a special metal",
                                "I have the metal, but I don't have the skill to work it into a cog",
                                "Maybe you can give it a try?",
                            ],
                        )
                        .await?;
                        if !ifheld_player_i32(cx, player, ItemId::ALUMINIUM_BAR.id())? {
                            npcsay(cx, Some(player), Some(npc), &["Here", "Take this and see what you can do with it"])
                                .await?;
                            mes(cx, &["Professor Oddenstein hands you a bar of a material you've never seen before"])?;
                            give(cx, Some(player), ItemId::ALUMINIUM_BAR.id(), 1)?;
                        }
                    }
                    if !((component_location != 4) && (component_location != (-1))) {
                        break;
                    }
                }
            }
            ABoneToPick::FINISHED_BONECRUSHER | ABoneToPick::COMPLETED => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Didn't I tell you to take care of it?", "Luckily for you I made a spare"],
                )
                .await?;
                mes(cx, &["Professor Oddensein, despite looking annoyed, hands you another bonecrusher"])?;
                give(cx, Some(player), ItemId::BONECRUSHER.id(), 1)?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn pumpkin_patch_dialogue(cx: &Cx, player: Player) -> Result<()> {
        // Try to grab a nearby Spookie and Scarie
        let mut spookie: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SPOOKIE.id(), 5)?;
        let mut scarie: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SCARIE.id(), 5)?;
        match ABoneToPick::get_stage(cx, player)? {
            ABoneToPick::SPOKE_TO_LILY => {
                if spookie.is_none() {
                    spookie = addnpc_player_i32_i32_i32_i32_i32(
                        cx,
                        player,
                        NpcId::SPOOKIE.id(),
                        player.get_x(cx)? + 1,
                        player.get_y(cx)? + 1,
                        1,
                        2 * 60000,
                    )?;
                }
                if scarie.is_none() {
                    scarie = addnpc_player_i32_i32_i32_i32_i32(
                        cx,
                        player,
                        NpcId::SCARIE.id(),
                        player.get_x(cx)? - 1,
                        player.get_y(cx)? - 1,
                        1,
                        2 * 60000,
                    )?;
                }
                delay(cx, 3).await?;
                npcsay(cx, Some(player), spookie, &[Some(format!("Hey, it's {} again!", player.get_username(cx)?))])
                    .await?;
                npcsay(cx, Some(player), scarie, &["Let's sing our favorite song!"]).await?;
                npcsay(cx, Some(player), spookie, &["We're Spookie and Scarie", "Skeleton and bone"]).await?;
                npcsay(cx, Some(player), scarie, &["We poke fun at the passerby", "We heckle all the skillers"])
                    .await?;
                npcsay(cx, Some(player), spookie, &["We specialize in causing pain", "Spreading fear and doubt"])
                    .await?;
                npcsay(cx, Some(player), scarie, &["And if you cannot take the fun", "We'll simply chase you out!"])
                    .await?;
                npcsay(cx, Some(player), spookie, &["There was the year we stole all the halloween crackers!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    scarie,
                    &[
                        "I remember the players all standing in the fall leaves...",
                        "...with their little empty pumpkin baskets!",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), spookie, &["Hahahahaha!"]).await?;
                npcsay(cx, Some(player), scarie, &["We're Spookie and Scarie", "Our hearts are painted black"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    spookie,
                    &["We can't be killed, we can't be stopped", "Our life source is dark magic"],
                )
                .await?;
                npcsay(cx, Some(player), scarie, &["Cheeky, free, we're here to give", "The players a bad dream"])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    spookie,
                    &["We'll make sure that the fun is ours", "In this year's Halloween!"],
                )
                .await?;
                npcsay(cx, Some(player), spookie, &["We're Spookie and Scarie!"]).await?;
                npcsay(cx, Some(player), scarie, &["We're Spookie and Scarie!"]).await?;
                npcsay(cx, Some(player), spookie, &["Doomed, you!", "You're doomed for all time!"]).await?;
                npcsay(cx, Some(player), scarie, &["Your future is a horror story", "In our song and rhyme"]).await?;
                npcsay(cx, Some(player), spookie, &["Your fate is sealed", "No matter what you do"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    scarie,
                    &["So have your fun, but when it's done", "One day we'll come for you!"],
                )
                .await?;
                ABoneToPick::update_stage(cx, player, ABoneToPick::HEARD_AMAZING_SONG)?;
            }
            ABoneToPick::HEARD_AMAZING_SONG | ABoneToPick::TALKED_TO_ODDENSTEIN | ABoneToPick::FINISHED_BONECRUSHER => {
                if spookie.is_none() && (!nn(&player.get_attribute::<bool>(cx, "ground_spookie", Some(false))?)?) {
                    if ifheld_player_i32(cx, player, ItemId::SPOOKIES_BONES.id())? {
                        mes(cx, &["Spookie's bones pop out of your backpack and reform!"])?;
                        rune_script::remove(cx, ItemId::SPOOKIES_BONES.id(), 1)?;
                    }
                    spookie = addnpc_player_i32_i32_i32_i32_i32(
                        cx,
                        player,
                        NpcId::SPOOKIE.id(),
                        player.get_x(cx)? + 1,
                        player.get_y(cx)? + 1,
                        1,
                        60000,
                    )?;
                }
                if scarie.is_none() && (!nn(&player.get_attribute::<bool>(cx, "ground_scarie", Some(false))?)?) {
                    if ifheld_player_i32(cx, player, ItemId::SCARIES_BONES.id())? {
                        mes(cx, &["Scarie's bones pop out of your backpack and reform!"])?;
                        rune_script::remove(cx, ItemId::SCARIES_BONES.id(), 1)?;
                    }
                    scarie = addnpc_player_i32_i32_i32_i32_i32(
                        cx,
                        player,
                        NpcId::SCARIE.id(),
                        player.get_x(cx)? - 1,
                        player.get_y(cx)? - 1,
                        1,
                        60000,
                    )?;
                }
                delay(cx, 3).await?;
                if spookie.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some(format!("Hey, it's {} again!", player.get_username(cx)?))],
                    )
                    .await?;
                } else if scarie.is_some() {
                    npcsay(cx, Some(player), scarie, &[Some(format!("Hey, it's {} again!", player.get_username(cx)?))])
                        .await?;
                }
            }
            _ => {
                mes(cx, &["These aren't yours; you should probably leave them be"])?;
            }
        }
        Ok(())
    }
    pub async fn heckle(
        &self,
        cx: &Cx,
        player: Player,
        spookie: Option<Npc>,
        scarie: Option<Npc>,
        called_from_timed_event: bool,
    ) -> Result<()> {
        let stage: i32 = ABoneToPick::get_stage(cx, player)?;
        let mut insult: i32 = 0;
        if called_from_timed_event {
            if stage == ABoneToPick::NOT_STARTED {
                insult = 1;
            } else if stage == ABoneToPick::HECKLED_ONCE {
                insult = 2;
            } else if stage == ABoneToPick::HECKLED_TWICE {
                insult = 3;
            } else {
                // This should never be reached
                insult = -1;
            }
        } else {
            insult = data_conversions::random(cx, if stage >= ABoneToPick::HECKLED_THRICE { 1 } else { 4 }, 10)?;
        }
        match insult {
            1 => {
                // Insult strength level
                npcsay(cx, Some(player), spookie, &["Hey Scarie", "Check out this bonehead!"]).await?;
                npcsay(cx, Some(player), scarie, &["Yeah, what a total numbskull!"]).await?;
                let strength_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::strength(cx)?.id(cx)?)?;
                if strength_level <= 70 {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some(format!("Wow, only {} strength?", strength_level)),
                            Some("You really need to hit the gym".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), scarie, &["We've got more muscle than you!"]).await?;
                } else {
                    npcsay(cx, Some(player), spookie, &["This beefcake must have no life"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[Some(format!("Yeah, with {} strength you must practically live in the gym", strength_level))],
                    )
                    .await?;
                }
            }
            2 => {
                // Insult prayer level
                npcsay(cx, Some(player), scarie, &["Hey, Spookie!"]).await?;
                let prayer_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::prayer(cx)?.id(cx)?)?;
                if prayer_level < 31 {
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[
                            Some(format!("Only {} prayer?", prayer_level)),
                            Some("Have you never touched a bone before?".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), spookie, &["I thought we were the ones that didn't have any guts!"])
                        .await?;
                } else if prayer_level < 80 {
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[
                            Some(format!("{} prayer?", prayer_level)),
                            Some("Bald-head Langley might think you're pious".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), spookie, &["But we know you only want ultimate strength!"]).await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[
                            Some(format!("{} prayer?", prayer_level)),
                            Some("Looks like we've got a graverobber on our hands!".to_string()),
                        ],
                    )
                    .await?;
                }
            }
            3 => {
                // Insult cooking level
                let cooking_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::cooking(cx)?.id(cx)?)?;
                if cooking_level < 40 {
                    npcsay(cx, Some(player), spookie, &[Some(format!("Only {} cooking I see!", cooking_level))])
                        .await?;
                    npcsay(cx, Some(player), scarie, &["We wouldn't have the stomach for anything you cooked!"])
                        .await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &["Speaking of food", "I heard Lily has some fresh pumpkin pies"],
                    )
                    .await?;
                    npcsay(cx, Some(player), scarie, &["Ooo", "Let's go crash the party!"]).await?;
                } else {
                    npcsay(cx, Some(player), spookie, &[Some(format!("Wow look Scarie, {} cooking!", cooking_level))])
                        .await?;
                    npcsay(cx, Some(player), scarie, &["Maybe you can make something edible out of Lily's pumpkins"])
                        .await?;
                    npcsay(cx, Some(player), spookie, &["Speaking of Lily", "Let's go heckle her again!"]).await?;
                }
            }
            4 => {
                // Insult their lowest level
                let max_stats: Arr<i32> = player.get_skills(cx)?.get_max_stats(cx)?;
                let mut lowest_stat_index: i32 = 0;
                for i in 1..max_stats.len() {
                    if max_stats.get(i)? < max_stats.get(lowest_stat_index)? {
                        lowest_stat_index = i;
                    }
                }
                let session_play: i64 = player.get_session_play(cx)?;
                let time_played: i64 = (if player.get_cache(cx)?.has_key(cx, Some("total_played"))? {
                    player.get_cache(cx)?.get_long(cx, "total_played")?
                } else {
                    0
                }) + session_play;
                let lowest_stat_value: i32 = player.get_skills(cx)?.get_max_stat(cx, lowest_stat_index)?;
                if lowest_stat_value == 99 {
                    npcsay(cx, Some(player), spookie, &["Wow a maxed player?"]).await?;
                    npcsay(cx, Some(player), scarie, &["You really need to get a life!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("Yeah I can't believe you've played for...".to_string()),
                            Some(format!("{}!", data_conversions::get_date_from_msec(cx, time_played)?)),
                        ],
                    )
                    .await?;
                } else {
                    let lowest_stat_name: String = player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_constants(cx)?
                        .get_skills(cx)?
                        .get_skill_name(cx, lowest_stat_index)?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("Bony cow!".to_string()),
                            Some(format!(
                                "You've played for {}...",
                                data_conversions::get_date_from_msec(cx, time_played)?
                            )),
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[Some(format!("And you only have {} {}?!", lowest_stat_value, lowest_stat_name))],
                    )
                    .await?;
                    npcsay(cx, Some(player), spookie, &["You're a total knucklehead!"]).await?;
                }
            }
            5 => {
                // Insult harvesting
                let harvesting_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::harvesting(cx)?.id(cx)?)?;
                if harvesting_level < 40 {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("Get a load of this, Scarie!".to_string()),
                            Some(format!("Only {} harvesting!", harvesting_level)),
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &["What's the matter?", "Don't want to get dirt under your fingernails?"],
                    )
                    .await?;
                    npcsay(cx, Some(player), spookie, &["Maybe you should go spend more time with that loser Lily"])
                        .await?;
                } else {
                    npcsay(cx, Some(player), spookie, &[Some(format!("{} harvesting?", harvesting_level))]).await?;
                    npcsay(cx, Some(player), scarie, &["Looks like you belong in the dirt more than we do!"]).await?;
                }
            }
            6 => {
                // Make fun of ranged
                let ranged_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::ranged(cx)?.id(cx)?)?;
                if ranged_level < 40 {
                    npcsay(cx, Some(player), spookie, &["Don't really like archery, huh?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[Some(format!("Yeah only {} ranged", ranged_level)), Some("Pretty low!".to_string())],
                    )
                    .await?;
                    npcsay(cx, Some(player), spookie, &["You should really get to training"]).await?;
                    npcsay(cx, Some(player), scarie, &["I'm almost certain our lats are more defined than yours!"])
                        .await?;
                } else {
                    npcsay(cx, Some(player), spookie, &[Some(format!("Aw {} ranged", ranged_level))]).await?;
                    npcsay(cx, Some(player), scarie, &["Too scared to get up close to your enemies?"]).await?;
                    npcsay(cx, Some(player), spookie, &["Boo!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[
                            Some("Be careful, Spookie!".to_string()),
                            Some(format!("You're scaring {}!", player.get_username(cx)?)),
                        ],
                    )
                    .await?;
                }
            }
            7 => {
                // Make fun of defense
                let defense_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::defense(cx)?.id(cx)?)?;
                if defense_level < 40 {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some("Ha ha!".to_string()), Some(format!("Only {} defense?", defense_level))],
                    )
                    .await?;
                    npcsay(cx, Some(player), scarie, &["You probably get pushed over by just the wind!"]).await?;
                    npcsay(cx, Some(player), spookie, &["But not us!"]).await?;
                    npcsay(cx, Some(player), scarie, &["Yeah nothing gets through us!"]).await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some("Ha ha!".to_string()), Some(format!("{} defense?", defense_level))],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[Some(format!("{} must be hiding behind a shield all day", player.get_username(cx)?))],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some(format!("It's okay {}", player.get_username(cx)?)),
                            Some("The world isn't that scary".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), scarie, &["Except you'd better watch out for us!"]).await?;
                }
            }
            8 => {
                // Make fun of agility (the player's level and the skill)
                let agility_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::agility(cx)?.id(cx)?)?;
                if agility_level < 40 {
                    npcsay(cx, Some(player), spookie, &[Some(format!("You okay there {}?", player.get_username(cx)?))])
                        .await?;
                    npcsay(cx, Some(player), scarie, &["Yeah you're looking a little winded"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some(format!("With only {} agility that must happen a lot!", agility_level))],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), spookie, &[Some(format!("You have {} agility?", agility_level))]).await?;
                    npcsay(cx, Some(player), scarie, &["We don't even have anything to say about that"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &["The fact that you would run around in circles for that long speaks for itself"],
                    )
                    .await?;
                }
            }
            9 => {
                // Insult magic
                let magic_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::magic(cx)?.id(cx)?)?;
                if magic_level < 40 {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("Be aware Scarie".to_string()),
                            Some(format!("{} only has {} magic", player.get_username(cx)?, magic_level)),
                            Some("Definitely not the whitest bone in the body".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &["Don't worry Spookie", "I", "will", "talk", "really", "slow", "for", "our", "friend"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("That's very thoughtful of you!".to_string()),
                            Some(format!("You should say \"thank you\" {}", player.get_username(cx)?)),
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some("Wow check out this geek".to_string()), Some(format!("{} magic", magic_level))],
                    )
                    .await?;
                    npcsay(cx, Some(player), scarie, &["I'll bet you cry if you get an A- on a test"]).await?;
                    npcsay(cx, Some(player), spookie, &["NEERRRRD!"]).await?;
                }
            }
            10 => {
                // Insult firemaking
                let firemaking_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::firemaking(cx)?.id(cx)?)?;
                if firemaking_level < 40 {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("Hey Scarie!".to_string()),
                            Some(format!("Let's take {} out into the middle of nowhere", player.get_username(cx)?)),
                            Some("And just leave 'em there!".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &[
                            Some("That sounds hilarious!".to_string()),
                            Some(format!("With only {} firemaking", firemaking_level)),
                            Some("This adventurer definitely won't last long!".to_string()),
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some(format!(
                            "{}'ll be shivering and rattling more than we do in no time!",
                            player.get_username(cx)?
                        ))],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[Some("Oh my".to_string()), Some(format!("{} firemaking", firemaking_level))],
                    )
                    .await?;
                    npcsay(cx, Some(player), scarie, &["You must feel so accomplished"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &["Think of all the things you can do with such a practical skill"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        scarie,
                        &["Like...", "uh...", "Keeping your socks bone dry during the winter?"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        spookie,
                        &[
                            Some("Yes Scarie".to_string()),
                            Some(format!(
                                "I'm sure that {} is very happy having invested so much time in such a useful skill",
                                player.get_username(cx)?
                            )),
                        ],
                    )
                    .await?;
                }
            }
            _ => {
                // This shouldn't get reached
                npcsay(cx, Some(player), spookie, &["No way!"]).await?;
            }
        }
        Ok(())
    }
    pub fn update_stage(cx: &Cx, player: Player, new_stage: i32) -> Result<()> {
        player.get_cache(cx)?.set(cx, "a_bone_to_pick", new_stage)?;
        Ok(())
    }
    pub fn get_stage(cx: &Cx, player: Player) -> Result<i32> {
        return Ok(if player.get_cache(cx)?.has_key(cx, Some("a_bone_to_pick"))? {
            player.get_cache(cx)?.get_int(cx, "a_bone_to_pick")?
        } else {
            0
        });
    }
}
impl KillNpcTrigger for ABoneToPick {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, mut npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(npc), &["Oh no!", "How have you defeated me!?"]).await?;
            mes(
                cx,
                &[format!("{}'s bones collapse to the ground", jstr(&nn(&npc.get_def(cx)?)?.get_name(cx)?)).as_str()],
            )?;
            // I think we might have to do this so you don't get XP?
            npc.set_killed(cx, false)?;
            if ifheld_player_i32(cx, player, ItemId::BONECRUSHER.id())? {
                // Actually die
                npc.remove(cx)?;
                delay_none(cx).await?;
                mes(cx, &["You quickly pick them up"])?;
                if npc.get_id(cx)? == NpcId::SPOOKIE.id() {
                    give(cx, Some(player), ItemId::SPOOKIES_BONES.id(), 1)?;
                } else {
                    give(cx, Some(player), ItemId::SCARIES_BONES.id(), 1)?;
                }
                delay(cx, 5).await?;
                mes(
                    cx,
                    &[format!(
                        "You should use the bonecrusher on them to get rid of {} once and for all",
                        jstr(&nn(&npc.get_def(cx)?)?.get_name(cx)?)
                    )
                    .as_str()],
                )?;
            } else {
                let bones: GroundItem = GroundItem::new(
                    cx,
                    player.get_world(cx)?,
                    ItemId::BONES.id(),
                    npc.get_x(cx)?,
                    npc.get_y(cx)?,
                    1,
                    Some(player),
                )?;
                // Remove the skeleton
                npc.remove(cx)?;
                // Spawn bones
                player.get_world(cx)?.register_item(cx, bones)?;
                // Delay for a bit
                delay(cx, 5).await?;
                mes(cx, &["Suddenly, the bones start to reform!"])?;
                delay(cx, 3).await?;
                // Remove the bones
                bones.remove(cx)?;
                // Add the skeleton back for 45 more seconds
                npc = nn(&addnpc_player_i32_i32_i32_i32_i32(
                    cx,
                    player,
                    npc.get_id(cx)?,
                    npc.get_x(cx)?,
                    npc.get_y(cx)?,
                    1,
                    45000,
                )?)?;
                // Remove and re-add the other skeleton so that they stick around for the same amount of time
                let mut other_skeleton: Option<Npc> = None;
                if npc.get_id(cx)? == NpcId::SPOOKIE.id() {
                    other_skeleton = ifnearvisnpc(cx, Some(player), NpcId::SCARIE.id(), 5)?;
                } else {
                    other_skeleton = ifnearvisnpc(cx, Some(player), NpcId::SPOOKIE.id(), 5)?;
                }
                if other_skeleton.is_some() {
                    nn(&other_skeleton)?.remove(cx)?;
                    addnpc_player_i32_i32_i32_i32_i32(
                        cx,
                        player,
                        nn(&other_skeleton)?.get_id(cx)?,
                        nn(&other_skeleton)?.get_x(cx)?,
                        nn(&other_skeleton)?.get_y(cx)?,
                        1,
                        45000,
                    )?;
                }
                delay(cx, 3).await?;
                match data_conversions::random(cx, 1, 3)? {
                    1 => {
                        npcsay(cx, Some(player), Some(npc), &["Nothing gets under my skin!"]).await?;
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(npc), &["You can't get rid of us that easily!"]).await?;
                    }
                    3 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                Some(format!(
                                    "Looks like {}'s trying to send us off to jail!",
                                    player.get_username(cx)?
                                )),
                                Some("Or should I say the rib cage!".to_string()),
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::SPOOKIE.id()) || (npc.get_id(cx)? == NpcId::SCARIE.id()));
    }
}
impl TalkNpcTrigger for ABoneToPick {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut choice: i32 = 0;
            if nn(&player.get_attribute::<bool>(cx, "ground_spookie", Some(false))?)?
                || nn(&player.get_attribute::<bool>(cx, "ground_scarie", Some(false))?)?
            {
                choice = multi(cx, player, Some(npc), &["Die!"]).await?;
            } else {
                choice = multi(cx, player, Some(npc), &["Die", "You need to leave"]).await?;
            }
            if choice == 0 {
                npc.start_combat(cx, Some(player.into()))?;
            } else if choice == 1 {
                if npc.get_id(cx)? == NpcId::SPOOKIE.id() {
                    let scarie: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SCARIE.id(), 3)?;
                    self.heckle(cx, player, Some(npc), scarie, false).await?;
                } else if npc.get_id(cx)? == NpcId::SCARIE.id() {
                    let spookie: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SPOOKIE.id(), 3)?;
                    self.heckle(cx, player, spookie, Some(npc), false).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::SPOOKIE.id()) || (npc.get_id(cx)? == NpcId::SCARIE.id()));
    }
}
impl TimedEventTrigger for ABoneToPick {
    fn on_timed_event<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let time_between_events: i32 = ((4 * 60) * 1000) + (45 * 1000);
            // Determine if enough time has passed
            if player.get_cache(cx)?.has_key(cx, Some("abtp_timed_event"))? {
                if (player.get_cache(cx)?.get_long(cx, "abtp_timed_event")? - player.get_world(cx)?.wall_time(cx)?) > 0
                {
                    return Ok(());
                }
            } else {
                player.get_cache(cx)?.store_str_i64(
                    cx,
                    Some("abtp_timed_event"),
                    player.get_world(cx)?.wall_time(cx)? + (time_between_events as i64),
                )?;
                return Ok(());
            }
            // Reset the time for the next event
            player.get_cache(cx)?.store_str_i64(
                cx,
                Some("abtp_timed_event"),
                player.get_world(cx)?.wall_time(cx)? + (time_between_events as i64),
            )?;
            let spookie: Option<Npc> = addnpc_i32_i32_i32_i32_player(
                cx,
                NpcId::SPOOKIE.id(),
                player.get_x(cx)? + 1,
                player.get_y(cx)? + 1,
                60000,
                player,
            )?;
            let scarie: Option<Npc> = addnpc_i32_i32_i32_i32_player(
                cx,
                NpcId::SCARIE.id(),
                player.get_x(cx)? - 1,
                player.get_y(cx)? - 1,
                60000,
                player,
            )?;
            delay(cx, 3).await?;
            self.heckle(cx, player, spookie, scarie, true).await?;
            let new_stage: i32 = ABoneToPick::get_stage(cx, player)? + 1;
            ABoneToPick::update_stage(cx, player, new_stage)?;
            if new_stage == ABoneToPick::HECKLED_THRICE {
                player.get_cache(cx)?.remove(cx, Some("abtp_timed_event"))?;
            }
            Ok(())
        })
    }
    fn block_timed_event(&self, cx: &Cx, player: Player) -> Result<bool> {
        if !player.get_config(cx)?.a_bone_to_pick(cx)? {
            return Ok(false);
        }
        if (player.is_busy(cx)? || player.is_in_bank(cx)?)
            || nn(&player.get_location(cx)?)?.is_in_bank(cx, player.get_config(cx)?.based_map_data(cx)?)?
        {
            return Ok(false);
        }
        if player.in_combat(cx)? || ((player.get_world(cx)?.game_time(cx)? - player.get_combat_timer(cx)?) < 10000) {
            return Ok(false);
        }
        let stage: i32 = ABoneToPick::get_stage(cx, player)?;
        return Ok((stage >= ABoneToPick::NOT_STARTED) && (stage < ABoneToPick::HECKLED_THRICE));
    }
}
impl UseInvTrigger for ABoneToPick {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut bonecrusher: Option<Item> = None;
            let mut bones: Option<Item> = None;
            if item1.get_catalog_id(cx)? == ItemId::BONECRUSHER.id() {
                bonecrusher = Some(item1);
                bones = Some(item2);
            } else if item2.get_catalog_id(cx)? == ItemId::BONECRUSHER.id() {
                bones = Some(item1);
                bonecrusher = Some(item2);
            }
            if bonecrusher.is_none() || bones.is_none() {
                return Ok(());
            }
            mes(cx, &["You place the bones into the bonecrusher"])?;
            delay(cx, 5).await?;
            mes(cx, &["As the contraption starts grinding them to dust, you hear a faint voice:"])?;
            delay(cx, 5).await?;
            if (nn(&bones)?.get_catalog_id(cx)? == ItemId::SPOOKIES_BONES.id())
                && (!nn(&player.get_attribute::<bool>(cx, "ground_spookie", Some(false))?)?)
            {
                mes(cx, &["@yel@Spookie: Wait, what is going on?"])?;
                delay(cx, 5).await?;
                mes(cx, &["@yel@Spookie: What are you doing?"])?;
                player.set_attribute(cx, "ground_spookie", Obj::from(true))?;
            } else if (nn(&bones)?.get_catalog_id(cx)? == ItemId::SCARIES_BONES.id())
                && (!nn(&player.get_attribute::<bool>(cx, "ground_scarie", Some(false))?)?)
            {
                mes(cx, &["@yel@Scarie: Wait, what is going on?"])?;
                delay(cx, 5).await?;
                mes(cx, &["@yel@Scarie: What are you doing?"])?;
                player.set_attribute(cx, "ground_scarie", Obj::from(true))?;
            } else {
                mes(cx, &["@yel@You've already crushed my bones!"])?;
            }
            // The bones may be gone by the end of the grinding, a deliberate deviation (design §2, U179).
            if !ifheld(cx, player, nn(&bones)?.get_catalog_id(cx)?, 1)? {
                return Ok(());
            }
            rune_script::remove(cx, nn(&bones)?.get_catalog_id(cx)?, 1)?;
            delay(cx, 5).await?;
            mes(cx, &["Before long, the bones are completely reduced to dust"])?;
            if nn(&player.get_attribute::<bool>(cx, "ground_spookie", Some(false))?)?
                && nn(&player.get_attribute::<bool>(cx, "ground_scarie", Some(false))?)?
            {
                delay(cx, 5).await?;
                mes(cx, &["You have successfully defeated Spookie and Scarie"])?;
                delay(cx, 5).await?;
                mes(cx, &["They won't be reforming after that!"])?;
                delay(cx, 5).await?;
                mes(cx, &["Among the bone dust, you find an interesting-looking ring"])?;
                give(cx, Some(player), ItemId::RING_OF_SKULL.id(), 1)?;
                delay(cx, 5).await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@gre@Congratulations! You have completed A Bone to Pick!"),
                )?;
                ABoneToPick::update_stage(cx, player, ABoneToPick::COMPLETED)?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if (item1.get_catalog_id(cx)? == ItemId::BONECRUSHER.id())
            || (item2.get_catalog_id(cx)? == ItemId::BONECRUSHER.id())
        {
            if (((item1.get_catalog_id(cx)? == ItemId::SPOOKIES_BONES.id())
                || (item2.get_catalog_id(cx)? == ItemId::SPOOKIES_BONES.id()))
                || (item1.get_catalog_id(cx)? == ItemId::SCARIES_BONES.id()))
                || (item2.get_catalog_id(cx)? == ItemId::SCARIES_BONES.id())
            {
                return Ok(ABoneToPick::get_stage(cx, player)? == ABoneToPick::FINISHED_BONECRUSHER);
            }
        }
        return Ok(false);
    }
}
