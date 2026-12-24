// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteExpert.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct DigsiteExpert {
    me: Weak<DigsiteExpert>,
}
impl DigsiteExpert {
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteExpert>> {
        Ok(Rc::new_cyclic(|me| DigsiteExpert { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteExpert> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for DigsiteExpert {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::DIGSITE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Digsite (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.digsite.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Congratulations, you have finished the digsite quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.digsite.get().reward(cx)?;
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
            player.get_cache(cx)?.remove(cx, Some("winch_rope_2"))?;
            player.get_cache(cx)?.remove(cx, Some("winch_rope_1"))?;
            player.get_cache(cx)?.remove(cx, Some("digsite_winshaft"))?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for DigsiteExpert {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ARCHAEOLOGICAL_EXPERT.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ARCHAEOLOGICAL_EXPERT.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello again",
                                "I am now studying this mysterious altar and its inhabitants",
                                "The markings are strange, but it refers to a god I have never",
                                "heard of before named Zaros. It must be some pagan superstition.",
                                "That was a great find, who knows what other secrets",
                                "Lie buried beneath the surface of our land...",
                            ],
                        )
                        .await?;
                    }
                    0 | 1 | 2 | 3 | 4 | 5 | 6 => {
                        say(cx, Some(player), Some(n), &["Hello, who are you ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Good day to you",
                                "My name is Terry balando",
                                "I am an expert on digsite finds",
                                "I am employed by the museum in varrock",
                                "To oversee all finds in this digsite",
                                "Anything you find must be reported to me",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh, okay if I find anything of interest I will bring it here"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Very good", "Can I help you at all ?"]).await?;
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "I have something I need checking out",
                                "No thanks",
                                "Can you tell me anything about the digsite?",
                            ],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["I have something I need checking out"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Okay, give it to me and I'll have a look for you"])
                                .await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["No thanks"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Good, let me know if you find anything unusual"])
                                .await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["Can you tell me anything about the digsite ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Yes indeed, I am currently studying the lives of the settlers",
                                    "During the end of the third age, this used to be a great city",
                                    "It's inhabitants were humans, supporters of the god Saradomin",
                                    "It's not recorded what happened to the community here",
                                    "I suspect nobody has lived here for over a millenium!",
                                ],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for DigsiteExpert {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, i: Item) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ARCHAEOLOGICAL_EXPERT.id());
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, i: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ARCHAEOLOGICAL_EXPERT.id() {
                match ItemId::get_by_id(cx, i.get_catalog_id(cx)?)? {
                    ItemId::GOLD_NUGGETS => {
                        say(cx, Some(player), Some(n), &["I have these gold nuggets"]).await?;
                        if ifheld(cx, player, ItemId::GOLD_NUGGETS.id(), 3)? {
                            player.message(cx, Some("You give the nuggets to the expert"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::GOLD_NUGGETS.id(), 3)?))?;
                            give(cx, Some(player), ItemId::GOLD.id(), 1)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Good, that's 3, I can exchange them for normal gold now",
                                    "You can get this refined and make a profit!",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Excellent!"]).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I can't do much with these nuggets yet",
                                    "Come back when you have 3, and I will exchange them for you",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay I will, thanks"]).await?;
                        }
                    }
                    ItemId::PANNING_TRAY_FULL => {
                        player.message(cx, Some("You give the panning tray to the expert"))?;
                        npcsay(cx, Some(player), Some(n), &["Have you searched this tray yet ?"]).await?;
                        say(cx, Some(player), Some(n), &["Not that I remember"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["It may contain something, I don't want to get my hands dirty"],
                        )
                        .await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("The expert hands the tray back to you"),
                        )?;
                    }
                    ItemId::PANNING_TRAY_GOLD_NUGGET => {
                        player.message(cx, Some("You give the panning tray to the expert"))?;
                        npcsay(cx, Some(player), Some(n), &["Did you realize there is something in this tray ?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["Err, not really"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Check it out thoroughly first"]).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("The expert hands you back the tray"),
                        )?;
                    }
                    ItemId::PANNING_TRAY => {
                        player.message(cx, Some("You give the panning tray to the expert"))?;
                        npcsay(cx, Some(player), Some(n), &["I have no need for panning trays"]).await?;
                    }
                    ItemId::CRACKED_ROCK_SAMPLE => {
                        say(cx, Some(player), Some(n), &["I found this rock..."]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["What a shame it's cracked, this looks like it would have been a good sample"],
                        )
                        .await?;
                    }
                    ItemId::TALISMAN_OF_ZAROS => {
                        say(cx, Some(player), Some(n), &["What about this ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Unusual...", "This object doesn't appear right...", "Hmmmm....."],
                        )
                        .await?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I wonder...Let me check my guide...",
                                "Could it be ? surely not...",
                                "From the markings on it it seems to be",
                                "a ceremonial ornament to a god named...",
                                "Zaros? I have never heard of him before",
                                "This is a great discovery, we know very little",
                                "of the pagan gods that people worshipped",
                                "in the olden days. There is some strange writing",
                                "embossed upon it - it says",
                                "'Zaros will return and wreak his vengeance",
                                "upon Zamorak the pretender' - I wonder what",
                                "it means by that? Some silly superstition probably.",
                                "Still, I wonder what this is doing around here...",
                                "I'll tell you what, as you have found this",
                                "I will allow you to use the private dig shaft",
                                "You obviously have a keen eye...",
                                "Take this letter and give it to one of the workmen",
                                "And they will allow you to use it",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The expert hands you a letter"))?;
                        // The talisman may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::TALISMAN_OF_ZAROS.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::DIGSITE_SCROLL.id())?))?;
                    }
                    ItemId::UNIDENTIFIED_LIQUID => {
                        say(cx, Some(player), Some(n), &["Do you know what this is ?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Where did you get this ?"]).await?;
                        say(cx, Some(player), Some(n), &["From one of the barrels at the digsite"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["This is a dangerous liquid called nitroglycerin", "Be careful how you handle it"],
                        )
                        .await?;
                        // The liquid may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_LIQUID.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::NITROGLYCERIN.id())?))?;
                    }
                    ItemId::NITROGLYCERIN => {
                        say(cx, Some(player), Some(n), &["Can you tell me any more about this ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "nitroglycerin...this is a dangerous substance",
                                "This is normally mixed with other chemicals",
                                "To produce a potent compound...",
                                "Be sure not to drop it!",
                                "That stuff is highly volatile...",
                            ],
                        )
                        .await?;
                    }
                    ItemId::UNIDENTIFIED_POWDER => {
                        say(cx, Some(player), Some(n), &["Do you know what this powder is ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Really you do find the most unusual items",
                                "I know what this is...",
                                "It's called ammonium nitrate - A strong chemical",
                                "Why you want this i'll never know...",
                            ],
                        )
                        .await?;
                        // The powder may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_POWDER.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::AMMONIUM_NITRATE.id())?))?;
                    }
                    ItemId::MIXED_CHEMICALS_1 => {
                        say(cx, Some(player), Some(n), &["Hey, look at this"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hmmm, that looks dangerous...", "Handle it carefully and don't drop it!"],
                        )
                        .await?;
                    }
                    ItemId::EXPLOSIVE_COMPOUND => {
                        say(cx, Some(player), Some(n), &["What do you think about this ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["What have you concocted now ?", "Just be careful when playing with chemicals..."],
                        )
                        .await?;
                    }
                    ItemId::MIXED_CHEMICALS_2 => {
                        say(cx, Some(player), Some(n), &["See what I have done with the compound now"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Seriously, I think you have a death wish!",
                                "What on earth are you going to do with that stuff ?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I'll find a use for it"]).await?;
                    }
                    ItemId::STONE_TABLET => {
                        // QUEST COMPLETION!!
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? == (-1) {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I don't need another tablet", "One is enough thank you!"],
                            )
                            .await?;
                            return Ok(());
                        }
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? == 6 {
                            say(cx, Some(player), Some(n), &["I found this in a hidden cavern beneath the digsite"])
                                .await?;
                            // The tablet may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::STONE_TABLET.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(cx, Some(player), Some(n), &["Incredible!"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["There is an altar down there", "The place is crawling with skeletons!"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Yuck!",
                                    "This is an amazing discovery!",
                                    "All this while we were convinced...",
                                    "That no other race had lived here",
                                    "It seems the followers of Saradomin",
                                    "Have tried to cover up the evidence of the zaros altar",
                                    "This whole city must have been built over it!",
                                    "Thanks for your help",
                                    "Your sharp eyes have spotted what many have missed...",
                                    "Here, take this as your reward",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The expert gives you 2 gold bars as payment"))?;
                            give(cx, Some(player), ItemId::GOLD_BAR.id(), 2)?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::DIGSITE)
                                .await?;
                        }
                    }
                    ItemId::BELT_BUCKLE => {
                        say(cx, Some(player), Some(n), &["Have a look at this unusual item"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Let me see..", "This is a belt buckle", "I should imagine it came from a guard"],
                        )
                        .await?;
                    }
                    ItemId::BONES => {
                        say(cx, Some(player), Some(n), &["Have a look at these bones"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah yes, a fine bone example",
                                "No noticeable fractures, and in good condition",
                                "There are common cow bones however",
                                "They have no archaeological value",
                            ],
                        )
                        .await?;
                    }
                    ItemId::BROKEN_ARROW => {
                        say(cx, Some(player), Some(n), &["Have a look at this arrow"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "No doubt this arrow was shot by a strong warrior",
                                "It's split in half!",
                                "It is not a valuable object though...",
                            ],
                        )
                        .await?;
                    }
                    ItemId::BROKEN_GLASS_DIGSITE_LVL_2 => {
                        say(cx, Some(player), Some(n), &["Have a look at this glass"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hey you should be careful of that", "It might cut your fingers, throw it away!"],
                        )
                        .await?;
                    }
                    ItemId::BROKEN_STAFF => {
                        say(cx, Some(player), Some(n), &["Have a look at this staff"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Look at this...interesting",
                                "This appers to belong to a cleric of some kind",
                                "Certainly not a follower of saradomin however...",
                                "I wonder if there was another civilization before the saradominists ?",
                            ],
                        )
                        .await?;
                    }
                    ItemId::BUTTONS => {
                        say(cx, Some(player), Some(n), &["I found these buttons"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Let's have a look",
                                "Ah, I think these are from the nobility",
                                "Perhaps a royal servant ?",
                                "Not valuable but an unusual find for this area",
                            ],
                        )
                        .await?;
                    }
                    ItemId::CERAMIC_REMAINS => {
                        say(cx, Some(player), Some(n), &["I found some potery pieces"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Yes many parts are discovered", "The inhabitants of these parts were great potters..."],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["You mean they were good at using potions ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["No no silly - they are were known for their skill with clay"],
                        )
                        .await?;
                    }
                    ItemId::DAMAGED_ARMOUR_1 => {
                        say(cx, Some(player), Some(n), &["I found some old armour"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hmm...unusual",
                                "This armour dosen't seem to match with the other finds",
                                "Keep looking, this could be evidence of an older civilization!",
                            ],
                        )
                        .await?;
                    }
                    ItemId::DAMAGED_ARMOUR_2 => {
                        say(cx, Some(player), Some(n), &["I found some armour"]).await?;
                        npcsay(cx, Some(player), Some(n), &["It looks like the wearer of this fought a mighty battle"])
                            .await?;
                    }
                    ItemId::NEEDLE => {
                        say(cx, Some(player), Some(n), &["I found a needle"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hmm yes, I wondered why this race were so well dressed!",
                                "It looks like they had a mastery of needlework",
                            ],
                        )
                        .await?;
                    }
                    ItemId::OLD_BOOT => {
                        say(cx, Some(player), Some(n), &["Have a look at this"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Ah yes, an old boot", "Not really an ancient artifact is it?"],
                        )
                        .await?;
                    }
                    ItemId::OLD_TOOTH => {
                        say(cx, Some(player), Some(n), &["Hey look at this"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh, an old tooth", "..It looks like it has come from a mighty being"],
                        )
                        .await?;
                    }
                    ItemId::DIGSITE_SCROLL => {
                        npcsay(cx, Some(player), Some(n), &["There's no point in giving me this back!"]).await?;
                    }
                    ItemId::ROCK_SAMPLE_GREEN | ItemId::ROCK_SAMPLE_ORANGE | ItemId::ROCK_SAMPLE_PURPLE => {
                        //rock samples
                        say(cx, Some(player), Some(n), &["Have a look at this rock"]).await?;
                        if i.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_ORANGE.id() {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["This rock has been picked at", "It looks like it could belong to someone..."],
                            )
                            .await?;
                        } else if i.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_GREEN.id() {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["This has been partly prepared", "It looks like it may belong to someone..."],
                            )
                            .await?;
                        } else if i.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_PURPLE.id() {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["This rock is not naturally formed", "It looks like it might belong to someone..."],
                            )
                            .await?;
                        }
                    }
                    ItemId::ROTTEN_APPLES => {
                        say(cx, Some(player), Some(n), &["I found these..."]).await?;
                        npcsay(cx, Some(player), Some(n), &["Ew! throw them away this instant!"]).await?;
                    }
                    ItemId::RUSTY_SWORD => {
                        say(cx, Some(player), Some(n), &["I found an old sword"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh, its very rusty isn't it ?",
                                "I'm not sure this sword belongs here",
                                "It looks very out of place...",
                            ],
                        )
                        .await?;
                    }
                    ItemId::VASE => {
                        say(cx, Some(player), Some(n), &["I found a vase"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Ah yes these are commonly found in these parts", "Not a valuable item"],
                        )
                        .await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
