// Translated from fastrsc/content/plugins/authentic/npcs/varrock/TeaSeller.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct TeaSeller {
    me: Weak<TeaSeller>,
    pub shop: Field<Shop>,
}
impl TeaSeller {
    pub fn new(cx: &Cx) -> Result<Rc<TeaSeller>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop =
            Shop::new(cx, false, 30000, 100, 60, 2, &[Item::new_i32_i32(cx, ItemId::CUP_OF_TEA.id(), 20)?])?;
        Ok(Rc::new_cyclic(|me| TeaSeller { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TeaSeller> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for TeaSeller {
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
impl OpNpcTrigger for TeaSeller {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TakeObjTrigger for TeaSeller {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(i.get_id(cx)? == ItemId::DISPLAY_TEA.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::DISPLAY_TEA.id() {
                let n: Option<Npc> = player.get_world(cx)?.get_npc_by_id(cx, NpcId::TEA_SELLER.id())?;
                if n.is_none() {
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Hey ! get your hands off that tea !",
                        "That's for display purposes only",
                        "Im not running a charity here !",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for TeaSeller {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::TEA_SELLER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Greetings!", "Are you in need of refreshment ?"]).await?;
            let options: Arr<Option<String>> = arr![
                Some("Yes please".to_string()),
                Some("No thanks".to_string()),
                Some("What are you selling ?".to_string()),
            ];
            let option: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            match option {
                0 => {
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["Well, if you're sure", "You know where to come if you do !"])
                        .await?;
                }
                2 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Only the most delicious infusion",
                            "Of the leaves of the tea plant",
                            "Grown in the exotic regions of this world...",
                            "Buy yourself a cup !",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
}
