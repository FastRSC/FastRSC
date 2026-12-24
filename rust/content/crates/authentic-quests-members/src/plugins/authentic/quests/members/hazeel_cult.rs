// Translated from fastrsc/content/plugins/authentic/quests/members/HazeelCult.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct HazeelCult {
    me: Weak<HazeelCult>,
}
impl HazeelCult {
    pub const BUTLERS_CUPBOARD_OPEN: i32 = 441;
    pub const BUTLERS_CUPBOARD_CLOSED: i32 = 440;
    pub const BASEMENT_CRATE: i32 = 439;
    pub const TOP_LEVEL_BOOKCASE: i32 = 436;
    pub const CARNILLEAN_CHEST_OPEN: i32 = 437;
    pub const CARNILLEAN_CHEST_CLOSED: i32 = 438;
    pub fn new(cx: &Cx) -> Result<Rc<HazeelCult>> {
        Ok(Rc::new_cyclic(|me| HazeelCult { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HazeelCult> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for HazeelCult {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::THE_HAZEEL_CULT);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("The Hazeel Cult (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.the_hazeel_cult.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.the_hazeel_cult.get().reward(cx)?;
            if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                player.message(cx, Some("Well done you have completed the Hazeel cult quest"))?;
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
                player.message(cx, Some("ceril gives you 2000 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 2000)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                player.message(cx, Some("Hazeel gives you some coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 2000)?;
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
                player.message(cx, Some("you have completed the hazeel cult quest"))?;
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for HazeelCult {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ALOMONE.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ALOMONE.id() {
                if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CARNILLEAN_ARMOUR.id(), None)? {
                        mes(cx, &["you have killed alomone"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["lying behind his corpse"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you see the carnillean family armour"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you place it in your bag"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::CARNILLEAN_ARMOUR.id(), 1)?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 3 {
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for HazeelCult {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                HazeelCult::BUTLERS_CUPBOARD_OPEN,
                HazeelCult::BUTLERS_CUPBOARD_CLOSED,
                HazeelCult::BASEMENT_CRATE,
                HazeelCult::TOP_LEVEL_BOOKCASE,
                HazeelCult::CARNILLEAN_CHEST_CLOSED,
            ]),
            obj.get_id(cx)?,
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == HazeelCult::BUTLERS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == HazeelCult::BUTLERS_CUPBOARD_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, HazeelCult::BUTLERS_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, HazeelCult::BUTLERS_CUPBOARD_CLOSED)?;
                } else {
                    mes(cx, &["you search the cupboard"])?;
                    delay(cx, 3).await?;
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? == 5)
                        && player.get_cache(cx)?.has_key(cx, Some("good_side"))?
                    {
                        mes(cx, &["you find a bottle of poison"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["and a strange amulet"])?;
                        delay(cx, 3).await?;
                        let ceril: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CERIL.id(), 10)?;
                        if ceril.is_some() {
                            mes(cx, &["you pass your finds to ceril"])?;
                            delay(cx, 3).await?;
                            say(cx, Some(player), ceril, &["look what i've found?"]).await?;
                            npcsay(cx, Some(player), ceril, &["what's this for jones?"]).await?;
                            mes(cx, &["ceril takes the bottle"])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), ceril, &["i don't believe it, it's poison"]).await?;
                            let butler: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BUTLER.id(), 10)?;
                            npcsay(
                                cx,
                                Some(player),
                                butler,
                                &["mr carnillean, it's for the rats", "i'm just a loyal servent"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                ceril,
                                &[
                                    "i've seen this amulet before",
                                    "the thieves that broke in",
                                    "one of them  was wearing exactly the same amulet",
                                    "jones i don't believe it",
                                    "we trusted you",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                butler,
                                &[
                                    "that's because you're an old fool ceril",
                                    "I should have got rid of you and your family weeks ago",
                                ],
                            )
                            .await?;
                            mes(cx, &["ceril calls for the guards"])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                butler,
                                &["don't worry ceril", "we'll make sure you and your family pay"],
                            )
                            .await?;
                            npcsay(cx, Some(player), ceril, &["looks like i owe you an apology traveller"]).await?;
                            say(cx, Some(player), ceril, &["that's ok, we all make mistakes"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                ceril,
                                &[
                                    "if it wasn't for you he could have poisoned my whole family",
                                    "i'm sorry for the way i spoke to you",
                                    "the least i can do is give you a proper reward",
                                ],
                            )
                            .await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::THE_HAZEEL_CULT)
                                .await?;
                            say(cx, Some(player), ceril, &["thanks ceril"]).await?;
                            npcsay(cx, Some(player), ceril, &["thankyou, you're welcome here any time traveller"])
                                .await?;
                        }
                    } else {
                        mes(cx, &["but find nothing"])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if obj.get_id(cx)? == HazeelCult::BASEMENT_CRATE {
                mes(cx, &["you search the crate"])?;
                delay(cx, 3).await?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 5)
                    && player.get_cache(cx)?.has_key(cx, Some("evil_side"))?
                {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CARNILLEAN_KEY.id(), Some(false))? {
                        player.message(cx, Some("under the food packages"))?;
                        player.message(cx, Some("you find an old rusty key"))?;
                        give(cx, Some(player), ItemId::CARNILLEAN_KEY.id(), 1)?;
                    } else {
                        player.message(cx, Some("but find nothing"))?;
                    }
                } else {
                    player.message(cx, Some("but find nothing"))?;
                }
            } else if obj.get_id(cx)? == HazeelCult::TOP_LEVEL_BOOKCASE {
                mes(cx, &["you search the book case"])?;
                delay(cx, 3).await?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 5)
                    && player.get_cache(cx)?.has_key(cx, Some("evil_side"))?
                {
                    mes(cx, &["as you pull out one of the books"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the shelves slide to the side"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["revealing a secret passage"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you walk through"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 614, 2504)?;
                    mes(cx, &["the passage leads upwards"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["to an empty room"])?;
                    delay(cx, 3).await?;
                } else {
                    player.message(cx, Some("but find nothing interesting"))?;
                }
            } else if obj.get_id(cx)? == HazeelCult::CARNILLEAN_CHEST_CLOSED {
                player.message(cx, Some("the chest is locked"))?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for HazeelCult {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::CLAUS.id(),
                NpcId::CERIL.id(),
                NpcId::BUTLER.id(),
                NpcId::HENRYETA.id(),
                NpcId::PHILIPE.id(),
                NpcId::CARNILLEAN_GUARD.id(),
                NpcId::CLIVET.id(),
                NpcId::CULT_MEMBER.id(),
                NpcId::ALOMONE.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::CERIL.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["blooming, thieving, wierdos", "why don't they leave me alone?"],
                        )
                        .await?;
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["What's wrong?", "You probably deserve it", "You seem uptight, I'll leave you alone"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["What's wrong?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's those strange folk from the forest",
                                    "those freaks keep breaking into my house",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["have they taken much?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "they first broke in months ago and stole a suit of armour",
                                    "the strange thing is that they've broken in four times since",
                                    "but took nothing",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["and you are...?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "why, i'm ceril carnillean",
                                    "we really are quite a famous bloodline",
                                    "we've played a large part in ardounge pollitics for generations",
                                    "maybe you could help retrieve the armour?",
                                    "of course there would be a handsom cash reward for yourself",
                                ],
                            )
                            .await?;
                            let option: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["No thanks i've got plans", "yes, off course,i'd be happy to help"],
                            )
                            .await?;
                            //do not send over
                            if option == 0 {
                                say(cx, Some(player), Some(n), &["no thanks i've got plans"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["no wonder i'm the one with the big house and you're on the streets"],
                                )
                                .await?;
                            } else if option == 1 {
                                say(cx, Some(player), Some(n), &["yes of course, i'd be happy to help"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "that's very kind of you",
                                        "I caught a glimpse of the thieves leaving",
                                        "but due to ermm... my cold... I was unable to give chase",
                                        "they were dressed all in black",
                                        "I think they may have belonged to some sort of cult",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["do you know where they are?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "my old butler once followed them",
                                        "to a cave entrance in the forest south of here",
                                        "unfortunately the next night he died in his sleep",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["that's awful"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "it's ok, a replacement arrived the next day",
                                        "he's been great, cooks an excellent broth",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["ok ceril, i'll see what i can do"]).await?;
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                            }
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["you probably deserve it"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "who are you to judge me?",
                                    "hmmm, you look like a peasant",
                                    "i'm wasting my time talking to you",
                                ],
                            )
                            .await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["you seem uptight,i'll leave you alone"]).await?;
                            npcsay(cx, Some(player), Some(n), &["yes, i doubt you could help"]).await?;
                        }
                    }
                    1 | 2 => {
                        say(cx, Some(player), Some(n), &["hello ceril"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["it's sir ceril to you", "and shouldn't you be out recovering my suit of armour?"],
                        )
                        .await?;
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(n), &["have you had any luck yet?"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello ceril, i've discovered the hideout"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well done... and the armour?"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i'm afraid not",
                                    "i spoke to a cult member in the entrance of the cave",
                                    "but he escaped into the sewer systems",
                                    "seems they have a grievance with your family",
                                    "something to do with some bloke called hazeel",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "err errmm... no",
                                    "They're obviously all mad",
                                    "just find them and bring back the armour",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["i'm afraid not ceril"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["well that's strange", "the butler seemed quite sure about their location"],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CARNILLEAN_ARMOUR.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["ceril, how are you?", "Look, I've found the armour"])
                                    .await?;
                                npcsay(cx, Some(player), Some(n), &["well done i must say i am impressed"]).await?;
                                mes(cx, &["you give ceril the family armour"])?;
                                delay(cx, 3).await?;
                                // The armour may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::CARNILLEAN_ARMOUR.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "before we send you on your way",
                                        "i'll get our butler jones",
                                        "to whip you up some of his special broth",
                                    ],
                                )
                                .await?;
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "i'd rather not",
                                        "i overheard the cult members talking",
                                        "the buttler is really working for them",
                                    ],
                                )
                                .await?;
                                let mut ceril: Option<Npc> = None;
                                if formulae::get_height(cx, n.get_location(cx)?)? == 0 {
                                    // ceril of ground floor
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["that's it, come with me", "we'll sort this out once and for all"],
                                    )
                                    .await?;
                                    mes(cx, &["you follow ceril up to butler Jones' room"])?;
                                    delay(cx, 3).await?;
                                    player.teleport(cx, 613, 1562)?;
                                    ceril = ifnearvisnpc(cx, Some(player), NpcId::CERIL.id(), 10)?;
                                } else {
                                    // ceril of 1st floor
                                    // unknown from OG RSC but on OSRS doesnt move locations
                                    // and excluding the upstairs part, has same dialogue
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["that's it", "we'll sort this out once and for all"],
                                    )
                                    .await?;
                                    ceril = Some(n);
                                }
                                if ceril.is_some() {
                                    mes(cx, &["ceril speaks briefly with Jones"])?;
                                    delay(cx, 3).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        ceril,
                                        &[
                                            "Well, he assures me that he's a loyal hard working man",
                                            "I cannot fathom, why you would believe he is a spy",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), ceril, &["surely you won't take his word for it?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        ceril,
                                        &[
                                            "we have also decided that due to the humilliation you have caused",
                                            "it is only fair that Jones shall recieve your reward",
                                            "you shall recieve payment more suited to your low life personality",
                                        ],
                                    )
                                    .await?;
                                    mes(cx, &["ceril gives you 5 gold coins"])?;
                                    delay(cx, 3).await?;
                                    give(cx, Some(player), ItemId::COINS.id(), 5)?;
                                    mes(cx, &["ceril gives jones 695 gold coins"])?;
                                    delay(cx, 3).await?;
                                    npcsay(cx, Some(player), ceril, &["now take it and leave"]).await?;
                                    mes(cx, &["butler Jones has a slight grin"])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["You're going to need more than just your word"])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["To prove Jones' treachary"])?;
                                    delay(cx, 3).await?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                                }
                            } else {
                                say(cx, Some(player), Some(n), &["ceril, how are you?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Im ok. Have you found the armour"]).await?;
                                say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                                npcsay(cx, Some(player), Some(n), &["well i'm not paying you to see the sights"])
                                    .await?;
                                say(cx, Some(player), Some(n), &["okay, i'll go and try and retrieve it for you"])
                                    .await?;
                            }
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "oh my, the misery, the pain",
                                    "my son is a good boy but stupid as well",
                                    "i can't believe he gave his dinner to scruffy",
                                    "without having the servents check it for poison first",
                                    "how could he be so careless?",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["scruffy?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "he's been in the family for twenty years the poor dog",
                                    "what did he ever do to hurt anyone?",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["you owe me money"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i owe you nothing now go away", "before i have jones throw you out"],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["ceril, how are you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I'm devestated", "i don't know what to do with myself since i lost scruffy"],
                            )
                            .await?;
                            mes(cx, &["ceril bursts into tears"])?;
                            delay(cx, 3).await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello ceril, how are you?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I think the thieves may have been back in the house"])
                            .await?;
                        say(cx, Some(player), Some(n), &["why?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i'm not sure but it seem's as if some of my books",
                                "have been re-arranged in my study",
                                "it's either that or i'm losing my marbles",
                            ],
                        )
                        .await?;
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello ceril"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well hello there",
                                    "brave adventurer, it's good to see you again",
                                    "if it wasn't for you",
                                    "that butler jones would have poisoned me by now",
                                ],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello ceril"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i maybe wrong",
                                    "but ever since i asked for your help",
                                    "thing's have gone from bad to worse",
                                    "i think from now on you better keep out of my way",
                                ],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::BUTLER.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 2 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello,how are you today?"]).await?;
                        say(cx, Some(player), Some(n), &["good thanks and yourself"]).await?;
                        npcsay(cx, Some(player), Some(n), &["fine and dandy"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello, what is this building?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "this is the property of Sir Ceril Carnillean",
                                "of the noble carnillean family",
                                "you're welcome to look around",
                                "but i'm afraid i'll have to keep an eye on you",
                                "we've been having a real problem with thieves",
                                "strange cult folk coming out the forest",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's a shame"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["yes well these things are bound to happen", "when you're as wealthy as the Varnilleans"],
                        )
                        .await?;
                        let but_menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "Have you any more info on the carnilleans?",
                                "How long have you worked here?",
                                "Ok then take care",
                            ],
                        )
                        .await?;
                        //do not send over
                        if but_menu == 0 {
                            say(cx, Some(player), Some(n), &["Have you any more info on the carnilleans?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "there's a lot i could tell you",
                                    "about the carnillean family history",
                                    "i'm afraid if did speak about such matter's",
                                    "i would lose my job and that i cannot risk",
                                ],
                            )
                            .await?;
                        } else if but_menu == 1 {
                            say(cx, Some(player), Some(n), &["how long have you worked here?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["long enough to know the carnilleans", "are not as innocent or noble as they seem"],
                            )
                            .await?;
                        } else if but_menu == 2 {
                            say(cx, Some(player), Some(n), &["ok then take care"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you to"]).await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["how long have you worked here?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["long enough to know the carnillean's", "are not as innocent or noble as they seem"],
                        )
                        .await?;
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["jones i need to talk to you"]).await?;
                            npcsay(cx, Some(player), Some(n), &["do you need some help with your quest?"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["you can stop the act jones", "i know you're working for the cult"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["what? don't be so silly"]).await?;
                            say(cx, Some(player), Some(n), &["I overheard the cult leader talking about you"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["look here,you may think you know something", "but really you have no idea"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i know once i reveal the truth", "you'll be locked up"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you think that old fool ceril",
                                    "will take your word over mine",
                                    "he completely trust's me",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["we will have to see about that"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i'll warn you once more traveller", "don't get involved"],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello friend,i heard about your handy work",
                                    "quite amusing really",
                                    "I'm sure hazeel will be pleased with you anyway",
                                    "keep up the good work",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you fool",
                                    "did you think you could simply accuse me and save the day?",
                                    "we've been working on this for years",
                                    "your interference is only a minor set back to our plans",
                                    "and when the mighty hazeel does return",
                                    "the likes of you and the carnilleans will be the first of many to suffer",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again friend",
                                    "I see you you have the mark",
                                    "you should keep that covered up",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["oh that's just an old family pass down"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you don't have to pretend to me friend",
                                    "our cause is one and the same",
                                    "the sooner lord hazeel is avenged",
                                    "the better for us and this city",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["have you any idea where the sacred script is"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "no idea i'm afraid",
                                    "it must be somewhere in the house",
                                    "but i can't find it for the life of me",
                                    "i've searched high and low",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["doesn't ceril get suspisous"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["that old fool", "he can't can't see the forest for the tree's"],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello jones"]).await?;
                        npcsay(cx, Some(player), Some(n), &["have you managed to find the script?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCRIPT_OF_HAZEEL.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["I have it here"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "incredible, we owe you a lot",
                                    "you better get it back to our hideout as quick as you can",
                                    "these our exciting times traveller",
                                    "once the great hazeel returns",
                                    "things are going to really change around here",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["i'm afraid i've lost it"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "how could you be so foolish",
                                    "the future of our people completly relys on that script",
                                    "you better find it again quickly",
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello stranger"]).await?;
                            npcsay(cx, Some(player), Some(n), &["why hello there"]).await?;
                            say(cx, Some(player), Some(n), &["i take it you're the new butler"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["that's right", "i think they had some problems with the last one"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["you could say that"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello jones"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["it's an honour to be in your presence again traveller", "I hope things are well"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["not bad, yourself"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i'm good thanks"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::HENRYETA.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "oh hello",
                                "if you wish to look around the carnillean family home",
                                "please refraine from touching anything",
                                "with those grubby hands of yours",
                            ],
                        )
                        .await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello madam"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i hope you've found those awful holigans", "I can't sleep at night"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i'm working on it madam"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i don't know", "there really are some strange folk around these parts"],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i hope you found those awful hooligans", "I can't sleep at night"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I'm afraid not"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you really are useless"]).await?;
                            say(cx, Some(player), Some(n), &["thanks a lot"]).await?;
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["oh, hello there adventurer", "i hope you were careful dealing with those nasty men"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i was fine, thanks"]).await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello are you ok?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "no i'm not ok",
                                    "those animals slaughtered my precious scruffy",
                                    "i'll never recover",
                                    "i'm emotionaly scarred for life",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i'm sorry to hear that"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "don't be sorry it's not your fault",
                                    "just find those animals and punish them severely",
                                    "before i get to them first",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    5 | 6 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello henyeta"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["don't think you can accuse my trusted staff", "then be friends with me"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["what i said about jones is true"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["don't be so ridiculous", "next you'll tell me he murdered our old butler"],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i'm sorry i'm too depressed to talk to you", "poor scruffy..."],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["yeah, poor scruffy!"]).await?;
                            return Ok(());
                        }
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello again adventurer\"",
                                    "things really have picked up around here",
                                    "since you dealt with those nasty cult members",
                                    "good to hear",
                                ],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i've been instructed by my husband not to talk to you",
                                    "so go away and leave me alone",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["charming"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::PHILIPE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what have you brought me?", "I want some more toys"])
                            .await?;
                        say(cx, Some(player), Some(n), &["I'm afraid i don't have any"]).await?;
                        npcsay(cx, Some(player), Some(n), &["toys, i want toys"]).await?;
                    }
                    3 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want more toys"]).await?;
                            say(cx, Some(player), Some(n), &["sorry i don't have any"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want sweets, gimme sweets"]).await?;
                            say(cx, Some(player), Some(n), &["no sorrry i don't have sweets either"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i hate you, i want my mum"]).await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want more toys"]).await?;
                            say(cx, Some(player), Some(n), &["sorry i don't have any"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want sweets, gimme sweets"]).await?;
                            say(cx, Some(player), Some(n), &["no sorrry i don't have sweets either"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i hate you, i want my mum"]).await?;
                            return Ok(());
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["mommy said your here to", "kill all the nasty men", "that come into our house"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["something like that"]).await?;
                            npcsay(cx, Some(player), Some(n), &["can i watch?"]).await?;
                            say(cx, Some(player), Some(n), &["no"]).await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello youngster"]).await?;
                            mes(cx, &["the boy looks very upset"])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["someone killed scruffy", "i liked scruffy", "he never told me off"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["that's unfortunate"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want my mommy"]).await?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello youngster"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["daddy say's you dont like Jones", "Jones is nice", "he brings me toys and sweets"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["jones is a bad person philipe"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you're a bad person", "i don't like you"]).await?;
                            say(cx, Some(player), Some(n), &["ok"]).await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["mommy said your here to", "kill all the nasty men", "that come into our house"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["something like that"]).await?;
                            npcsay(cx, Some(player), Some(n), &["can i watch?"]).await?;
                            say(cx, Some(player), Some(n), &["no"]).await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello youngster"]).await?;
                        npcsay(cx, Some(player), Some(n), &["why are you still here?"]).await?;
                        say(cx, Some(player), Some(n), &["just looking around"]).await?;
                        npcsay(cx, Some(player), Some(n), &["have you got me some toys?"]).await?;
                        say(cx, Some(player), Some(n), &["no"]).await?;
                        npcsay(cx, Some(player), Some(n), &["then i don't like you"]).await?;
                        say(cx, Some(player), Some(n), &["that's a shame"]).await?;
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello philipe"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want more toys"]).await?;
                            say(cx, Some(player), Some(n), &["sorry i don't have any"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want sweets, gimme sweets"]).await?;
                            say(cx, Some(player), Some(n), &["no sorrry", "I don't have any sweets either"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i hate you,i want my mum"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello philipe"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want more toys"]).await?;
                            say(cx, Some(player), Some(n), &["sorry i don't have any"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i want sweets, gimme sweets"]).await?;
                            say(cx, Some(player), Some(n), &["no sorrry", "I don't have any sweets either"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i hate you,i want my mum"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::CLAUS.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "sorry i can't talk now",
                                "you would be amazed how many",
                                "meals this family can go through",
                            ],
                        )
                        .await?;
                    }
                    2 => {}
                    3 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["you're that chap they've asked to help get those nasty folk", "that keep breaking in"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["yep, that's me"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well i wish the best of luck"]).await?;
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello, how are you today"]).await?;
                            say(cx, Some(player), Some(n), &["not bad thanks"]).await?;
                            npcsay(cx, Some(player), Some(n), &["good good"]).await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            npcsay(cx, Some(player), Some(n), &["hello there", "caught any thieves yet?"]).await?;
                            say(cx, Some(player), Some(n), &["afraid not"]).await?;
                            npcsay(cx, Some(player), Some(n), &["keep at it"]).await?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i don't understand it",
                                    "how could someone slip poison in my cooking",
                                    "without me even noticing",
                                    "I'll be lucky if the carnilleans don't fire me",
                                    "those animals how could they do it",
                                    "poor scruffy",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello, how are you today"]).await?;
                            say(cx, Some(player), Some(n), &["not bad thanks"]).await?;
                            npcsay(cx, Some(player), Some(n), &["good good"]).await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["those animals how could they do it", "poor scruffy"])
                            .await?;
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello cook"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well hello there traveller", "are we fit and well"])
                                .await?;
                            say(cx, Some(player), Some(n), &["yes i'm fine"]).await?;
                            npcsay(cx, Some(player), Some(n), &["good to hear"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello cook"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["get out of my kitchen", "can't you tell your not welcome around here"],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::CARNILLEAN_GUARD.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello,i haven't seen you before",
                                "if you've come to look at the carnillean family home",
                                "just make sure you behave yourself",
                                "we've had enough wierdos causing trouble",
                                "round here of late",
                            ],
                        )
                        .await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hi i heard you're after the cult", "who broke in the other night", "blooming wierdo's"],
                        )
                        .await?;
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello brave adventurer", "keep up the good work"])
                                .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "oh hello, did you hear?",
                                    "the cult members have been back",
                                    "I don't know what they've done",
                                    "but ceril is really upset",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello adventurer",
                                    "i heard you've accused butler jones",
                                    "of being involved with the cult",
                                    "that's right",
                                    "to be honest i haven't",
                                    "trusted him since he turned up here",
                                    "a day after the old butler died",
                                    "it seems too much of a coincidence to me",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["hello adventurer", "you're still hanging around then"],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello guard"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello there",
                                "i hope you find the cult soon",
                                "we think there may have been another burglary",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's worrying"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i just don't know how they do it", "it seems like they're right under our noses"],
                        )
                        .await?;
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["well if it isn't our own local hero", "it's good to see you in these parts again"],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you again",
                                    "didn't i tell you you're not welcome around here",
                                    "now leave before we have to get rough with you",
                                ],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::CLIVET.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what do you want traveller"]).await?;
                        say(cx, Some(player), Some(n), &["just passing by"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you have no business here", "leave...now"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["do you know the carnilleans?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'll mind my business you mind yours"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["look i know you're hiding something", "i've heard there's a cult hideout down here"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["if you know what's best for you you'll leave now"])
                            .await?;
                        say(cx, Some(player), Some(n), &["i have my orders"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["so that two faced cold hearted snob has got to you too has he?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["ceril carnillean is a decent man"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["there's a lot more than meets the eye to the carnilleans", "and none of it's decent"],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["What do you mean?", "I've heard enough of your rubbish"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the carnillean family house does not belong to them",
                                    "it's original owner was lord hazeel",
                                    "hazeel was one of the mahjarrat followers of zamorak",
                                    "The carnilleans harassed hazeel and his family for decades",
                                    "then one night they stormed hazeel's home",
                                    "one by one they tortured and then butchered him and his family",
                                    "the next day the carnillean forefathers moved into the property",
                                    "they've lived there on hazeel's wealth ever since",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "ardounge history and pollitics are not my concern",
                                    "i've been asked to do a job and i plan to carry it through",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well now i'm asking you to do a job",
                                    "hazeel is going to return my friend",
                                    "those who aid his journey will gain rewards",
                                    "help us avenge hazeel's spirit so he may return",
                                ],
                            )
                            .await?;
                            let choose_side_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["You're crazy, i'd never help you", "So what would i have to do?"],
                            )
                            .await?;
                            //do not send over
                            if choose_side_menu == 0 {
                                //GOOD SIDE;
                                say(cx, Some(player), Some(n), &["You're crazy, i'd never help you"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["then you're a fool", "go back to your adventures traveller"],
                                )
                                .await?;
                                mes(cx, &["clivet boards the raft and pushes of down the sewer system"])?;
                                delay(cx, 3).await?;
                                n.remove(cx)?;
                                mes(cx, &["you hear him call out"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["@yel@clivet:you'll never find us..."])?;
                                delay(cx, 3).await?;
                                //SET GOOD SIDE;
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                                player.get_cache(cx)?.store(cx, Some("good_side"), true)?;
                            } else if choose_side_menu == 1 {
                                //EVIL SIDE;
                                say(cx, Some(player), Some(n), &["so what would i have to do?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "first you must prove your loyalty to the cause",
                                        "you must kill one of the carnillean family members",
                                        "then we will know who's side you're really on",
                                        "so will you do it?",
                                    ],
                                )
                                .await?;
                                let which_side_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["No i won't do it", "Ok i'll do it"],
                                )
                                .await?;
                                //do not send over
                                if which_side_menu == 0 {
                                    say(cx, Some(player), Some(n), &["no i won't do it"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["then you're a fool", "go back to your adventures traveller"],
                                    )
                                    .await?;
                                    mes(cx, &["clivet boards the raft and pushes of down the sewer system"])?;
                                    delay(cx, 3).await?;
                                    n.remove(cx)?;
                                    mes(cx, &["you hear him call out"])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["@yel@clivet:you'll never find us..."])?;
                                    delay(cx, 3).await?;
                                    //SET GOOD SIDE;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                                    player.get_cache(cx)?.store(cx, Some("good_side"), true)?;
                                } else if which_side_menu == 1 {
                                    say(cx, Some(player), Some(n), &["ok, i'll do it"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "good, few see through the carnillean lies",
                                            "but i guessed you were of stronger character",
                                            "here take this poison, pour it into one of their meals",
                                            "once the deed is done return here",
                                        ],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::POISON.id(), 1)?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                                    player.get_cache(cx)?.store(cx, Some("evil_side"), true)?;
                                }
                            }
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["I've heard enough of your rubbish"]).await?;
                            npcsay(cx, Some(player), Some(n), &["then leave, fool"]).await?;
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["so you've returned\"", "now do you want to know the truth about the carnilleans?"],
                        )
                        .await?;
                        let menu2: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["What do you mean?", "I've heard enough of your rubbish"],
                        )
                        .await?;
                        //do not send over
                        if menu2 == 0 {
                            say(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the carnillean family house does not belong to them",
                                    "it's original owner was lord hazeel",
                                    "hazeel was one of the mahjarrat followers of zamorak",
                                    "The carnilleans harassed hazeel and his family for decades",
                                    "then one night they stormed hazeel's home",
                                    "one by one they tortured and then butchered him and his family",
                                    "the next day the carnillean forefathers moved into the property",
                                    "they've lived there on hazeel's wealth ever since",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "ardounge history and pollitics are not my concern",
                                    "i've been asked to do a job and i plan to carry it through",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well now i'm asking you to do a job",
                                    "hazeel is going to return my friend",
                                    "those who aid his journey will gain rewards",
                                    "help us avenge hazeel's spirit so he may return",
                                ],
                            )
                            .await?;
                            let choose_side_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["You're crazy, i'd never help you", "So what would i have to do?"],
                            )
                            .await?;
                            //do not send over
                            if choose_side_menu == 0 {
                                //GOOD SIDE;
                                say(cx, Some(player), Some(n), &["You're crazy, i'd never help you"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["then you're a fool", "go back to your adventures traveller"],
                                )
                                .await?;
                                mes(cx, &["the man jumps onto a small raft"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["and pushes off down the sewer system"])?;
                                delay(cx, 3).await?;
                                n.remove(cx)?;
                                mes(cx, &["you hear him call out"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["@yel@clivet:you'll never find us..."])?;
                                delay(cx, 3).await?;
                                //SET GOOD SIDE;
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                                player.get_cache(cx)?.store(cx, Some("good_side"), true)?;
                            } else if choose_side_menu == 1 {
                                //EVIL SIDE;
                                say(cx, Some(player), Some(n), &["so what would i have to do?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "first you must prove your loyalty to the cause",
                                        "you must kill one of the carnillean family members",
                                        "then we will know who's side you're really on",
                                        "so will you do it?",
                                    ],
                                )
                                .await?;
                                let which_side_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["No i won't do it", "Ok i'll do it"],
                                )
                                .await?;
                                //do not send over
                                if which_side_menu == 0 {
                                    say(cx, Some(player), Some(n), &["no i won't do it"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["then you're a fool", "go back to your adventures traveller"],
                                    )
                                    .await?;
                                    mes(cx, &["clivet boards the raft and pushes of down the sewer system"])?;
                                    delay(cx, 3).await?;
                                    n.remove(cx)?;
                                    mes(cx, &["you hear him call out"])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["@yel@clivet:you'll never find us..."])?;
                                    delay(cx, 3).await?;
                                    //SET GOOD SIDE;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                                    player.get_cache(cx)?.store(cx, Some("good_side"), true)?;
                                } else if which_side_menu == 1 {
                                    say(cx, Some(player), Some(n), &["ok, i'll do it"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "good, few see through the carnillean lies",
                                            "but i guessed you were of stronger character",
                                            "here take this poison, pour it into one of their meals",
                                            "once the deed is done return here",
                                        ],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::POISON.id(), 1)?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                                    player.get_cache(cx)?.store(cx, Some("evil_side"), true)?;
                                }
                            }
                        } else if menu2 == 1 {
                            say(cx, Some(player), Some(n), &["I've heard enough of your rubbish"]).await?;
                            npcsay(cx, Some(player), Some(n), &["then leave, fool"]).await?;
                        }
                    }
                    3 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(cx, Some(player), Some(n), &["oh not you again"]).await?;
                            say(cx, Some(player), Some(n), &["where is the cult hideout?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you're a fool if you think you'll ever find it",
                                    "soon hazeel will return and you'll be punished",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["traveller you have a mission", "go to the carnillean house and poison their meal"],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You again! I warned you to keep away",
                                    "hazeel will punish you for your interference",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MARK_OF_HAZEEL.id(),
                                Some(false),
                            )? {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["hello", "I poured the poison into the carnillean's meal as requested"],
                                )
                                .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "yes we have people on the inside who informed me of your deed",
                                        "hazeel will reward you for your loyalty",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["ok, so what's next?"]).await?;
                                npcsay(cx, Some(player), Some(n), &["first you must wear the sign of hazeel"]).await?;
                                mes(cx, &["clivet hands you a small metal amulet"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::MARK_OF_HAZEEL.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "the amulet is proof to other cult members that you're one of us",
                                        "it is also the key to finding the cult hideout",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["in what way?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "the flow of the sewer's are controlled by 5 sewer valves above",
                                        "turn them correctly and the sewer will carry you to the hideout",
                                        "the sign of hazeel is your guide - you must begin at the tail",
                                        "The cult leader alomone shall be expecting you",
                                    ],
                                )
                                .await?;
                            } else {
                                say(cx, Some(player), Some(n), &["hello"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["hello traveller", "have you found the cult hideout yet?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["not yet im afraid"]).await?;
                                npcsay(cx, Some(player), Some(n), &["hurry! soon hazeel will return"]).await?;
                            }
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You again! I warned you to keep away",
                                    "hazeel will punish you for your interference",
                                ],
                            )
                            .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hello traveller",
                                    "all we need now is the sacred script of hazeel",
                                    "once we have that Hazeel can return",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(cx, Some(player), Some(n), &["have you managed to find the script of hazeel?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCRIPT_OF_HAZEEL.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["yes, i found it in the house"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "amazing, the last piece",
                                    "now the time has come to change history and avenge lord hazeel",
                                    "take the script to alomone as quick as you can",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["errm, no, i misplaced it"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["go to the house and don't return until you have the script"],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You again! I warned you to keep away",
                                    "bother someone else",
                                    "go find some goblins to hack up",
                                ],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "It's good to see you again",
                                    "i am patiently waiting for for hazeel to call upon me",
                                ],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::CULT_MEMBER.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what how did you get in here?", "leave now traveller"])
                            .await?;
                    }
                    3 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["what, how did you get in here", "leave now traveller"],
                            )
                            .await?;
                            n.set_chasing(cx, Some(player))?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["can't you see i'm busy", "the great hazeel shall return soon"],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["what, an outsider", "how did you get in here", "you must leave, now"],
                            )
                            .await?;
                            n.set_chasing(cx, Some(player))?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hi"]).await?;
                            npcsay(cx, Some(player), Some(n), &["hello, oh, are you new"]).await?;
                            say(cx, Some(player), Some(n), &["that's right"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well it's good to have you on board",
                                    "soon we should retrieved the sacred hazeel script",
                                    "then at last we can bring are lord back from the dead",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["what, an outsider", "how did you get in here", "you must leave, now"],
                            )
                            .await?;
                            n.set_chasing(cx, Some(player))?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["hello there", "untill we have the hazeel script", "we cannot summon our master"],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you truly are our savior",
                                "you found the script of hazeel",
                                "now his injustice can be resolved",
                            ],
                        )
                        .await?;
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["An outsider!", "how did you get in here?", "leave now fool or die"],
                            )
                            .await?;
                            n.set_chasing(cx, Some(player))?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the traveller returns",
                                    "we are forever in your dept brave adventurer",
                                    "i bow before you",
                                ],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::ALOMONE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what, an intruder", "kill him"]).await?;
                        let cults: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CULT_MEMBER.id(), 20)?;
                        if cults.is_some() {
                            nn(&cults)?.set_chasing(cx, Some(player))?;
                        }
                    }
                    3 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            npcsay(cx, Some(player), Some(n), &["How did get you get in here?"]).await?;
                            say(cx, Some(player), Some(n), &["I've come for the carnillean family armour"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I thought I told the butler to get rid of you", "he must be going soft"],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "so the butler is working for you too?",
                                    "Why's it always the Butler? I should have guessed",
                                ],
                            )
                            .await?;
                            delay(cx, 3).await?;
                            n.set_chasing(cx, Some(player))?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Can't you see I'm busy?"]).await?;
                            return Ok(());
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello alomone"]).await?;
                            npcsay(cx, Some(player), Some(n), &["out of my way", "can't you see we're busy here?"])
                                .await?;
                            n.set_chasing(cx, Some(player))?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hi there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well well, we have a new recruit",
                                    "Clivet told me about your willingness to prove yourself",
                                    "we must retrieve the sacred script of hazeel",
                                    "From the Carnillean house",
                                    "an ancient spell which if read over Hazeel's grave",
                                    "will bring him back to this world",
                                    "the Carnilleans aren't aware of it's existence",
                                    "we have eyes in the house",
                                    "Butler Jones is one of us",
                                    "go back to the house and try to find the script",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                            return Ok(());
                        }
                    }
                    5 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["out of my way", "can't you see we're busy here?"])
                                .await?;
                            return Ok(());
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello alomone"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hazeel has waited long enough traveller",
                                    "the sooner you find the hazeel script the better",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                    }
                    6 => {
                        /* COMPLETE EVIL SIDE **/
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Do you have the sacred script of hazeel?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SCRIPT_OF_HAZEEL.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["yes I have it here"]).await?;
                            npcsay(cx, Some(player), Some(n), &["finally our lord hazeel can return"]).await?;
                            mes(cx, &["alomone takes the hazeel script"])?;
                            delay(cx, 3).await?;
                            // The script may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::SCRIPT_OF_HAZEEL.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "with these words our lord will return and save us all",
                                    "come with me adventurer and let the ceromony begin",
                                ],
                            )
                            .await?;
                            player.teleport(cx, 580, 3419)?;
                            n.teleport(cx, 580, 3419)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I do this for you lord hazeel and all followers of zamorak"],
                            )
                            .await?;
                            mes(cx, &["alomone kneels down infront of the shrine"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["he begins to read the script"])?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("the language is something you have never heard"))?;
                            mes(cx, &["alomone reads on"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Alomone finishes the script"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the room is silent"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["suddenly a shrill scream comes from the coffin of hazeel"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["A shadowy figure appears"])?;
                            delay(cx, 3).await?;
                            let lord_hazeel: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::LORD_HAZEEL.id(),
                                580,
                                3420,
                                TimeUnit::SECONDS.to_millis(cx, 120)? as i32,
                            )?;
                            action_sender::send_tele_bubble(cx, Some(player), 580, 3420, true)?;
                            for pe in nn(&player.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
                                action_sender::send_tele_bubble(cx, Some(pe), 580, 3420, true)?;
                            }
                            let interaction: NpcInteraction = NpcInteraction::NPC_TALK_TO;
                            NpcInteraction::set_interactions(cx, lord_hazeel, Some(player), interaction)?;
                            mes(cx, &["the cult begin to chant"])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                lord_hazeel,
                                &[
                                    "my followers i am proud of you all",
                                    "I never expected to retun to these lands",
                                    "I can see I have much to attend to",
                                    "In due time you will all be rewarded for your part",
                                    "brave adventurer, i believe your contribution was the most critical",
                                    "i owe you much, you may not be a follower of the great zamorak",
                                    "but you understand injustice and anger",
                                    "for this I certainly shall call upon your help in the future",
                                    "my people gain strength day to day",
                                    "you would be wise to join us while you can",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), lord_hazeel, &["I fight for myself"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                lord_hazeel,
                                &[
                                    "hmm, fair enough for now",
                                    "I shall reward you with money",
                                    "But your reward of Zamorak's approval is far greater",
                                ],
                            )
                            .await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::THE_HAZEEL_CULT)
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                lord_hazeel,
                                &[
                                    "now i must leave you",
                                    "i have much business to attend to with my brothers in the north",
                                    "i will see you all again but be aware",
                                    "soon much blood will be spilt over runescape",
                                ],
                            )
                            .await?;
                            if lord_hazeel.is_some() {
                                nn(&lord_hazeel)?.remove(cx)?;
                            }
                            action_sender::send_tele_bubble(cx, Some(player), 580, 3420, true)?;
                            for pe in nn(&player.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
                                action_sender::send_tele_bubble(cx, Some(pe), 580, 3420, true)?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                            npcsay(cx, Some(player), Some(n), &["we need the script if hazeel is to return"]).await?;
                        }
                    }
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("good_side"))? {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["leave here now intruder", "before i loose my patience"],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("evil_side"))? {
                            say(cx, Some(player), Some(n), &["hello again"]).await?;
                            npcsay(cx, Some(player), Some(n), &["we wait patiently for lord hazeel's calling"]).await?;
                            say(cx, Some(player), Some(n), &["ok, take care"]).await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for HazeelCult {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == HazeelCult::CARNILLEAN_CHEST_CLOSED)
            && (item.get_catalog_id(cx)? == ItemId::CARNILLEAN_KEY.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == HazeelCult::CARNILLEAN_CHEST_CLOSED)
                && (item.get_catalog_id(cx)? == ItemId::CARNILLEAN_KEY.id())
            {
                player.message(cx, Some("you use the key to open"))?;
                player.message(cx, Some("the chest"))?;
                changeloc(cx, Some(obj), HazeelCult::CARNILLEAN_CHEST_OPEN, 437)?;
                player.message(cx, Some("inside the chest you find the sacred script of hazeel"))?;
                give(cx, Some(player), ItemId::SCRIPT_OF_HAZEEL.id(), 1)?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 5 {
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 6)?;
                }
            }
            Ok(())
        })
    }
}
