// Translated from fastrsc/content/plugins/authentic/npcs/falador/MakeOverMage.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::quests::free::peeling_the_onion::PeelingTheOnion;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MakeOverMage {
    me: Weak<MakeOverMage>,
}
impl MakeOverMage {
    pub fn new(cx: &Cx) -> Result<Rc<MakeOverMage>> {
        Ok(Rc::new_cyclic(|me| MakeOverMage { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MakeOverMage> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn make_over_mage_authentic_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["Are you happy with your looks?", "If not I can change them for the cheap cheap price", "Of 3000 coins"],
        )
        .await?;
        let opt: i32 =
            multi(cx, player, Some(npc), &["I'm happy with how I look thank you", "Yes change my looks please"])
                .await?;
        if opt == 1 {
            if !ifheld(cx, player, ItemId::COINS.id(), 3000)? {
                say(cx, Some(player), Some(npc), &["I'll just go and get the cash"]).await?;
            } else {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 3000)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                action_sender::send_appearance_screen(cx, Some(player))?;
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for MakeOverMage {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.pride_month(cx)?
                && (!(player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::CAPE_OF_INCLUSION.id())?
                    || nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::CAPE_OF_INCLUSION.id())?))
            {
                say(cx, Some(player), Some(npc), &["What is that cape you're wearing?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Oh this?",
                        "It's a cape of inclusion",
                        "It's meant to show that the people of runescape",
                        "support acceptance and inclusion",
                        "And a small symbol to show that we can all get along",
                    ],
                )
                .await?;
                if multi(cx, player, Some(npc), &["Can I have one?", "Ok"]).await? == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Sure! Wear it with pride, and spread the message of love everywhere"],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::CAPE_OF_INCLUSION.id(), 1)?;
                    mes(cx, &["The make over mage hands you your very own cape of inclusion"])?;
                    player.get_cache(cx)?.store_str_i64(
                        cx,
                        Some("pride_cape"),
                        player.get_world(cx)?.wall_time(cx)?,
                    )?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
            }
            if nn(&config(cx)?)?.want_custom_quests(cx)?
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?
                    >= PeelingTheOnion::STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE)
            {
                PeelingTheOnion::make_over_mage_dialogue(cx, player, npc).await?;
                return Ok(());
            }
            if player.get_cache(cx)?.has_key(cx, Some("ogre_makeover_voucher"))? {
                PeelingTheOnion::free_makeover(cx, player, npc).await?;
                return Ok(());
            }
            MakeOverMage::make_over_mage_authentic_dialogue(cx, player, npc).await?;
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MAKE_OVER_MAGE.id());
    }
}
