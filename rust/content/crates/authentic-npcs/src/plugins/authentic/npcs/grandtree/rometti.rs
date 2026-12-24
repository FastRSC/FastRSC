// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/Rometti.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Rometti {
    me: Weak<Rometti>,
    pub shop: Field<Shop>,
}
impl Rometti {
    pub fn new(cx: &Cx) -> Result<Rc<Rometti>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            3000,
            100,
            55,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::GNOME_ROBE_PINK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_ROBE_GREEN.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_ROBE_PURPLE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_ROBE_CREAM.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_ROBE_BLUE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOMESHAT_PINK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOMESHAT_GREEN.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOMESHAT_PURPLE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOMESHAT_CREAM.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOMESHAT_BLUE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_TOP_PINK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_TOP_GREEN.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_TOP_PURPLE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_TOP_CREAM.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_TOP_BLUE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BOOTS_PINK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BOOTS_GREEN.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BOOTS_PURPLE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BOOTS_CREAM.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BOOTS_BLUE.id(), 5)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Rometti { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Rometti> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Rometti {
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
impl OpNpcTrigger for Rometti {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Rometti {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["hello"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "hello traveller",
                    "have a look at my latest range of gnome fashion",
                    "rometti is the ultimate label in gnome high society",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["really"]).await?;
            npcsay(cx, Some(player), Some(n), &["pastels are all the rage this season"]).await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["i've no time for fashion", "ok then let's have a look"],
            )
            .await?;
            //do not send over
            match option {
                0 => {
                    say(cx, Some(player), Some(n), &["i've no time for fashion"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hmm...i did wonder"]).await?;
                }
                1 => {
                    say(cx, Some(player), Some(n), &["ok then, let's have a look"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ROMETTI.id());
    }
}
