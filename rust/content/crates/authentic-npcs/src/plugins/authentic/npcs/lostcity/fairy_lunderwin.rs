// Translated from fastrsc/content/plugins/authentic/npcs/lostcity/FairyLunderwin.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FairyLunderwin {
    me: Weak<FairyLunderwin>,
}
impl FairyLunderwin {
    pub fn new(cx: &Cx) -> Result<Rc<FairyLunderwin>> {
        Ok(Rc::new_cyclic(|me| FairyLunderwin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FairyLunderwin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for FairyLunderwin {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FAIRY_LUNDERWIN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::FAIRY_LUNDERWIN.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I am buying cabbage, we have no such thing where I come from",
                        "I pay hansomly for this wounderous object",
                        "Would 100 gold coins per cabbage be a fair price?",
                    ],
                )
                .await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CABBAGE.id(), Some(false))?
                    || player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::SPECIAL_DEFENSE_CABBAGE.id(),
                        Some(false),
                    )?
                {
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Yes, I will sell you all my cabbages", "No, I will keep my cabbbages"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), Some(n), &["Yes, I will sell you all my cabbages"]).await?;
                        while player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CABBAGE.id(), Some(false))?
                            || player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SPECIAL_DEFENSE_CABBAGE.id(),
                                Some(false),
                            )?
                        {
                            mes(cx, &["You sell a cabbage"])?;
                            delay_none(cx).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CABBAGE.id(), Some(false))? {
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::CABBAGE.id(), 1)?))?;
                            } else if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SPECIAL_DEFENSE_CABBAGE.id(),
                                Some(false),
                            )? {
                                let _ = player.get_carried_items(cx)?.remove(
                                    cx,
                                    Some(Item::new_i32_i32(cx, ItemId::SPECIAL_DEFENSE_CABBAGE.id(), 1)?),
                                )?;
                            }
                            give(cx, Some(player), ItemId::COINS.id(), 100)?;
                        }
                        npcsay(cx, Some(player), Some(n), &["Good doing buisness with you"]).await?;
                    } else if menu == 1 {
                        say(cx, Some(player), Some(n), &["No, I will keep my cabbages"]).await?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["Alas I have no cabbages either"]).await?;
                }
            }
            Ok(())
        })
    }
}
