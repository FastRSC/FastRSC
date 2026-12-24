// Translated from fastrsc/content/plugins/authentic/npcs/CraftingEquipmentShops.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CraftingEquipmentShops {
    me: Weak<CraftingEquipmentShops>,
    pub shop: Field<Option<Shop>>,
    pub shops: Field<Option<Arr<Option<Shop>>>>,
}
impl CraftingEquipmentShops {
    pub fn new(cx: &Cx) -> Result<Rc<CraftingEquipmentShops>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        #[allow(unused_mut)]
        let mut this_shops: Option<Arr<Option<Shop>>> = None;
        Ok(Rc::new_cyclic(|me| CraftingEquipmentShops {
            me: me.clone(),
            shop: Field::new(this_shop),
            shops: Field::new(this_shops),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CraftingEquipmentShops> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_npc_player(&self, cx: &Cx, n: Npc, player: Player) -> Result<Option<Shop>> {
        let mut accessed_shop: Option<Shop> = None;
        let location: Option<Point> = player.get_location(cx)?;
        for current_shop in nn(&self.shops.get())?.to_vec() {
            if current_shop.is_some() {
                for i in nn(&nn(&current_shop)?.owner_ids(cx)?)?.to_vec() {
                    if i == n.get_id(cx)? {
                        accessed_shop = current_shop;
                    }
                }
            }
        }
        return Ok(accessed_shop);
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            let shop_items: List<Item> = List::new();
            shop_items.add_each(&[
                Item::new_i32_i32(cx, ItemId::CHISEL.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::RING_MOULD.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::NECKLACE_MOULD.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::AMULET_MOULD.id(), 2)?,
            ]);
            if nn(&world)?.get_server(cx)?.get_config(cx)?.based_config_data(cx)? >= 28 {
                shop_items.add_each(&[
                    Item::new_i32_i32(cx, ItemId::NEEDLE.id(), 3)?,
                    Item::new_i32_i32(cx, ItemId::THREAD.id(), 100)?,
                ]);
            }
            if nn(&world)?.get_server(cx)?.get_config(cx)?.based_config_data(cx)? >= 29 {
                shop_items.add_each(&[Item::new_i32_i32(cx, ItemId::HOLY_SYMBOL_MOULD.id(), 3)?]);
            }
            if nn(&world)?.get_server(cx)?.get_config(cx)?.want_custom_sprites(cx)? {
                shop_items.add_each(&[Item::new_i32_i32(cx, ItemId::CROWN_MOULD.id(), 2)?]);
            }
            let final_items: Arr<Option<Item>> = Arr::filled(shop_items.size(), None)?;
            self.shop.set(Some(Shop::new(
                cx,
                false,
                5000,
                100,
                65,
                2,
                &shop_items.to_array_into(&final_items).to_vec(),
            )?));
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for CraftingEquipmentShops {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        if self.shops.get().is_none() {
            self.shops.set(Some(Arr::filled(2, None)?));
            nn(&self.shops.get())?.set(
                0,
                Some(Shop::new_shop_str_i32s(cx, self.get_shop_world(cx, world)?, "Al_Kharid", &[NpcId::DOMMIK.id()])?),
            )?;
            nn(&self.shops.get())?.set(
                1,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    self.get_shop_world(cx, world)?,
                    "Rimmington",
                    &[NpcId::ROMMIK.id()],
                )?),
            )?;
        }
        return Ok(self.shops.get());
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Err(Fault::with(Throwable::RuntimeException, "Method not used.".to_string()));
    }
}
impl OpNpcTrigger for CraftingEquipmentShops {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let store_owner: Option<Npc> = player.get_world(cx)?.get_npc(
                cx,
                n.get_id(cx)?,
                player.get_x(cx)? - 2,
                player.get_x(cx)? + 2,
                player.get_y(cx)? - 2,
                player.get_y(cx)? + 2,
            )?;
            if store_owner.is_none() {
                return Ok(());
            }
            let shop: Option<Shop> = self.get_shop_npc_player(cx, n, player)?;
            if fastrsc_java::string::equals_ignore_case(&command, "Trade") && nn(&config(cx)?)?.right_click_trade(cx)? {
                if !player.get_qol_opt_out(cx)? {
                    player.set_accessing_shop(cx, shop)?;
                    action_sender::show_shop(cx, Some(player), shop)?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Right click trading is a QoL feature which you are opted out of."),
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Consider using an original RSC client so that you don't see the option."),
                    )?;
                }
            }
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for CraftingEquipmentShops {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::ROMMIK.id()) || (n.get_id(cx)? == NpcId::DOMMIK.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let shop: Option<Shop> = self.get_shop_npc_player(cx, n, player)?;
            if shop.is_some() {
                npcsay(cx, Some(player), Some(n), &["Would you like to buy some crafting equipment"]).await?;
                let option: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["No I've got all the crafting equipment I need", "Let's see what you've got then"],
                )
                .await?;
                if option == 0 {
                    npcsay(cx, Some(player), Some(n), &["Ok fair well on your travels"]).await?;
                } else if option == 1 {
                    player.set_accessing_shop(cx, shop)?;
                    action_sender::show_shop(cx, Some(player), shop)?;
                }
            }
            Ok(())
        })
    }
}
