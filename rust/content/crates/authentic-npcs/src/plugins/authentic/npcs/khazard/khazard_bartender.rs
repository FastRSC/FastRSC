// Translated from fastrsc/content/plugins/authentic/npcs/khazard/KhazardBartender.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct KhazardBartender {
    me: Weak<KhazardBartender>,
}
impl KhazardBartender {
    pub fn new(cx: &Cx) -> Result<Rc<KhazardBartender>> {
        Ok(Rc::new_cyclic(|me| KhazardBartender { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KhazardBartender> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for KhazardBartender {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KHAZARD_BARTENDER.id() {
                say(cx, Some(player), Some(n), &["Hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hello, what can i get you? we have all sorts of brew"]).await?;
                let bar: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I'll have a beer please", "I'd like a khali brew please", "Got any news?"],
                )
                .await?;
                if bar == 0 {
                    npcsay(cx, Some(player), Some(n), &["There you go, that's one gold coin"]).await?;
                    // The beer is not given without the coin, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::COINS.id(), 1)? {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BEER.id())?))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COINS.id())?))?;
                } else if bar == 1 {
                    npcsay(cx, Some(player), Some(n), &["There you go", "No charge"]).await?;
                    give(cx, Some(player), ItemId::KHALI_BREW.id(), 1)?;
                } else if bar == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well have you seen the famous khazard fight arena?",
                            "I've seen some grand battles in my time..",
                            "Ogres, goblins, even dragons, they all come to fight",
                            "The poor slaves of general khazard",
                        ],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KHAZARD_BARTENDER.id());
    }
}
