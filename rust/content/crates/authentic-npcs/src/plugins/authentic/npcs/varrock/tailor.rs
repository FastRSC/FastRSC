// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Tailor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Tailor {
    me: Weak<Tailor>,
    pub shop: Field<Shop>,
}
impl Tailor {
    pub fn new(cx: &Cx) -> Result<Rc<Tailor>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            30000,
            130,
            40,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::CHEFS_HAT.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::BLUE_WIZARDSHAT.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::YELLOW_CAPE.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::GREY_WOLF_FUR.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::FUR.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::NEEDLE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::THREAD.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::LEATHER_GLOVES.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BOOTS.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::PRIEST_ROBE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::PRIEST_GOWN.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::BROWN_APRON.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::PINK_SKIRT.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BLACK_SKIRT.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::BLUE_SKIRT.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::RED_CAPE.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::EYE_PATCH.id(), 3)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Tailor { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Tailor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Tailor {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for Tailor {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Tailor {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::TAILOR.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Now you look like someone who goes to a lot of fancy dress parties"])
                .await?;
            say(cx, Some(player), Some(n), &["Errr... what are you saying exactly?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["I'm just saying that perhaps you would like to peruse my selection of garments"],
            )
            .await?;
            let opt: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["I think I might just leave the perusing for now thanks", "OK,lets see what you've got then"],
            )
            .await?;
            //do not send over
            if opt == 0 {
                say(cx, Some(player), Some(n), &["I think I might just leave the perusing for now thanks"]).await?;
            } else if opt == 1 {
                say(cx, Some(player), Some(n), &["OK,let's see what you've got then"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
}
