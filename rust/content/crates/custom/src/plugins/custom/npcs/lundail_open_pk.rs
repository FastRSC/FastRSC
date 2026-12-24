// Translated from fastrsc/content/plugins/custom/npcs/LundailOpenPk.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LundailOpenPk {
    me: Weak<LundailOpenPk>,
    pub shop: Field<Shop>,
}
impl LundailOpenPk {
    pub fn new(cx: &Cx) -> Result<Rc<LundailOpenPk>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            500,
            190,
            60,
            10,
            &[
                Item::new_i32_i32(cx, ItemId::AIR_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::FIRE_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::WATER_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::EARTH_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::MIND_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::BODY_RUNE.id(), 50000)?,
                Item::new_i32_i32(cx, ItemId::CHAOS_RUNE.id(), 5000)?,
                Item::new_i32_i32(cx, ItemId::NATURE_RUNE.id(), 1500)?,
                Item::new_i32_i32(cx, ItemId::DEATH_RUNE.id(), 1500)?,
                Item::new_i32_i32(cx, ItemId::BLOOD_RUNE.id(), 1000)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| LundailOpenPk { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LundailOpenPk> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for LundailOpenPk {
    fn get_shops(&self, cx: &Cx, word: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for LundailOpenPk {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for LundailOpenPk {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["well hello sir"]).await?;
            npcsay(cx, Some(player), Some(n), &["hello brave adventurer", "how can i help you?"]).await?;
            let option: i32 =
                multi(cx, player, Some(n), &["what are you selling?", "what's that big old building behind us?"])
                    .await?;
            match option {
                0 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "why, i sell rune stones",
                            "i've got some good stuff, real powerful little rocks",
                            "take a look",
                        ],
                    )
                    .await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                }
                1 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "why that my friend...",
                            "...is the mage battle arena",
                            "top mages come from all over to compete in the arena",
                            "few return back, most get fried...hence the smell",
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["hmmm.. i did notice"]).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(player.get_config(cx)?.want_openpk_points(cx)? && (n.get_id(cx)? == NpcId::LUNDAIL.id()));
    }
}
