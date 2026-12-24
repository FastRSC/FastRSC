// Translated from fastrsc/content/plugins/authentic/quests/free/ShieldOfArrav.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::npcs::varrock::man_phoenix::ManPhoenix;
use crate::plugins::custom::minigames::army_of_obscurity::ArmyOfObscurity;
use crate::plugins::custom::quests::free::peeling_the_onion::PeelingTheOnion;
use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use crate::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ShieldOfArrav {
    me: Weak<ShieldOfArrav>,
}
impl ShieldOfArrav {
    pub const BLACK_ARM: i32 = 0;
    pub const PHOENIX_GANG: i32 = 1;
    pub const BLACK_ARM_COMPLETE: i32 = -2;
    pub const PHOENIX_COMPLETE: i32 = -1;
    pub const BLACKARM_MISSION: i32 = 1;
    pub const PHOENIX_MISSION: i32 = 2;
    pub const ANY_MISSION: i32 = 3;
    //84 & 85 black arm
    pub const PHOENIX_CHEST_OPEN: i32 = 81;
    pub const PHOENIX_CHEST_CLOSED: i32 = 82;
    pub const BARM_CUPBOARD_OPEN: i32 = 85;
    pub const BARM_CUPBOARD_CLOSED: i32 = 84;
    pub fn new(cx: &Cx) -> Result<Rc<ShieldOfArrav>> {
        Ok(Rc::new_cyclic(|me| ShieldOfArrav { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShieldOfArrav> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn is_black_arm_gang(cx: &Cx, player: Player) -> Result<bool> {
        return Ok(ShieldOfArrav::in_gang(cx, player, ShieldOfArrav::BLACK_ARM)?
            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)?
                == ShieldOfArrav::BLACK_ARM_COMPLETE));
    }
    pub fn is_phoenix_gang(cx: &Cx, player: Player) -> Result<bool> {
        return Ok(ShieldOfArrav::in_gang(cx, player, ShieldOfArrav::PHOENIX_GANG)?
            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)?
                == ShieldOfArrav::PHOENIX_COMPLETE));
    }
    /// Whether the gang stored is that one. A gang stored as no number, which only a fixture or {@code ::setcache} makes,
    /// is neither, a deliberate deviation (design §2, U76).
    pub fn in_gang(cx: &Cx, player: Player, gang: i32) -> Result<bool> {
        let caught1: Result<()> = 'try1: {
            return Ok(tri!('try1, tri!('try1, player.get_cache(cx)).has_key(cx, Some("arrav_gang")))
                && (tri!('try1, tri!('try1, player.get_cache(cx)).get_int(cx, "arrav_gang")) == gang));
            Ok(())
        };
        if let Err(not_a_number) = caught1 {
            if not_a_number.is(Throwable::IllegalArgumentException) {
                return Ok(false);
            } else {
                return Err(not_a_number);
            }
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
    pub async fn katrine_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            let mut choice: i32 = 0;
            let stage: i32 = player.get_quest_stage_quest_interface(cx, self.rc())?;
            if ((stage == 4) && ShieldOfArrav::is_black_arm_gang(cx, player)?)
                || (player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?
                    && ((player.get_cache(cx)?.get_int(cx, "arrav_mission")? & 1) == ShieldOfArrav::BLACKARM_MISSION))
            {
                if ifheld(cx, player, ItemId::PHOENIX_CROSSBOW.id(), 2)? {
                    npcsay(cx, Some(player), Some(n), &["Have you got those crossbows for me yet?"]).await?;
                    say(cx, Some(player), Some(n), &["Yes I have"]).await?;
                    player.message(cx, Some("You give the crossbows to katrine"))?;
                    // The crossbows may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                    if !ifheld(cx, player, ItemId::PHOENIX_CROSSBOW.id(), 2)? {
                        return Ok(());
                    }
                    for i in 0..2 {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::PHOENIX_CROSSBOW.id())?))?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ok you can join our gang now", "Feel free to enter any the rooms of the ganghouse"],
                    )
                    .await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("arrav_gang"))? {
                        // player got traded the crossbows or had them before starting mission
                        player.get_cache(cx)?.set(cx, "arrav_gang", ShieldOfArrav::BLACK_ARM)?;
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))? {
                        player.get_cache(cx)?.remove(cx, Some("arrav_mission"))?;
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("spoken_tramp"))? {
                        player.get_cache(cx)?.remove(cx, Some("spoken_tramp"))?;
                    }
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::PHOENIX_CROSSBOW.id(),
                    Some(false),
                )? {
                    npcsay(cx, Some(player), Some(n), &["Have you got those crossbows for me yet?"]).await?;
                    say(cx, Some(player), Some(n), &["I have one"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I need two", "Come back when you have them"]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Have you got those crossbows for me yet?"]).await?;
                    say(cx, Some(player), Some(n), &["No I haven't found them yet"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I need two crossbows",
                            "Stolen from the phoenix gang weapons stash",
                            "which if you head east for a bit",
                            "Is a building on the south side of the road",
                        ],
                    )
                    .await?;
                }
            } else if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? >= 5)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? < 0))
                && ShieldOfArrav::is_black_arm_gang(cx, player)?
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)? > 0 {
                    if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MASTER_THIEF_ARMBAND.id(), None)?)
                        && player.get_cache(cx)?.has_key(cx, Some("armband"))?
                    {
                        say(cx, Some(player), Some(n), &["I have lost my master thief armband"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Well I have a spare", "Don't lose it again"]).await?;
                        give(cx, Some(player), ItemId::MASTER_THIEF_ARMBAND.id(), 1)?;
                        return Ok(());
                    }
                    say(cx, Some(player), Some(n), &["Hey"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Hey"]).await?;
                    if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CANDLESTICK.id(), Some(false))?
                        && player.get_cache(cx)?.has_key(cx, Some("looted_grip"))?)
                        && (!player.get_cache(cx)?.has_key(cx, Some("armband"))?)
                    {
                        let choice3: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Who are all those people in there?", "I have a candlestick now"],
                        )
                        .await?;
                        if choice3 == 0 {
                            npcsay(cx, Some(player), Some(n), &["They're just various rogues and thieves"]).await?;
                            say(cx, Some(player), Some(n), &["They don't say a lot"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Nope"]).await?;
                        } else if choice3 == 1 {
                            npcsay(cx, Some(player), Some(n), &["Wow is it really it?"]).await?;
                            player.message(cx, Some("Katrine takes hold of the candlestick and examines it"))?;
                            // The candlestick may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::CANDLESTICK.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "This really is a fine bit of thievery",
                                    "Thieves have been trying to get hold of this 1 for a while",
                                    "You wanted to be ranked as master thief didn't you?",
                                    "Well I guess this just about ranks as good enough",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("Katrine gives you a master thief armband"))?;
                            give(cx, Some(player), ItemId::MASTER_THIEF_ARMBAND.id(), 1)?;
                            player.get_cache(cx)?.store(cx, Some("armband"), true)?;
                        }
                        return Ok(());
                    }
                    let choice2: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Who are all those people in there?", "Is there anyway I can get the rank of master thief?"],
                    )
                    .await?;
                    //do not send over
                    if choice2 == 0 {
                        say(cx, Some(player), Some(n), &["Who are all those people in there?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["They're just various rogues and thieves"]).await?;
                        say(cx, Some(player), Some(n), &["They don't say a lot"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Nope"]).await?;
                    } else if choice2 == 1 {
                        say(cx, Some(player), Some(n), &["Is there any way I can get the rank of master thief?"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Master thief? We are the ambitious one aren't we?",
                                "Well you're going to have do something pretty amazing",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Anything you can suggest?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well some of the most coveted prizes in thiefdom right now",
                                "Are in the  pirate town of Brimhaven on Karamja",
                                "The pirate leader Scarface Pete",
                                "Has a pair of extremely rare valuable candlesticks",
                                "His security is very good",
                                "We of course have gang members in a town like Brimhaven",
                                "They may be able to help you",
                                "visit our hideout in the alleyway on palm street",
                                "To get in you will need to tell them the word four leafed clover",
                            ],
                        )
                        .await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("blackarm_mission"))? {
                            player.get_cache(cx)?.store(cx, Some("blackarm_mission"), true)?;
                        }
                    }
                } else {
                    say(cx, Some(player), Some(n), &["Hey"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Hey"]).await?;
                    let choice1: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Who are all those people in there?", "Teach me to be a top class criminal"],
                    )
                    .await?;
                    if choice1 == 0 {
                        npcsay(cx, Some(player), Some(n), &["They're just various rogues and thieves"]).await?;
                        say(cx, Some(player), Some(n), &["They don't say a lot"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Nope"]).await?;
                    } else if choice1 == 1 {
                        npcsay(cx, Some(player), Some(n), &["Teach yourself"]).await?;
                    }
                }
            } else if stage == 0 {
                say(cx, Some(player), Some(n), &["What is this place?"]).await?;
                npcsay(cx, Some(player), Some(n), &["It's a private business", "Can I help you at all?"]).await?;
                choice =
                    multi(cx, player, Some(n), &["What sort of business?", "I'm looking for fame and riches"]).await?;
                if choice == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["A small family business", "We give financial advice to other companies"],
                    )
                    .await?;
                } else if choice == 1 {
                    npcsay(cx, Some(player), Some(n), &["And you expect to find it up the backstreets of Varrock?"])
                        .await?;
                }
            } else if (stage >= 1) && (stage <= 3) {
                say(cx, Some(player), Some(n), &["What is this place?"]).await?;
                npcsay(cx, Some(player), Some(n), &["It's a private business", "Can I help you at all?"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("spoken_tramp"))? {
                    choice = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "I've heard you're the blackarm gang",
                            "What sort of business?",
                            "I'm looking for fame and riches",
                        ],
                    )
                    .await?;
                } else {
                    choice = multi(cx, player, Some(n), &["What sort of business?", "I'm looking for fame and riches"])
                        .await?;
                    if choice >= 0 {
                        choice += 1;
                    }
                }
                if choice == 0 {
                    Box::pin(self.katrine_dialogue(cx, player, n, Katrine::BLACKARM)).await?;
                } else if choice == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["A small family business", "We give financial advice to other companies"],
                    )
                    .await?;
                } else if choice == 2 {
                    npcsay(cx, Some(player), Some(n), &["And you expect to find it up the backstreets of Varrock?"])
                        .await?;
                }
            } else {
                npcsay(cx, Some(player), Some(n), &["You've got some guts coming here", "Phoenix guy"]).await?;
                player.message(cx, Some("Katrine Spits"))?;
                // 3 ticks to her next line, a deliberate deviation (design §2, U216).
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Now go away", "Or I'll make sure you 'aven't got those guts anymore"],
                )
                .await?;
            }
            return Ok(());
        }
        match c_id {
            Katrine::BLACKARM => {
                npcsay(cx, Some(player), Some(n), &["Who told you that?"]).await?;
                let mut choice: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "I'd rather not reveal my sources",
                        "It was the tramp outside",
                        "Everyone knows - its no great secret",
                    ],
                )
                .await?;
                //do not send over
                if choice == 0 {
                    say(cx, Some(player), Some(n), &["I'd rather not reveal my sources"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Yes, I can understand that", "So what do you want with us?"])
                        .await?;
                } else if choice == 1 {
                    say(cx, Some(player), Some(n), &["It was the tramp outside"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Is that guy still out there?",
                            "He's getting to be a nuisance",
                            "Remind me to send someone to kill him",
                            "So now you've found us",
                            "What do you want?",
                        ],
                    )
                    .await?;
                } else if choice == 2 {
                    say(cx, Some(player), Some(n), &["Everyone knows", "It's no great secret"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I thought we were safe back here"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Oh no, not at all", "It's so obvious", "Even the town guard have caught on"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Wow we must be obvious",
                            "I guess they'll be expecting bribes again soon in that case",
                            "Thanks for the information",
                            "Is there anything else you want to tell me?",
                        ],
                    )
                    .await?;
                }
                let choice1: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "I want to become a member of your gang",
                        "I want some hints for becoming a thief",
                        "I'm looking for the door out of here",
                    ],
                )
                .await?;
                //do not send over
                if choice1 == 0 {
                    say(cx, Some(player), Some(n), &["I want to become a member of your gang"]).await?;
                    Box::pin(self.katrine_dialogue(cx, player, n, Katrine::MEMBER)).await?;
                } else if choice1 == 1 {
                    say(cx, Some(player), Some(n), &["I want some hints for becomming a thief"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well I'm sorry luv",
                            "I'm not giving away any of my secrets",
                            "Not to none black arm members anyway",
                        ],
                    )
                    .await?;
                } else if choice1 == 2 {
                    say(cx, Some(player), Some(n), &["I'm looking for the door out of here"]).await?;
                    player.message(cx, Some("Katrine groans"))?;
                    // 3 ticks to her next line, a deliberate deviation (design §2, U216).
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(n), &["Try the one you just came in"]).await?;
                }
            }
            Katrine::MEMBER => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "How unusual",
                        "Normally we recruit for our gang",
                        "By watching local thugs and thieves in action",
                        "People don't normally waltz in here",
                        "Saying 'hello can I play' ",
                        "How can I be sure you can be trusted?",
                    ],
                )
                .await?;
                let choice11: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Well you can give me a try, can't you?", "Well people tell me I have an honest face"],
                )
                .await?;
                if choice11 == 0 {
                    npcsay(cx, Some(player), Some(n), &["I'm not so sure."]).await?;
                } else if choice11 == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "How unusual someone honest wanting to join a gang of thieves",
                            "Excuse me if i remain unconvinced",
                        ],
                    )
                    .await?;
                }
                Box::pin(self.katrine_dialogue(cx, player, n, Katrine::GIVETRY)).await?;
            }
            Katrine::GIVETRY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I think I may have a solution actually",
                        "Our rival gang - the phoenix gang",
                        "Has a weapons stash a little east of here",
                        "We're fresh out of crossbows",
                        "So if you could steal a couple of crossbows for us",
                        "It would be very much appreciated",
                        "Then I'll be happy to call you a black arm",
                    ],
                )
                .await?;
                let choice3: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Ok no problem", "Sounds a little tricky got anything easier?"],
                )
                .await?;
                //do not send over
                if choice3 == 0 {
                    say(cx, Some(player), Some(n), &["Ok no problem"]).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?
                        && ((player.get_cache(cx)?.get_int(cx, "arrav_mission")? & 1)
                            != ShieldOfArrav::BLACKARM_MISSION)
                    {
                        player.get_cache(cx)?.set(cx, "arrav_mission", ShieldOfArrav::ANY_MISSION)?;
                    } else if !player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))? {
                        player.get_cache(cx)?.set(cx, "arrav_mission", ShieldOfArrav::BLACKARM_MISSION)?;
                    }
                } else if choice3 == 1 {
                    say(cx, Some(player), Some(n), &["Sounds a little tricky", "Got anything easier?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "If you're not up to a little bit of danger",
                            "I don't think you've got anything to offer our gang",
                        ],
                    )
                    .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for ShieldOfArrav {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Shield of Arrav".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.shield_of_arrav.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_config(cx)?.influence_instead_qp(cx)? {
                player.message(cx, Some("Well done, you have completed the shield quest"))?;
            } else {
                player.message(cx, Some("Well done, you have completed the shield of Arrav quest"))?;
            }
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.shield_of_arrav.get().reward(cx)?;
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
            give(cx, Some(player), ItemId::COINS.id(), 600)?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for ShieldOfArrav {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::JONNY_THE_BEARD.id() {
                if player.get_cache(cx)?.has_key(cx, Some("arrav_mission"))?
                    && ((player.get_cache(cx)?.get_int(cx, "arrav_mission")? & 2) == ShieldOfArrav::PHOENIX_MISSION)
                {
                    player.get_cache(cx)?.set(cx, "arrav_gang", ShieldOfArrav::PHOENIX_GANG)?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV, 4)?;
                    player.get_cache(cx)?.remove(cx, Some("arrav_mission"))?;
                    player.get_cache(cx)?.remove(cx, Some("spoken_tramp"))?;
                }
            }
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::JONNY_THE_BEARD.id());
    }
}
impl OpBoundTrigger for ShieldOfArrav {
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 21) && (obj.get_y(cx)? == 533) {
                if ShieldOfArrav::is_black_arm_gang(cx, player)?
                    && (!((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? < 5)))
                {
                    player.message(cx, Some("You hear the door being unbarred"))?;
                    player.message(cx, Some("You go through the door"))?;
                    if player.get_y(cx)? >= 533 {
                        do_door(cx, obj, player)?;
                        player.teleport_i32_i32_bool(cx, 148, 532, false)?;
                    } else {
                        do_door(cx, obj, player)?;
                        player.teleport_i32_i32_bool(cx, 148, 533, false)?;
                    }
                } else {
                    player.message(cx, Some("The door won't open"))?;
                }
            } else if (obj.get_id(cx)? == 19) && (obj.get_y(cx)? == 3370) {
                let man: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::STRAVEN.id(), 20)?;
                if ShieldOfArrav::is_phoenix_gang(cx, player)? {
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? < 5)
                    {
                        if man.is_some() {
                            ManPhoenix::indirect_talk_to_straven(cx, player, man).await?;
                        }
                    } else {
                        if !player.get_config(cx)?.old_quest_mechanics(cx)? {
                            player.message(cx, Some("The door is opened for you"))?;
                            player.message(cx, Some("You go through the door"))?;
                            if player.get_y(cx)? <= 3369 {
                                do_door(cx, obj, player)?;
                                player.teleport_i32_i32_bool(cx, player.get_x(cx)?, player.get_y(cx)? + 1, false)?;
                            } else {
                                do_door(cx, obj, player)?;
                                player.teleport_i32_i32_bool(cx, player.get_x(cx)?, player.get_y(cx)? - 1, false)?;
                            }
                        } else {
                            if player.get_y(cx)? <= 3369 {
                                player.message(cx, Some("The door is locked"))?;
                                if player
                                    .get_carried_items(cx)?
                                    .has_catalog_id_i32(cx, ItemId::PHOENIX_GANG_KEY.id())?
                                    && player.get_config(cx)?.old_quest_mechanics(cx)?
                                {
                                    player.message(cx, Some("You need to use your key to open it"))?;
                                    return Ok(());
                                }
                            } else {
                                do_door(cx, obj, player)?;
                                player.teleport_i32_i32_bool(cx, player.get_x(cx)?, player.get_y(cx)? - 1, false)?;
                            }
                        }
                    }
                } else if ShieldOfArrav::is_black_arm_gang(cx, player)? {
                    if man.is_some() {
                        npcsay(cx, Some(player), man, &["hey get away from there", "Black arm dog"]).await?;
                        nn(&man)?.set_chasing(cx, Some(player))?;
                    }
                } else {
                    if man.is_some() {
                        ManPhoenix::indirect_talk_to_straven(cx, player, man).await?;
                    }
                }
            } else if (obj.get_id(cx)? == 20) && (obj.get_y(cx)? == 532) {
                player.message(cx, Some("The door is locked"))?;
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PHOENIX_GANG_WEAPON_KEY.id())? {
                    player.message(cx, Some("You need to use your key to open it"))?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        //door on phoenix gang entrance
        if (obj.get_id(cx)? == 19) && (obj.get_y(cx)? == 3370) {
            return Ok(true);
        }
        //door on black arm gang entrance
        if (obj.get_id(cx)? == 21) && (obj.get_y(cx)? == 533) {
            return Ok(true);
        }
        if (obj.get_id(cx)? == 20) && (obj.get_y(cx)? == 532) {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl OpInvTrigger for ShieldOfArrav {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::BOOK.id());
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                ItemId::BOOK => {
                    // 4 ticks after each of the eight long lines, a deliberate deviation (design §2, U216).
                    mes(cx, &["The shield of Arrav"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["By A.R.Wright"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Arrav is probably the best known hero of the 4th age."])?;
                    delay(cx, 4).await?;
                    mes(cx, &["One surviving artifact from the 4th age is a fabulous shield."])?;
                    delay(cx, 4).await?;
                    mes(cx, &["This shield is believed to have once belonged to Arrav"])?;
                    delay(cx, 4).await?;
                    mes(cx, &["And is now indeed known as the shield of Arrav."])?;
                    delay(cx, 4).await?;
                    mes(cx, &["For 150 years it was the prize piece in the royal museum of Varrock."])?;
                    delay(cx, 4).await?;
                    mes(cx, &["However in the year 143 of the 5th age"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["A gang of thieves called the phoenix gang broke into the museum"])?;
                    delay(cx, 4).await?;
                    mes(cx, &["And stole the shield."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["King Roald the VII put a 1200 gold reward on the return on the shield."])?;
                    delay(cx, 4).await?;
                    mes(cx, &["The thieves who stole the shield"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Have now become the most powerful crime gang in Varrock."])?;
                    delay(cx, 4).await?;
                    mes(cx, &["The reward for the return of the shield still stands."])?;
                    delay(cx, 3).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for ShieldOfArrav {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        if (obj.get_id(cx)? == ShieldOfArrav::PHOENIX_CHEST_OPEN)
            || (obj.get_id(cx)? == ShieldOfArrav::PHOENIX_CHEST_CLOSED)
        {
            return Ok(true);
        } else if (obj.get_id(cx)? == ShieldOfArrav::BARM_CUPBOARD_OPEN)
            || (obj.get_id(cx)? == ShieldOfArrav::BARM_CUPBOARD_CLOSED)
        {
            return Ok(true);
        } else if obj.get_id(cx)? == 67 {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                67 => {
                    if (player.get_config(cx)?.want_custom_quests(cx)? && (obj.get_x(cx)? == 221))
                        && (obj.get_y(cx)? == 3518)
                    {
                        PeelingTheOnion::bookcase_search(cx, player).await?;
                        return Ok(());
                    }
                    let eligible_to_find_shield_of_arrav_book: bool =
                        player.get_quest_stage_quest_interface(cx, self.rc())? == 1;
                    if nn(&config(cx)?)?.army_of_obscurity(cx)? && ((obj.get_x(cx)? == 132) && (obj.get_y(cx)? == 455))
                    {
                        let stage: i32 = ArmyOfObscurity::get_stage(cx, player)?;
                        if (((stage == ArmyOfObscurity::STAGE_TALKED_TO_RELDO)
                            || (stage == ArmyOfObscurity::STAGE_ATTEMPTED_TO_TAKE_BOOK))
                            || (stage == ArmyOfObscurity::STAGE_GOT_NEW_WORD))
                            || ((stage >= ArmyOfObscurity::STAGE_OBTAINED_NECRONOMICON)
                                && (!eligible_to_find_shield_of_arrav_book))
                        {
                            ArmyOfObscurity::search_bookcase(cx, player, stage).await?;
                            return Ok(());
                        }
                    }
                    if eligible_to_find_shield_of_arrav_book {
                        say(cx, Some(player), None, &["Aha the shield of Arrav"]).await?;
                        say(cx, Some(player), None, &["That was what I was looking for"]).await?;
                        // The book with the line, a deliberate deviation (design §2, U216).
                        mes(cx, &["You take the book from the bookcase"])?;
                        give(cx, Some(player), ItemId::BOOK.id(), 1)?;
                        if !player.get_cache(cx)?.has_key(cx, Some("read_arrav"))? {
                            player.get_cache(cx)?.store(cx, Some("read_arrav"), true)?;
                        }
                    } else {
                        player.message(cx, Some("A large collection of books"))?;
                    }
                }
                ShieldOfArrav::PHOENIX_CHEST_OPEN | ShieldOfArrav::PHOENIX_CHEST_CLOSED => {
                    if fastrsc_java::string::equals_ignore_case(&command, "open") {
                        open_generic_object(
                            cx,
                            obj,
                            player,
                            ShieldOfArrav::PHOENIX_CHEST_OPEN,
                            &["You open the chest"],
                        )?;
                    } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                        close_generic_object(
                            cx,
                            obj,
                            player,
                            ShieldOfArrav::PHOENIX_CHEST_CLOSED,
                            &["You close the chest"],
                        )?;
                    } else {
                        if nn(&player.get_bank(cx)?)?
                            .contains(cx, Some(Item::new(cx, ItemId::BROKEN_SHIELD_ARRAV_1.id())?))?
                            || player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .contains(cx, Item::new(cx, ItemId::BROKEN_SHIELD_ARRAV_1.id())?)?
                        {
                            mes(cx, &["You search the chest"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The chest is empty"])?;
                            delay(cx, 3).await?;
                            return Ok(());
                        } else if ShieldOfArrav::is_phoenix_gang(cx, player)? {
                            // Both lines and the half in one tick, a deliberate deviation (design §2, U216).
                            mes(cx, &["You search the chest"])?;
                            mes(cx, &["You find half a shield which you take"])?;
                            give(cx, Some(player), ItemId::BROKEN_SHIELD_ARRAV_1.id(), 1)?;
                        } else {
                            mes(cx, &["You search the chest"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The chest is empty"])?;
                            delay(cx, 3).await?;
                        }
                    }
                }
                ShieldOfArrav::BARM_CUPBOARD_OPEN | ShieldOfArrav::BARM_CUPBOARD_CLOSED => {
                    if fastrsc_java::string::equals_ignore_case(&command, "open") {
                        open_cupboard(cx, obj, player, ShieldOfArrav::BARM_CUPBOARD_OPEN)?;
                    } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                        close_cupboard(cx, obj, player, ShieldOfArrav::BARM_CUPBOARD_CLOSED)?;
                    } else {
                        if nn(&player.get_bank(cx)?)?
                            .contains(cx, Some(Item::new(cx, ItemId::BROKEN_SHIELD_ARRAV_2.id())?))?
                            || player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .contains(cx, Item::new(cx, ItemId::BROKEN_SHIELD_ARRAV_2.id())?)?
                        {
                            mes(cx, &["You search the cupboard"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The cupboard is empty"])?;
                            delay(cx, 3).await?;
                            return Ok(());
                        } else if ShieldOfArrav::is_black_arm_gang(cx, player)? {
                            // Both lines and the half in one tick, a deliberate deviation (design §2, U216).
                            mes(cx, &["You search the cupboard"])?;
                            mes(cx, &["You find half a shield which you take"])?;
                            give(cx, Some(player), ItemId::BROKEN_SHIELD_ARRAV_2.id(), 1)?;
                        } else {
                            mes(cx, &["You search the cupboard"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The cupboard is empty"])?;
                            delay(cx, 3).await?;
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for ShieldOfArrav {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KATRINE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match NpcId::get_by_id(cx, n.get_id(cx)?)? {
                NpcId::KATRINE => {
                    self.katrine_dialogue(cx, player, n, -1).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for ShieldOfArrav {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((item.get_catalog_id(cx)? == ItemId::PHOENIX_GANG_WEAPON_KEY.id()) && (obj.get_id(cx)? == 20))
            && (obj.get_y(cx)? == 532))
            || (((item.get_catalog_id(cx)? == ItemId::PHOENIX_GANG_KEY.id()) && (obj.get_id(cx)? == 19))
                && (obj.get_y(cx)? == 3370)));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((item.get_catalog_id(cx)? == ItemId::PHOENIX_GANG_WEAPON_KEY.id()) && (obj.get_id(cx)? == 20))
                && (obj.get_y(cx)? == 532)
            {
                thinkbubble(cx, Some(item))?;
                mes(cx, &["You unlock the door"])?;
                delay(cx, 3).await?;
                do_door(cx, obj, player)?;
                mes(cx, &["You go through the door"])?;
                delay(cx, 3).await?;
            } else if ((item.get_catalog_id(cx)? == ItemId::PHOENIX_GANG_KEY.id()) && (obj.get_id(cx)? == 19))
                && (obj.get_y(cx)? == 3370)
            {
                if player.get_config(cx)?.old_quest_mechanics(cx)? {
                    // Retro RSC mechanic - had to use key on door to get in
                    thinkbubble(cx, Some(item))?;
                    mes(cx, &["You unlock the door"])?;
                    delay(cx, 3).await?;
                    do_door(cx, obj, player)?;
                    mes(cx, &["You go through the door"])?;
                    delay(cx, 3).await?;
                } else {
                    // Taken from persisting message OSRS code had
                    mes(cx, &["This door has been replaced"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It no longer has a keyhole"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["If you are a member of the Pheonix Gang it should open for you anyway"])?;
                }
            }
            Ok(())
        })
    }
}
pub struct Katrine {
    me: Weak<Katrine>,
}
impl Katrine {
    pub const GIVETRY: i32 = 4;
    pub const MEMBER: i32 = 3;
    pub const BLACKARM: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Katrine>> {
        Ok(Rc::new_cyclic(|me| Katrine { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Katrine> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
