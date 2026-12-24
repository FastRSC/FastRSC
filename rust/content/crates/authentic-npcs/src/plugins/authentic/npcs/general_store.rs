// Translated from fastrsc/content/plugins/authentic/npcs/GeneralStore.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct GeneralStore {
    me: Weak<GeneralStore>,
    pub shop_items: Field<Arr<Item>>,
    pub dwarven_shop: Field<Shop>,
    pub shops: Field<Option<Arr<Option<Shop>>>>,
}
impl GeneralStore {
    pub fn new(cx: &Cx) -> Result<Rc<GeneralStore>> {
        #[allow(unused_mut)]
        let mut this_shop_items: Arr<Item> = arr![
            Item::new_i32_i32(cx, ItemId::POT.id(), 3)?,
            Item::new_i32_i32(cx, ItemId::JUG.id(), 2)?,
            Item::new_i32_i32(cx, ItemId::SHEARS.id(), 2)?,
            Item::new_i32_i32(cx, ItemId::BUCKET.id(), 2)?,
            Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 2)?,
            Item::new_i32_i32(cx, ItemId::CHISEL.id(), 2)?,
            Item::new_i32_i32(cx, ItemId::HAMMER.id(), 5)?,
            Item::new_i32_i32(cx, ItemId::SLEEPING_BAG.id(), 10)?,
        ];
        #[allow(unused_mut)]
        let mut this_dwarven_shop: Shop =
            Shop::new(cx, true, 12400, 130, 40, 3, &this_shop_items.copy_of_range_present(0, 7)?.to_vec())?;
        #[allow(unused_mut)]
        let mut this_shops: Option<Arr<Option<Shop>>> = None;
        Ok(Rc::new_cyclic(|me| GeneralStore {
            me: me.clone(),
            shop_items: Field::new(this_shop_items),
            dwarven_shop: Field::new(this_dwarven_shop),
            shops: Field::new(this_shops),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GeneralStore> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_npc_player(&self, cx: &Cx, n: Npc, player: Player) -> Result<Option<Shop>> {
        let mut accessed_shop: Option<Shop> = None;
        let location: Option<Point> = player.get_location(cx)?;
        // Lumbridge
        if (((nn(&location)?.get_x(cx)? >= 132) && (nn(&location)?.get_x(cx)? <= 137))
            && (nn(&location)?.get_y(cx)? >= 639))
            && (nn(&location)?.get_y(cx)? <= 644)
        {
            accessed_shop = nn(&self.shops.get())?.get(3)?;
        } else {
            // Falador
            if (((nn(&location)?.get_x(cx)? >= 317) && (nn(&location)?.get_x(cx)? <= 322))
                && (nn(&location)?.get_y(cx)? >= 530))
                && (nn(&location)?.get_y(cx)? <= 536)
            {
                accessed_shop = nn(&self.shops.get())?.get(2)?;
            } else {
                // Varrock
                if (((nn(&location)?.get_x(cx)? >= 124) && (nn(&location)?.get_x(cx)? <= 129))
                    && (nn(&location)?.get_y(cx)? >= 513))
                    && (nn(&location)?.get_y(cx)? <= 518)
                {
                    accessed_shop = nn(&self.shops.get())?.get(1)?;
                } else {
                    // Unique shop keepers
                    for current_shop in nn(&self.shops.get())?.to_vec() {
                        if current_shop.is_some() {
                            for i in nn(&nn(&current_shop)?.owner_ids(cx)?)?.to_vec() {
                                if i == n.get_id(cx)? {
                                    accessed_shop = current_shop;
                                }
                            }
                        }
                    }
                }
            }
        }
        return Ok(accessed_shop);
    }
}
impl AbstractShop for GeneralStore {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        if self.shops.get().is_none() {
            self.shops.set(Some(Arr::filled(9, None)?));
            let to_index: i32 = if nn(&world)?.get_server(cx)?.get_config(cx)?.features_sleep(cx)? { 8 } else { 7 }; // do not stock sleeping bag if server does not feature sleep
            let gen_shop: Shop = Shop::new(
                cx,
                true,
                12400,
                130,
                40,
                3,
                &self.shop_items.get().copy_of_range_present(0, to_index)?.to_vec(),
            )?;
            nn(&self.shops.get())?.set(
                0,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(self.dwarven_shop.get()),
                    "Dwarven Mine",
                    &[NpcId::DWARVEN_SHOPKEEPER.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                1,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Varrock",
                    &[NpcId::SHOPKEEPER_VARROCK.id(), NpcId::SHOP_ASSISTANT_VARROCK.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                2,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Falador",
                    &[NpcId::SHOPKEEPER_FALADOR.id(), NpcId::SHOP_ASSISTANT_FALADOR.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                3,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Lumbridge",
                    &[NpcId::SHOPKEEPER_LUMBRIDGE.id(), NpcId::SHOP_ASSISTANT_LUMBRIDGE.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                4,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Rimmington",
                    &[NpcId::SHOPKEEPER_RIMMINGTON.id(), NpcId::SHOP_ASSISTANT_RIMMINGTON.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                5,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Karamja",
                    &[NpcId::SHOPKEEPER_KARAMJA.id(), NpcId::SHOP_ASSISTANT_KARAMJA.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                6,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Al_Kharid",
                    &[NpcId::SHOPKEEPER_ALKHARID.id(), NpcId::SHOP_ASSISTANT_ALKHARID.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                7,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Edgeville",
                    &[NpcId::SHOPKEEPER_EDGEVILLE.id(), NpcId::SHOP_ASSISTANT_EDGEVILLE.id()],
                )?),
            )?;
            nn(&self.shops.get())?.set(
                8,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "Lostcity",
                    &[NpcId::FAIRY_SHOPKEEPER.id(), NpcId::FAIRY_SHOP_ASSISTANT.id()],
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
impl OpNpcTrigger for GeneralStore {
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
impl TalkNpcTrigger for GeneralStore {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if player.get_config(cx)?.want_openpk_points(cx)? {
            return Ok(false);
        }
        for s in nn(&self.shops.get())?.to_vec() {
            if s.is_some() {
                for i in nn(&nn(&s)?.owner_ids(cx)?)?.to_vec() {
                    if i == n.get_id(cx)? {
                        return Ok(true);
                    }
                }
            }
        }
        return Ok(false);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let shop: Option<Shop> = self.get_shop_npc_player(cx, n, player)?;
            if shop.is_some() {
                npcsay(cx, Some(player), Some(n), &["Can I help you at all?"]).await?;
                let menu: i32 = multi(cx, player, Some(n), &["Yes please, what are you selling?", "No thanks"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Take a look"]).await?;
                    player.set_accessing_shop(cx, shop)?;
                    action_sender::show_shop(cx, Some(player), shop)?;
                }
            }
            Ok(())
        })
    }
}
