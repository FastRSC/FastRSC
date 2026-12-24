// Translated from fastrsc/content/plugins/authentic/npcs/varrock/DancingDonkeyInnBartender.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct DancingDonkeyInnBartender {
    me: Weak<DancingDonkeyInnBartender>,
}
impl DancingDonkeyInnBartender {
    pub const BARTENDER: i32 = NpcId::BARTENDER_EAST_VARROCK.id();
    pub fn new(cx: &Cx) -> Result<Rc<DancingDonkeyInnBartender>> {
        Ok(Rc::new_cyclic(|me| DancingDonkeyInnBartender { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DancingDonkeyInnBartender> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn buy_beer(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["ok then, that's two gold coins please"]).await?;
        if ifheld(cx, player, ItemId::COINS.id(), 2)? {
            player.message(cx, Some("you give two coins to the barman"))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
            player.message(cx, Some("he gives you a cold beer"))?;
            give(cx, Some(player), ItemId::BEER.id(), 1)?;
            npcsay(cx, Some(player), Some(n), &["cheers"]).await?;
            say(cx, Some(player), Some(n), &["cheers"]).await?;
        } else {
            player.message(cx, Some("you don't have enough gold"))?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for DancingDonkeyInnBartender {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == DancingDonkeyInnBartender::BARTENDER);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == DancingDonkeyInnBartender::BARTENDER {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["good day to you, brave adventurer", "can i get you a refreshing beer"],
                )
                .await?;
                let menu: i32 = multi(cx, player, Some(n), &["yes please", "no thanks", "how much?"]).await?;
                if menu == 0 {
                    self.buy_beer(cx, player, n).await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["let me know if you change your mind"]).await?;
                } else if menu == 2 {
                    npcsay(cx, Some(player), Some(n), &["two gold pieces a pint", "so, what do you say?"]).await?;
                    let sub_menu: i32 = multi(cx, player, Some(n), &["yes please", "no thanks"]).await?;
                    if sub_menu == 0 {
                        self.buy_beer(cx, player, n).await?;
                    } else if sub_menu == 1 {
                        npcsay(cx, Some(player), Some(n), &["let me know if you change your mind"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
