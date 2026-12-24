// Translated from fastrsc/content/plugins/authentic/npcs/varrock/King.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;

pub struct King {
    me: Weak<King>,
}
impl King {
    pub fn new(cx: &Cx) -> Result<Rc<King>> {
        Ok(Rc::new_cyclic(|me| King { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<King> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for King {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KING.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CERTIFICATE.id(), Some(false))? {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["Your majesty", "I have come to claim the reward", "For the return of the shield of Arrav"],
                )
                .await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 5 {
                    mes(cx, &["You show the certificate to the king"])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "My goodness",
                            "This is the claim for a reward put out by my father",
                            "I never thought I'd see anyone claim this reward",
                            "I see you are claiming half the reward",
                            "So that would come to 600 gold coins",
                        ],
                    )
                    .await?;
                    mes(cx, &["You hand over a certificate"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The king gives you 600 coins"])?;
                    delay(cx, 3).await?;
                    // The certificate may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CERTIFICATE.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player
                        .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)
                        .await?;
                    if ShieldOfArrav::is_black_arm_gang(cx, player)? {
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV,
                            -2,
                        )?;
                    }
                    return Ok(());
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? >= 0
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "The name on this certificate isn't yours!",
                            "I can't give you the reward",
                            "Unless you do the quest yourself",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You have already claimed the reward", "You can't claim it twice"],
                    )
                    .await?;
                    mes(cx, &["Why don't you give this certificate"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["To whoever helped you get the shield"])?;
                    delay(cx, 3).await?;
                }
                return Ok(());
            } else if player.get_carried_items(cx)?.has_catalog_id(
                cx,
                ItemId::BROKEN_SHIELD_ARRAV_1.id(),
                Some(false),
            )? && player.get_carried_items(cx)?.has_catalog_id(
                cx,
                ItemId::BROKEN_SHIELD_ARRAV_2.id(),
                Some(false),
            )? {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["Your majesty", "I have recovered the shield of Arrav", "I would like to claim the reward"],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "The shield of Arrav, eh?",
                        "Yes, I do recall my father putting a reward out for that",
                        "Very well",
                        "Go get the authenticity of the shield verified",
                        "By the curator at the museum",
                        "And I will grant you your reward",
                    ],
                )
                .await?;
                return Ok(());
            }
            say(cx, Some(player), Some(n), &["Greetings, your majesty"]).await?;
            npcsay(cx, Some(player), Some(n), &["Do you have anything of import to say?"]).await?;
            say(cx, Some(player), Some(n), &["Not really"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You will have to excuse me then", "I am very busy", "I have a kingdom to run"],
            )
            .await?;
            Ok(())
        })
    }
}
