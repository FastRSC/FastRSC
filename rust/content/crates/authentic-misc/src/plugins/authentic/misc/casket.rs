// Translated from fastrsc/content/plugins/authentic/misc/Casket.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Casket {
    me: Weak<Casket>,
}
impl Casket {
    pub fn new(cx: &Cx) -> Result<Rc<Casket>> {
        Ok(Rc::new_cyclic(|me| Casket { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Casket> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for Casket {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::CASKET.id());
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::CASKET.id() {
                let random_chance_open: i32 = data_conversions::random(cx, 0, 1081)?;
                // Only 3 additional casket opens in replays,
                // 40gp twice from Tylerbeg, 1 uncut sapphire from Luis
                mes(cx, &["you open the casket"])?;
                delay(cx, 2).await?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CASKET.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                player.player_server_message(cx, MessageType::QUEST, Some("you find some treasure inside!"))?;
                // Coins, 54.11% chance
                if random_chance_open <= 585 {
                    // Randomly gives different coin amounts
                    let random_chance_coin: i32 = data_conversions::random(cx, 0, 6)?;
                    if random_chance_coin == 0 {
                        give(cx, Some(player), ItemId::COINS.id(), 10)?;
                    } else if random_chance_coin == 1 {
                        give(cx, Some(player), ItemId::COINS.id(), 20)?;
                    } else if random_chance_coin == 2 {
                        give(cx, Some(player), ItemId::COINS.id(), 40)?;
                    } else if random_chance_coin == 3 {
                        give(cx, Some(player), ItemId::COINS.id(), 80)?;
                    } else if random_chance_coin == 4 {
                        give(cx, Some(player), ItemId::COINS.id(), 160)?;
                    } else if random_chance_coin == 5 {
                        give(cx, Some(player), ItemId::COINS.id(), 320)?;
                    } else {
                        give(cx, Some(player), ItemId::COINS.id(), 640)?;
                    }
                } else if random_chance_open <= 859 {
                    // Uncut sapphire, 25.34% chance
                    give(cx, Some(player), ItemId::UNCUT_SAPPHIRE.id(), 1)?;
                } else if random_chance_open <= 990 {
                    // Uncut emerald, 12.11% chance
                    give(cx, Some(player), ItemId::UNCUT_EMERALD.id(), 1)?;
                } else if random_chance_open <= 1047 {
                    //Uncut ruby, 5.27% chance
                    give(cx, Some(player), ItemId::UNCUT_RUBY.id(), 1)?;
                } else if random_chance_open <= 1064 {
                    // Uncut diamond, 1.57% chance
                    give(cx, Some(player), ItemId::UNCUT_DIAMOND.id(), 1)?;
                } else {
                    // Tooth halves, 1.56% chance
                    // Randomly give one part or the other
                    let random_chance_key: i32 = data_conversions::random(cx, 0, 1)?;
                    if random_chance_key == 0 {
                        give(cx, Some(player), ItemId::TOOTH_KEY_HALF.id(), 1)?;
                    } else {
                        give(cx, Some(player), ItemId::LOOP_KEY_HALF.id(), 1)?;
                    }
                }
            }
            Ok(())
        })
    }
}
