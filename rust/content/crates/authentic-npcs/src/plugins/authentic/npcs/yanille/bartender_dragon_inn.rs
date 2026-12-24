// Translated from fastrsc/content/plugins/authentic/npcs/yanille/BartenderDragonInn.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BartenderDragonInn {
    me: Weak<BartenderDragonInn>,
}
impl BartenderDragonInn {
    pub fn new(cx: &Cx) -> Result<Rc<BartenderDragonInn>> {
        Ok(Rc::new_cyclic(|me| BartenderDragonInn { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BartenderDragonInn> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for BartenderDragonInn {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::BARTENDER_YANILLE.id() {
                npcsay(cx, Some(player), Some(n), &["What can I get you?"]).await?;
                say(cx, Some(player), Some(n), &["What's on the menu?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Dragon bitter and Greenmans ale"]).await?;
                let option: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I'll give it a miss I think", "I'll try the dragon bitter", "Can I have some greenmans ale?"],
                )
                .await?;
                if option == 0 {
                    npcsay(cx, Some(player), Some(n), &["Come back when you're a little thirstier"]).await?;
                } else if option == 1 {
                    npcsay(cx, Some(player), Some(n), &["Ok, that'll be two coins"]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                        player.message(cx, Some("You buy a pint of dragon bitter"))?;
                        give(cx, Some(player), ItemId::DRAGON_BITTER.id(), 1)?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                    } else {
                        say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                    }
                } else if option == 2 {
                    npcsay(cx, Some(player), Some(n), &["Ok, that'll be ten coins"]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 10)? {
                        player.message(cx, Some("You buy a pint of ale"))?;
                        give(cx, Some(player), ItemId::GREENMANS_ALE.id(), 1)?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 10)?))?;
                    } else {
                        say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARTENDER_YANILLE.id());
    }
}
