// Translated from fastrsc/content/plugins/authentic/npcs/brimhaven/AlfonseTheWaiter.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;

pub struct AlfonseTheWaiter {
    me: Weak<AlfonseTheWaiter>,
    pub shop: Field<Shop>,
}
impl AlfonseTheWaiter {
    pub fn new(cx: &Cx) -> Result<Rc<AlfonseTheWaiter>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            10000,
            110,
            75,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::HERRING.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::COD.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::TUNA.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::LOBSTER.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::SWORDFISH.id(), 2)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| AlfonseTheWaiter { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AlfonseTheWaiter> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for AlfonseTheWaiter {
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
impl OpNpcTrigger for AlfonseTheWaiter {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for AlfonseTheWaiter {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ALFONSE_THE_WAITER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Welcome to the shrimp and parrot", "Would you like to order sir?"],
                )
                .await?;
                let mut menu: i32 = 0;
                if ShieldOfArrav::is_black_arm_gang(cx, player)?
                    || ((((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)?
                        != 1)
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)?
                            != 2))
                        && (!player.get_cache(cx)?.has_key(cx, Some("pheonix_mission"))?))
                        && (!player.get_cache(cx)?.has_key(cx, Some("pheonix_alf"))?))
                {
                    menu = multi(cx, player, Some(n), &["Yes please", "No thankyou"]).await?;
                } else {
                    menu = multi(cx, player, Some(n), &["Yes please", "No thankyou", "Do you sell Gherkins?"]).await?;
                }
                if menu == 0 {
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Hmm ask Charlie the cook round the back", "He may have some Gherkins for you"],
                    )
                    .await?;
                    mes(cx, &["Alfonse winks"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("talked_alf"), true)?;
                    player.get_cache(cx)?.remove(cx, Some("pheonix_alf"))?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ALFONSE_THE_WAITER.id());
    }
}
