// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/BartenderFlyingHorseInn.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct BartenderFlyingHorseInn {
    me: Weak<BartenderFlyingHorseInn>,
    pub bartender: Field<i32>,
}
impl BartenderFlyingHorseInn {
    pub fn new(cx: &Cx) -> Result<Rc<BartenderFlyingHorseInn>> {
        #[allow(unused_mut)]
        let mut this_bartender: i32 = NpcId::BARTENDER_ARDOUGNE.id();
        Ok(Rc::new_cyclic(|me| BartenderFlyingHorseInn { me: me.clone(), bartender: Field::new(this_bartender) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BartenderFlyingHorseInn> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for BartenderFlyingHorseInn {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == self.bartender.get());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == self.bartender.get() {
                npcsay(cx, Some(player), Some(n), &["Would you like to buy a drink?"]).await?;
                say(cx, Some(player), Some(n), &["What do you serve?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Beer"]).await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["I'll have a beer then", "I'll not have anything then"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Ok, that'll be two coins"]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                        give(cx, Some(player), ItemId::BEER.id(), 1)?;
                        player.message(cx, Some("You buy a pint of beer"))?;
                    } else {
                        say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
