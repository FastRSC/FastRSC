// Translated from fastrsc/content/plugins/authentic/npcs/lumbridge/Priest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Priest {
    me: Weak<Priest>,
}
impl Priest {
    pub fn new(cx: &Cx) -> Result<Rc<Priest>> {
        Ok(Rc::new_cyclic(|me| Priest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Priest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Priest {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // that could work
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? == 1 {
                npcsay(cx, Some(player), Some(n), &["Have you got rid of the ghost yet?"]).await?;
                say(cx, Some(player), Some(n), &["I can't find father Urhney at the moment"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well to get to the swamp he is in",
                        "you need to go round the back of the castle",
                        "The swamp is on the otherside of the fence to the south",
                        "You'll have to go through the wood to the west to get round the fence",
                        "Then you'll have to go right into the eastern depths of the swamp",
                    ],
                )
                .await?;
                return Ok(());
            }
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? >= 2 {
                npcsay(cx, Some(player), Some(n), &["Have you got rid of the ghost yet?"]).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? == 2 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I had a talk with father Urhney",
                            "He has given me this funny amulet to talk to the ghost with",
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I always wondered what that amulet was",
                            "Well I hope it's useful. Tell me if you get rid of the ghost",
                        ],
                    )
                    .await?;
                } else if (player
                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)?
                    == 3)
                    && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::QUEST_SKULL.id(), Some(false))?)
                {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I've found out that the ghost's corpse has lost its skull",
                            "If I can find the skull the ghost will go",
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["That would explain it", "Well I haven't seen any skulls"])
                        .await?;
                    say(cx, Some(player), Some(n), &["Yes I think a warlock has stolen it"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I hate warlocks", "Ah well good luck"]).await?;
                } else if (player
                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)?
                    == 3)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::QUEST_SKULL.id(), Some(false))?
                {
                    say(cx, Some(player), Some(n), &["I've finally found the ghost's skull"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Great. Put it in the ghost's coffin and see what happens!"])
                        .await?;
                }
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Welcome to the church of holy Saradomin"]).await?;
            let options: List<String> = List::new();
            options.add("Who's Saradomin?".to_string());
            options.add("Nice place you've got here".to_string());
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? <= 0 {
                options.add("I'm looking for a quest".to_string());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let mut option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if option == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Surely you have heard of the God, Saradomin?",
                        "He who creates the forces of goodness and purity in this world?",
                        "I cannot believe your ignorance!",
                        "This is the God with more followers than any other!",
                        "At least in these parts!",
                        "He who along with his brothers Guthix and Zamorak created this world",
                    ],
                )
                .await?;
                option = multi(cx, player, Some(n), &["Oh that Saradomin", "Oh sorry I'm not from this world"]).await?;
                if option == 0 {
                    npcsay(cx, Some(player), Some(n), &["There is only one Saradomin"]).await?;
                } else if option == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["That's strange", "I thought things not from this world were all slime and tenticles"],
                    )
                    .await?;
                    option = multi(
                        cx,
                        player,
                        Some(n),
                        &["You don't understand. This is a computer game", "I am - do you like my disguise?"],
                    )
                    .await?;
                    if option == 0 {
                        npcsay(cx, Some(player), Some(n), &["I beg your pardon?"]).await?;
                        say(cx, Some(player), Some(n), &["Never mind"]).await?;
                    } else if option == 1 {
                        npcsay(cx, Some(player), Some(n), &["Aargh begone foul creature from another dimension"])
                            .await?;
                        say(cx, Some(player), Some(n), &["Ok, Ok, It was a joke"]).await?;
                    }
                }
            } else if option == 1 {
                npcsay(cx, Some(player), Some(n), &["It is, isn't it?", "It was built 230 years ago"]).await?;
            } else if (option == 2)
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? <= 0)
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST)? == 0 {
                    npcsay(cx, Some(player), Some(n), &["That's lucky, I need someone to do a quest for me"]).await?;
                    say(cx, Some(player), Some(n), &["Ok I'll help"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ok the problem is, there is a ghost in the church graveyard",
                            "I would like you to get rid of it",
                            "If you need any help",
                            "My friend father Urhney is an expert on ghosts",
                            "I believe he is currently living as a hermit",
                            "He has a little shack somewhere in the swamps south of here",
                            "I'm sure if you told him that I sent you he'd be willing to help",
                            "My name is father Aereck by the way",
                            "Be careful going through the swamps",
                            "I have heard they can be quite dangerous",
                        ],
                    )
                    .await?;
                    player.update_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::THE_RESTLESS_GHOST,
                        1,
                    )?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Sorry I only had the one quest"]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::PRIEST.id());
    }
}
