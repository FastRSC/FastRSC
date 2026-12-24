// Translated from fastrsc/content/plugins/authentic/quests/free/Dorics.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct Dorics {
    me: Weak<Dorics>,
}
impl Dorics {
    pub fn new(cx: &Cx) -> Result<Rc<Dorics>> {
        Ok(Rc::new_cyclic(|me| Dorics { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Dorics> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn doric_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(cx, Some(player), Some(n), &["Hello traveller, what brings you to my humble smithy?"]).await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I wanted to use your anvils",
                        "Mind your own business, shortstuff",
                        "I was just checking out the landscape",
                        "What do you make here?",
                    ],
                )
                .await?;
                if choice == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "My anvils get enough work with my own use",
                            "I make amulets, it takes a lot of work.",
                            "If you could get me some more materials I could let you use them",
                        ],
                    )
                    .await?;
                    let choice2: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Yes I will get you materials", "No, hitting rocks is for the boring people, sorry."],
                    )
                    .await?;
                    // Do not send to client
                    if choice2 == 0 {
                        say(cx, Some(player), Some(n), &["Yes I will get you materials"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well, clay is what I use more than anything. I make casts",
                                "Could you get me 6 clay, and 4 copper ore and 2 iron ore please?",
                                "I could pay a little, and let you use my anvils",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Certainly, I will get them for you. goodbye"]).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                    } else if choice2 == 1 {
                        say(cx, Some(player), Some(n), &["No, hitting rocks is for the boring people, sorry"]).await?;
                        npcsay(cx, Some(player), Some(n), &["That is your choice, nice to meet you anyway"]).await?;
                    }
                } else if choice == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "How nice to meet someone with such pleasant manners",
                            "Do come again when you need to shout at someone smaller than you",
                        ],
                    )
                    .await?;
                } else if choice == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "We have a fine town here, it suits us very well",
                            "Please enjoy your travels. And do visit my friends in their mine",
                        ],
                    )
                    .await?;
                } else if choice == 3 {
                    npcsay(cx, Some(player), Some(n), &["I make amulets. I am the best maker of them in Runescape"])
                        .await?;
                    say(cx, Some(player), Some(n), &["Do you have any to sell?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Not at the moment, sorry. Try again later"]).await?;
                }
            }
            1 => {
                npcsay(cx, Some(player), Some(n), &["Have you got my materials yet traveller?"]).await?;
                if ((player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::CLAY.id())? >= 6)
                    && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COPPER_ORE.id())?
                        >= 4))
                    && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::IRON_ORE.id())? >= 2)
                {
                    say(cx, Some(player), Some(n), &["I have everything you need"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Many thanks, pass them here please"]).await?;
                    player.message(cx, Some("You hand the clay, copper and iron to Doric"))?;
                    // The clay or ores may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                    if ((!ifheld(cx, player, ItemId::CLAY.id(), 6)?)
                        || (!ifheld(cx, player, ItemId::COPPER_ORE.id(), 4)?))
                        || (!ifheld(cx, player, ItemId::IRON_ORE.id(), 2)?)
                    {
                        return Ok(());
                    }
                    for i in 0..6 {
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CLAY.id())?))?;
                    }
                    for i in 0..4 {
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COPPER_ORE.id())?))?;
                    }
                    for i in 0..2 {
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::IRON_ORE.id())?))?;
                    }
                    npcsay(cx, Some(player), Some(n), &["I can spare you some coins for your trouble"]).await?;
                    player.message(cx, Some("Doric hands you 180 coins"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 180)?))?;
                    npcsay(cx, Some(player), Some(n), &["Please use my anvils any time you want"]).await?;
                    player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::DORICS_QUEST).await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, -1)?;
                } else {
                    say(cx, Some(player), Some(n), &["Sorry, I don't have them all yet"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Not to worry, stick at it", "Remember I need 6 Clay, 4 Copper ore and 2 Iron ore"],
                    )
                    .await?;
                }
            }
            -1 => {
                npcsay(cx, Some(player), Some(n), &["Hello traveller, how is your Metalworking coming along?"]).await?;
                say(cx, Some(player), Some(n), &["Not too bad thanks Doric"]).await?;
                npcsay(cx, Some(player), Some(n), &["Good, the love of metal is a thing close to my heart"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for Dorics {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::DORICS_QUEST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Doric's quest".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.dorics_quest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("You have completed Dorics quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.dorics_quest.get().reward(cx)?;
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
impl TalkNpcTrigger for Dorics {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::DORIC.id() {
                self.doric_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DORIC.id());
    }
}
