// Translated from fastrsc/content/plugins/authentic/quests/free/ErnestTheChicken.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::cache::Cache;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifheld_player_i32;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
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
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

/// The static fields of `ErnestTheChicken` that are no constants, one set per world.
pub struct ErnestTheChickenStatics {
    pub logger: Field<Logger>,
}
impl Statics for ErnestTheChickenStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"ErnestTheChicken".to_string())?;
        Ok(ErnestTheChickenStatics { logger: Field::new(st_logger) })
    }
}
pub struct ErnestTheChicken {
    me: Weak<ErnestTheChicken>,
}
impl ErnestTheChicken {
    pub fn new(cx: &Cx) -> Result<Rc<ErnestTheChicken>> {
        Ok(Rc::new_cyclic(|me| ErnestTheChicken { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ErnestTheChicken> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn inspect_lever(&self, cx: &Cx, player: Player, object_id: i32) -> Result<()> {
        let mut lever_name: Option<String> = None;
        if object_id == QuestObjects::LEVERA {
            lever_name = Some("LeverA".to_string());
        } else if object_id == QuestObjects::LEVERB {
            lever_name = Some("LeverB".to_string());
        } else if object_id == QuestObjects::LEVERC {
            lever_name = Some("LeverC".to_string());
        } else if object_id == QuestObjects::LEVERD {
            lever_name = Some("LeverD".to_string());
        } else if object_id == QuestObjects::LEVERE {
            lever_name = Some("LeverE".to_string());
        } else if object_id == QuestObjects::LEVERF {
            lever_name = Some("LeverF".to_string());
        }
        // A lever never pulled is up, a deliberate deviation (design §2, U131).
        player.message(
            cx,
            Some(&format!(
                "The lever is {}",
                (if player.get_cache(cx)?.has_key(cx, lever_name.as_deref())?
                    && player.get_cache(cx)?.get_boolean(cx, lever_name.as_deref())?
                {
                    "down".to_string()
                } else {
                    "up".to_string()
                })
            )),
        )?;
        Ok(())
    }
    pub fn do_lever(&self, cx: &Cx, player: Player, object_id: i32) -> Result<()> {
        if !player.get_cache(cx)?.has_key(cx, Some("LeverA"))? {
            player.get_cache(cx)?.store(cx, Some("LeverA"), false)?;
            player.get_cache(cx)?.store(cx, Some("LeverB"), false)?;
            player.get_cache(cx)?.store(cx, Some("LeverC"), false)?;
            player.get_cache(cx)?.store(cx, Some("LeverD"), false)?;
            player.get_cache(cx)?.store(cx, Some("LeverE"), false)?;
            player.get_cache(cx)?.store(cx, Some("LeverF"), false)?;
        }
        let mut lever_name: Option<String> = None;
        if object_id == QuestObjects::LEVERA {
            lever_name = Some("LeverA".to_string());
        } else if object_id == QuestObjects::LEVERB {
            lever_name = Some("LeverB".to_string());
        } else if object_id == QuestObjects::LEVERC {
            lever_name = Some("LeverC".to_string());
        } else if object_id == QuestObjects::LEVERD {
            lever_name = Some("LeverD".to_string());
        } else if object_id == QuestObjects::LEVERE {
            lever_name = Some("LeverE".to_string());
        } else if object_id == QuestObjects::LEVERF {
            lever_name = Some("LeverF".to_string());
        }
        player.get_cache(cx)?.store(
            cx,
            lever_name.as_deref(),
            !player.get_cache(cx)?.get_boolean(cx, lever_name.as_deref())?,
        )?;
        player.message(
            cx,
            Some(&format!(
                "You pull {} {}",
                self.name_to_msg(cx, lever_name.clone())?,
                (if player.get_cache(cx)?.get_boolean(cx, lever_name.as_deref())? {
                    "down".to_string()
                } else {
                    "up".to_string()
                })
            )),
        )?;
        player.message(cx, Some("you hear a clunk"))?;
        Ok(())
    }
    pub fn name_to_msg(&self, cx: &Cx, lever_name: Option<String>) -> Result<String> {
        let length: i32 = text::length(&nn(&lever_name)?);
        return Ok(format!(
            "{} {}",
            fastrsc_java::string::to_lower_case(&text::substring(&nn(&lever_name)?, 0, length - 1)?),
            text::substring_from(&nn(&lever_name)?, length - 1)?
        ));
    }
    pub async fn oddenstein_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                -1 | 0 => {
                    let choices: List<String> = List::new();
                    choices.add("What does this machine do?".to_string());
                    choices.add("Is this your house?".to_string());
                    if nn(&config(cx)?)?.a_bone_to_pick(cx)? {
                        let stage: i32 = ABoneToPick::get_stage(cx, player)?;
                        if stage == ABoneToPick::HEARD_AMAZING_SONG {
                            choices.add("Can you help me get rid of some annoying skeletons?".to_string());
                        } else if stage == ABoneToPick::TALKED_TO_ODDENSTEIN {
                            choices.add("About the Bonecrusher".to_string());
                        } else if (stage == ABoneToPick::FINISHED_BONECRUSHER)
                            && (!ifheld_player_i32(cx, player, ItemId::BONECRUSHER.id())?)
                        {
                            choices.add("I've lost the Bonecrusher!".to_string());
                        }
                    }
                    // Retrieve bonecrusher post-quest
                    // Don't need to check for config because this will always be false if the player hasn't done the event
                    if (ABoneToPick::get_stage(cx, player)? == ABoneToPick::COMPLETED)
                        && (!ifheld_player_i32(cx, player, ItemId::BONECRUSHER.id())?)
                    {
                        choices.add("I've lost the Bonecrusher!".to_string());
                    }
                    npcsay(cx, Some(player), Some(n), &["Be careful in here", "Lots of dangerous equipment in here"])
                        .await?;
                    let choice: i32 = multi(cx, player, Some(n), &choices.to_array().to_vec()).await?;
                    if choice == 0 {
                        Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::MACHINE)).await?;
                    } else if choice == 1 {
                        Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::HOUSE)).await?;
                    } else if choice == 2 {
                        ABoneToPick::oddenstein_dialogue(cx, player, n).await?;
                    }
                }
                1 => {
                    let s1_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["I'm looking for a guy called Ernest", "What do this machine do?", "Is this your house?"],
                    )
                    .await?;
                    //do not send over
                    if s1_menu == 0 {
                        say(cx, Some(player), Some(n), &["I'm looking for a guy called Ernest"]).await?;
                        Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::LOOKING_FOR_ERNEST)).await?;
                    } else if s1_menu == 1 {
                        say(cx, Some(player), Some(n), &["What does this machine do?"]).await?;
                        Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::MACHINE)).await?;
                    } else if s1_menu == 2 {
                        say(cx, Some(player), Some(n), &["Is this your house?"]).await?;
                        Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::HOUSE)).await?;
                    }
                }
                2 => {
                    npcsay(cx, Some(player), Some(n), &["Have you found anything yet?"]).await?;
                    // no items
                    if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RUBBER_TUBE.id(), Some(false))?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PRESSURE_GAUGE.id(),
                            Some(false),
                        )?))
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OIL_CAN.id(), Some(false))?)
                    {
                        say(cx, Some(player), Some(n), &["I'm afraid I don't have any yet!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I need a rubber tube, a pressure gauge and a can of oil",
                                "Then your friend can stop being a chicken",
                            ],
                        )
                        .await?;
                    } else {
                        // all items
                        if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RUBBER_TUBE.id(), Some(false))?
                            && player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::PRESSURE_GAUGE.id(),
                                Some(false),
                            )?)
                            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OIL_CAN.id(), Some(false))?
                        {
                            say(cx, Some(player), Some(n), &["I have everything"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Give em here then"]).await?;
                            // 5 ticks after each line, the parts taken with the machine's start,
                            // a deliberate deviation (design §2, U216). The chicken is found when the parts are taken.
                            mes(cx, &["You give a rubber tube, a pressure gauge and a can of oil to the Professer"])?;
                            delay(cx, 5).await?;
                            let chicken: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ERNEST_CHICKEN.id(), 20)?;
                            if chicken.is_some() {
                                // The machine parts may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                                if ((!ifheld(cx, player, ItemId::RUBBER_TUBE.id(), 1)?)
                                    || (!ifheld(cx, player, ItemId::PRESSURE_GAUGE.id(), 1)?))
                                    || (!ifheld(cx, player, ItemId::OIL_CAN.id(), 1)?)
                                {
                                    return Ok(());
                                }
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::RUBBER_TUBE.id())?))?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PRESSURE_GAUGE.id())?))?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::OIL_CAN.id())?))?;
                            }
                            mes(cx, &["Oddenstein starts up the machine"])?;
                            delay(cx, 5).await?;
                            mes(cx, &["The machine hums and shakes"])?;
                            delay(cx, 5).await?;
                            mes(cx, &["Suddenly a ray shoots out of the machine at the chicken"])?;
                            delay(cx, 5).await?;
                            if chicken.is_some() {
                                // The chicken is the scene's from its pick, so no other player's machine finds it; one removed in the
                                // waits all the same gives the parts back, a deliberate deviation (design §2, U216).
                                if nn(&chicken)?.is_removed(cx)? {
                                    give(cx, Some(player), ItemId::RUBBER_TUBE.id(), 1)?;
                                    give(cx, Some(player), ItemId::PRESSURE_GAUGE.id(), 1)?;
                                    give(cx, Some(player), ItemId::OIL_CAN.id(), 1)?;
                                    return Ok(());
                                }
                                let ernest: Option<Npc> = changenpc(cx, chicken, NpcId::ERNEST.id(), true)?;
                                self.delayed_change_ernest(cx, player, ernest)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    ernest,
                                    &[
                                        "Thank you sir",
                                        "It was dreadfully irritating being a chicken",
                                        "How can I ever thank you?",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), ernest, &["Well a cash reward is always nice"]).await?;
                                npcsay(cx, Some(player), ernest, &["Of course, of course"]).await?;
                                mes(cx, &["Ernest hands you 300 coins"])?;
                                delay(cx, 3).await?;
                                player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
                            }
                        } else {
                            // some items
                            say(cx, Some(player), Some(n), &["I have found some of the things you need:"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::OIL_CAN.id())? {
                                say(cx, Some(player), Some(n), &["I have a can of oil"]).await?;
                            }
                            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PRESSURE_GAUGE.id())? {
                                say(cx, Some(player), Some(n), &["I have a pressure gauge"]).await?;
                            }
                            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RUBBER_TUBE.id())? {
                                say(cx, Some(player), Some(n), &["I have a rubber tube"]).await?;
                            }
                            npcsay(cx, Some(player), Some(n), &["Well that's a start", "You still need to find"])
                                .await?;
                            if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::OIL_CAN.id())? {
                                npcsay(cx, Some(player), Some(n), &["A can of oil"]).await?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RUBBER_TUBE.id())? {
                                npcsay(cx, Some(player), Some(n), &["A rubber tube"]).await?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PRESSURE_GAUGE.id())? {
                                npcsay(cx, Some(player), Some(n), &["A Pressure Gauge"]).await?;
                            }
                            say(cx, Some(player), Some(n), &["Ok I'll try and find them"]).await?;
                        }
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        match c_id {
            Oddenstein::HOUSE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["No, I'm just one of the tenants", "It belongs to the count", "Who lives in the basement"],
                )
                .await?;
            }
            Oddenstein::MACHINE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Nothing at the moment",
                        "As it's broken",
                        "It's meant to be a transmutation machine",
                        "It has also spent time as a time travel machine",
                        "And a dramatic lightning generator",
                        "And a thing for generating monsters",
                    ],
                )
                .await?;
            }
            Oddenstein::LOOKING_FOR_ERNEST => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Ah Ernest, top notch bloke", "He's helping me with my experiments"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["So you know where he is then?"]).await?;
                npcsay(cx, Some(player), Some(n), &["He's that chicken over there"]).await?;
                say(cx, Some(player), Some(n), &["Ernest is a chicken?", "Are you sure?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh he isn't normally a chicken",
                        "Or at least he wasn't",
                        "Until he helped me test my pouletmorph machine",
                        "It was originally going to be called a transmutation machine",
                        "But after testing Pouletmorph seems more appropriate",
                    ],
                )
                .await?;
                let choices: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I'm glad Veronica didn't actually get engaged to a chicken", "Change him back this instant"],
                )
                .await?;
                if choices == 0 {
                    npcsay(cx, Some(player), Some(n), &["Who's Veronica?"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ernest's fiancee", "She probably doesn't want to marry a chicken"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["Ooh I dunno", "She could have free eggs for breakfast"])
                        .await?;
                    say(cx, Some(player), Some(n), &["I think you'd better change him back"]).await?;
                    Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::CHANGEBACK)).await?;
                } else if choices == 1 {
                    Box::pin(self.oddenstein_dialogue(cx, player, n, Oddenstein::CHANGEBACK)).await?;
                }
            }
            Oddenstein::CHANGEBACK => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Um it's not so easy",
                        "My machine is broken",
                        "And the house gremlins",
                        "Have run off with some vital bits",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Well I can look out for them"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "That would be a help",
                        "They'll be somewhere in the manor house or its grounds",
                        "The gremlins never go further than the entrance gate",
                        "I'm missing the pressure gauge and a rubber tube",
                        "They've also taken my oil can",
                        "Which I'm going to need to get this thing started again",
                    ],
                )
                .await?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn delayed_change_ernest(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let caught3: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_world_player_i32_str_duplication_strategy_with(
                        cx,
                        player.get_world(cx)?,
                        None,
                        nn(&config(cx)?)?.game_tick(cx)? * 98,
                        "Ernest Chicken Delayed Change Ernest",
                        DuplicationStrategy::ALLOW_MULTIPLE,
                        Rc::new(ErnestTheChickenAnon1 { outer: self.rc(), n: n.clone() }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })();
        if let Err(e) = caught3 {
            if e.is(Throwable::Exception) {
                cx.statics::<ErnestTheChickenStatics>()?.logger.get().catching(cx, e.clone())?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
    pub async fn veronica_dialogue(&self, cx: &Cx, player: Player, n: Npc, i: i32) -> Result<()> {
        if i == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Can you please help me?", "I'm in a terrible spot of trouble"],
                    )
                    .await?;
                    let choice: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Aha, sounds like a quest. I'll help", "No, I'm looking for something to kill"],
                    )
                    .await?;
                    //do not send over
                    if choice == 0 {
                        say(cx, Some(player), Some(n), &["Aha, sounds like a quest", "I'll help"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes yes I suppose it is a quest",
                                "My fiance Ernest and I came upon this house here",
                                "Seeing as we were a little lost",
                                "Ernest decided to go in and ask for directions",
                                "That was an hour ago",
                                "That house looks very spooky",
                                "Can you go and see if you can find him for me?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Ok, I'll see what I can do"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Thank you, thank you", "I'm very grateful"]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                    } else if choice == 1 {
                        say(cx, Some(player), Some(n), &["No, I'm looking for something to kill"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Oooh you violent person you"]).await?;
                    }
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["Have you found my sweetheart yet?"]).await?;
                    say(cx, Some(player), Some(n), &["No, not yet"]).await?;
                }
                2 => {
                    npcsay(cx, Some(player), Some(n), &["Have you found my sweetheart yet?"]).await?;
                    say(cx, Some(player), Some(n), &["Yes, he's a chicken"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I know he's not exactly brave", "But I think you're being a little harsh"],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["No no he's been turned into an actual chicken", "By a mad scientist"],
                    )
                    .await?;
                    // Her line with the shriek, a deliberate deviation (design §2, U216).
                    mes(cx, &["Veronica lets out an ear piecing shreek"])?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Eeeeek", "My poor darling", "Why must these things happen to us?"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Well I'm doing my best to turn him back"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well be quick", "I'm sure being a chicken can't be good for him"],
                    )
                    .await?;
                }
                -1 => {
                    npcsay(cx, Some(player), Some(n), &["Thank you for rescuing Ernest"]).await?;
                    say(cx, Some(player), Some(n), &["Where is he now?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Oh he went off to talk to some green warty guy", "I'm sure he'll be back soon"],
                    )
                    .await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl QuestInterface for ErnestTheChicken {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::ERNEST_THE_CHICKEN);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Ernest the chicken".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.ernest_the_chicken.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 300)?))?;
            if player.get_config(cx)?.influence_instead_qp(cx)? {
                player.message(cx, Some("Well done. You have completed the machine quest"))?;
            } else {
                player.message(cx, Some("Well done. You have completed the Ernest the chicken quest"))?;
            }
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.ernest_the_chicken.get().reward(cx)?;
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
impl OpBoundTrigger for ErnestTheChicken {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        if (obj.get_id(cx)? >= 25) && (obj.get_id(cx)? <= 29) {
            return Ok(true);
        }
        if (obj.get_id(cx)? >= 31) && (obj.get_id(cx)? <= 36) {
            return Ok(true);
        }
        if ((obj.get_id(cx)? == 30) && (obj.get_x(cx)? == 226)) && (obj.get_y(cx)? == 3378) {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let c: Cache = player.get_cache(cx)?;
            match obj.get_id(cx)? {
                35 => {
                    //only allow is player is stuck, otherwise promote using key
                    if ((player.get_x(cx)? == 211) && (player.get_y(cx)? == 545))
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CLOSET_KEY.id(), Some(false))?)
                    {
                        do_door(cx, obj, player)?;
                        player.message(cx, Some("You go through the door"))?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                36 => {
                    if player.get_y(cx)? >= 553 {
                        do_door(cx, obj, player)?;
                        delay(cx, 5).await?;
                        player.message(cx, Some("The door slams behind you!"))?;
                    } else {
                        player.message(cx, Some("The door won't open"))?;
                    }
                }
                29 => {
                    if ((((((((((c.has_key(cx, Some("LeverA"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverC"))?)
                        && c.has_key(cx, Some("LeverD"))?)
                        && c.has_key(cx, Some("LeverE"))?)
                        && c.has_key(cx, Some("LeverF"))?)
                        && (!c.get_boolean(cx, Some("LeverA"))?))
                        && (!c.get_boolean(cx, Some("LeverB"))?))
                        && c.get_boolean(cx, Some("LeverC"))?)
                        && c.get_boolean(cx, Some("LeverD"))?)
                        && (!c.get_boolean(cx, Some("LeverE"))?))
                        && c.get_boolean(cx, Some("LeverF"))?
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                28 => {
                    if c.has_key(cx, Some("LeverD"))? && c.get_boolean(cx, Some("LeverD"))? {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                25 => {
                    if ((((((((((c.has_key(cx, Some("LeverA"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverC"))?)
                        && c.has_key(cx, Some("LeverD"))?)
                        && c.has_key(cx, Some("LeverE"))?)
                        && c.has_key(cx, Some("LeverF"))?)
                        && (!c.get_boolean(cx, Some("LeverA"))?))
                        && (!c.get_boolean(cx, Some("LeverB"))?))
                        && (!c.get_boolean(cx, Some("LeverC"))?))
                        && c.get_boolean(cx, Some("LeverD"))?)
                        && c.get_boolean(cx, Some("LeverE"))?)
                        && c.get_boolean(cx, Some("LeverF"))?
                    {
                        do_door(cx, obj, player)?;
                    } else if ((((((((((c.has_key(cx, Some("LeverA"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverC"))?)
                        && c.has_key(cx, Some("LeverD"))?)
                        && c.has_key(cx, Some("LeverE"))?)
                        && c.has_key(cx, Some("LeverF"))?)
                        && (!c.get_boolean(cx, Some("LeverA"))?))
                        && (!c.get_boolean(cx, Some("LeverB"))?))
                        && c.get_boolean(cx, Some("LeverC"))?)
                        && c.get_boolean(cx, Some("LeverD"))?)
                        && c.get_boolean(cx, Some("LeverE"))?)
                        && c.get_boolean(cx, Some("LeverF"))?
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                26 => {
                    if ((((c.has_key(cx, Some("LeverF"))? && c.has_key(cx, Some("LeverD"))?)
                        && c.has_key(cx, Some("LeverB"))?)
                        && c.get_boolean(cx, Some("LeverF"))?)
                        && c.get_boolean(cx, Some("LeverD"))?)
                        && (!c.get_boolean(cx, Some("LeverB"))?)
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                27 => {
                    if ((((c.has_key(cx, Some("LeverA"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverD"))?)
                        && c.get_boolean(cx, Some("LeverA"))?)
                        && c.get_boolean(cx, Some("LeverB"))?)
                        && c.get_boolean(cx, Some("LeverD"))?
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                31 => {
                    // Need to make Lever work xD haha brb
                    if ((((c.has_key(cx, Some("LeverD"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverF"))?)
                        && c.get_boolean(cx, Some("LeverD"))?)
                        && (!c.get_boolean(cx, Some("LeverB"))?))
                        && (!c.get_boolean(cx, Some("LeverF"))?)
                    {
                        // easiet
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                32 => {
                    // first door on the right
                    if ((((((((((c.has_key(cx, Some("LeverA"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverC"))?)
                        && c.has_key(cx, Some("LeverD"))?)
                        && c.has_key(cx, Some("LeverE"))?)
                        && c.has_key(cx, Some("LeverF"))?)
                        && c.get_boolean(cx, Some("LeverA"))?)
                        && c.get_boolean(cx, Some("LeverB"))?)
                        && (!c.get_boolean(cx, Some("LeverC"))?))
                        && (!c.get_boolean(cx, Some("LeverD"))?))
                        && (!c.get_boolean(cx, Some("LeverE"))?))
                        && (!c.get_boolean(cx, Some("LeverF"))?)
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                33 => {
                    // second door from the right
                    if ((c.has_key(cx, Some("LeverC"))? && c.has_key(cx, Some("LeverD"))?)
                        && (!c.get_boolean(cx, Some("LeverC"))?))
                        && c.get_boolean(cx, Some("LeverD"))?
                    {
                        do_door(cx, obj, player)?;
                    } else if ((((((((((c.has_key(cx, Some("LeverA"))? && c.has_key(cx, Some("LeverB"))?)
                        && c.has_key(cx, Some("LeverC"))?)
                        && c.has_key(cx, Some("LeverD"))?)
                        && c.has_key(cx, Some("LeverE"))?)
                        && c.has_key(cx, Some("LeverF"))?)
                        && (!c.get_boolean(cx, Some("LeverA"))?))
                        && (!c.get_boolean(cx, Some("LeverB"))?))
                        && c.get_boolean(cx, Some("LeverC"))?)
                        && c.get_boolean(cx, Some("LeverD"))?)
                        && (!c.get_boolean(cx, Some("LeverE"))?))
                        && c.get_boolean(cx, Some("LeverF"))?
                    {
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                _ => {}
            }
            if ((obj.get_id(cx)? == 30) && (obj.get_x(cx)? == 226)) && (obj.get_y(cx)? == 3378) {
                if ((c.has_key(cx, Some("LeverF"))? && c.has_key(cx, Some("LeverE"))?)
                    && c.get_boolean(cx, Some("LeverF"))?)
                    && (!c.get_boolean(cx, Some("LeverE"))?)
                {
                    do_door(cx, obj, player)?;
                } else {
                    player.message(cx, Some("The door is locked"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for ErnestTheChicken {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        match obj.get_id(cx)? {
            36 => {
                return Ok(true);
            }
            QuestObjects::LEVERA
            | QuestObjects::LEVERB
            | QuestObjects::LEVERC
            | QuestObjects::LEVERD
            | QuestObjects::LEVERE
            | QuestObjects::LEVERF => {
                return Ok(true);
            }
            _ => {}
        }
        return Ok(((obj.get_id(cx)? == QuestObjects::FOUNTAIN) || (obj.get_id(cx)? == QuestObjects::COMPOST))
            || (obj.get_id(cx)? == QuestObjects::LADDER));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                QuestObjects::LADDER => {
                    if ((((player.get_cache(cx)?.has_key(cx, Some("LeverA"))?
                        || player.get_cache(cx)?.has_key(cx, Some("LeverB"))?)
                        || player.get_cache(cx)?.has_key(cx, Some("LeverC"))?)
                        || player.get_cache(cx)?.has_key(cx, Some("LeverD"))?)
                        || player.get_cache(cx)?.has_key(cx, Some("LeverE"))?)
                        || player.get_cache(cx)?.has_key(cx, Some("LeverF"))?
                    {
                        player.get_cache(cx)?.remove(cx, Some("LeverA"))?;
                        player.get_cache(cx)?.remove(cx, Some("LeverB"))?;
                        player.get_cache(cx)?.remove(cx, Some("LeverC"))?;
                        player.get_cache(cx)?.remove(cx, Some("LeverD"))?;
                        player.get_cache(cx)?.remove(cx, Some("LeverE"))?;
                        player.get_cache(cx)?.remove(cx, Some("LeverF"))?;
                    }
                    player.message(cx, Some("You climb up the ladder"))?;
                    player.teleport_i32_i32_bool(cx, 223, 554, false)?;
                }
                QuestObjects::FOUNTAIN => {
                    if player.get_cache(cx)?.has_key(cx, Some("poisoned_fountain"))? {
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PRESSURE_GAUGE.id(), None)? {
                            say(
                                cx,
                                Some(player),
                                None,
                                &["There seems to be a pressure gauge in here", "There are also some dead fish"],
                            )
                            .await?;
                            player.message(cx, Some("you get the pressure gauge from the fountain"))?;
                            give(cx, Some(player), ItemId::PRESSURE_GAUGE.id(), 1)?;
                        } else {
                            player.message(cx, Some("It's full of dead fish"))?;
                        }
                    } else {
                        say(
                            cx,
                            Some(player),
                            None,
                            &[
                                "There seems to be a pressure gauge in here",
                                "There are a lot of Pirhanas in there though",
                                "I can't get the gauge out",
                            ],
                        )
                        .await?;
                    }
                }
                QuestObjects::COMPOST => {
                    player.message(cx, Some("I'm not looking through that with my hands"))?;
                }
                QuestObjects::LEVERA
                | QuestObjects::LEVERB
                | QuestObjects::LEVERC
                | QuestObjects::LEVERD
                | QuestObjects::LEVERE
                | QuestObjects::LEVERF => {
                    if fastrsc_java::string::equals_ignore_case(&command, "pull") {
                        self.do_lever(cx, player, obj.get_id(cx)?)?;
                    } else if fastrsc_java::string::equals_ignore_case(&command, "inspect") {
                        self.inspect_lever(cx, player, obj.get_id(cx)?)?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for ErnestTheChicken {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::VERONICA.id()) || (n.get_id(cx)? == NpcId::PROFESSOR_ODDENSTEIN.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match NpcId::get_by_id(cx, n.get_id(cx)?)? {
                NpcId::VERONICA => {
                    self.veronica_dialogue(cx, player, n, -1).await?;
                }
                NpcId::PROFESSOR_ODDENSTEIN => {
                    self.oddenstein_dialogue(cx, player, n, -1).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for ErnestTheChicken {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::CLOSET_KEY.id()) && (obj.get_id(cx)? == 35));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::CLOSET_KEY.id()) && (obj.get_id(cx)? == 35) {
                do_door(cx, obj, player)?;
                player.message(cx, Some("You unlock the door"))?;
                player.message(cx, Some("You go through the door"))?;
                thinkbubble(cx, Some(item))?;
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for ErnestTheChicken {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, ItemId::FISH_FOOD.id(), ItemId::POISON.id())?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if compare_items_ids(cx, item1, item2, ItemId::FISH_FOOD.id(), ItemId::POISON.id())? {
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FISH_FOOD.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POISON.id())?))?;
                give(cx, Some(player), ItemId::POISONED_FISH_FOOD.id(), 1)?;
                player.message(cx, Some("You poison the fish food"))?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for ErnestTheChicken {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == QuestObjects::FOUNTAIN)
            && (item.get_catalog_id(cx)? == ItemId::POISONED_FISH_FOOD.id()))
            || ((obj.get_id(cx)? == QuestObjects::FOUNTAIN) && (item.get_catalog_id(cx)? == ItemId::FISH_FOOD.id())))
            || ((obj.get_id(cx)? == QuestObjects::COMPOST) && (item.get_catalog_id(cx)? == ItemId::SPADE.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == QuestObjects::FOUNTAIN)
                && (item.get_catalog_id(cx)? == ItemId::POISONED_FISH_FOOD.id())
            {
                // The fish food taken with the line, then 7 ticks to the eating and 8 to the deaths,
                // a deliberate deviation (design §2, U216).
                mes(cx, &["You pour the poisoned fish food into the fountain"])?;
                // A removal that misses poisons nothing, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POISONED_FISH_FOOD.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                delay(cx, 7).await?;
                mes(cx, &["You see the pirhanas eating the food"])?;
                delay(cx, 8).await?;
                mes(cx, &["The pirhanas drop dead and float to the surface"])?;
                delay(cx, 3).await?;
                if !player.get_cache(cx)?.has_key(cx, Some("poisoned_fountain"))? {
                    player.get_cache(cx)?.store(cx, Some("poisoned_fountain"), true)?;
                }
            } else if (obj.get_id(cx)? == QuestObjects::FOUNTAIN)
                && (item.get_catalog_id(cx)? == ItemId::FISH_FOOD.id())
            {
                // The fish food taken with the line, then 7 ticks to the eating and 8 to the hunger,
                // a deliberate deviation (design §2, U216).
                mes(cx, &["You pour the fish food into the fountain"])?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FISH_FOOD.id())?))?;
                delay(cx, 7).await?;
                mes(cx, &["You see the pirhanas eating the food"])?;
                delay(cx, 8).await?;
                mes(cx, &["The pirhanas seem hungrier than ever"])?;
                delay(cx, 3).await?;
            } else {
                //nothing happens every other item
                if obj.get_id(cx)? == QuestObjects::FOUNTAIN {
                    mes(cx, &["Nothing interesting happens"])?;
                    delay(cx, 3).await?;
                }
            }
            if (obj.get_id(cx)? == QuestObjects::COMPOST) && (item.get_catalog_id(cx)? == ItemId::SPADE.id()) {
                if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CLOSET_KEY.id(), None)?)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? > 0)
                {
                    mes(cx, &["You dig through the compost heap"])?;
                    delay(cx, 3).await?;
                    // The key with the line, a deliberate deviation (design §2, U216).
                    mes(cx, &["You find a small key"])?;
                    give(cx, Some(player), ItemId::CLOSET_KEY.id(), 1)?;
                } else {
                    mes(cx, &["You dig through the compost heap"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You find nothing of interest"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
pub struct ErnestTheChickenAnon1 {
    outer: Rc<ErnestTheChicken>,
    n: Option<Npc>,
}
impl SingleEventHooks for ErnestTheChickenAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        changenpc(cx, self.n, NpcId::ERNEST_CHICKEN.id(), true)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.free.ErnestTheChicken$1"
    }
}
pub struct QuestObjects {
    me: Weak<QuestObjects>,
}
impl QuestObjects {
    // ID: 86 fountain - coords: 223,
    pub const LADDER: i32 = 130;
    // ID: 86 fountain - coords: 226,
    pub const FOUNTAIN: i32 = 86;
    // ID: 134 compost heap - coords:
    pub const COMPOST: i32 = 134;
    // ID: 124 LeverA - coords: 225,
    pub const LEVERA: i32 = 124;
    // ID: 125 LeverB - coords: 222,
    pub const LEVERB: i32 = 125;
    // ID: 126 LeverC - coords: 222,
    pub const LEVERC: i32 = 126;
    // ID: 127 LeverD - coords: 223,
    pub const LEVERD: i32 = 127;
    // ID: 128 Lever E - coords: 229,
    pub const LEVERE: i32 = 128;
    // ID: 129 Lever F - coords: 230,
    pub const LEVERF: i32 = 129;
    pub fn new(cx: &Cx) -> Result<Rc<QuestObjects>> {
        Ok(Rc::new_cyclic(|me| QuestObjects { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<QuestObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
// 3385
// 565
// 230, 552
// 3386
// 3382
// 3378
// 3375
// 3375
// 3376
/*
 * ID: 32 door - coords: 223, 3381 ID: 27 door - coords: 225, 3379 ID:
 * 25 door - coords: 225, 3376 ID: 33 door - coords: 226, 3381 ID: 30
 * door - coords: 226, 3378 ID: 28 door - coords: 228, 3379 ID: 26 door
 * - coords: 228, 3376 ID: 31 door - coords: 229, 3378 ID: 29 door -
 * coords: 228, 3382
 */
pub struct Oddenstein {
    me: Weak<Oddenstein>,
}
impl Oddenstein {
    pub const HOUSE: i32 = 0;
    pub const MACHINE: i32 = 1;
    pub const LOOKING_FOR_ERNEST: i32 = 2;
    pub const ENGAGED: i32 = 3;
    pub const CHANGEBACK: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<Oddenstein>> {
        Ok(Rc::new_cyclic(|me| Oddenstein { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Oddenstein> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
