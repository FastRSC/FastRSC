// Translated from fastrsc/content/plugins/custom/npcs/PointsStore.java by tools/content-tools (RustPort); not edited by hand.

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
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PointsStore {
    me: Weak<PointsStore>,
    pub open_pk_shop_items: Field<Arr<Item>>,
    pub shops: Field<Option<Arr<Option<Shop>>>>,
}
impl PointsStore {
    pub fn new(cx: &Cx) -> Result<Rc<PointsStore>> {
        #[allow(unused_mut)]
        let mut this_open_pk_shop_items: Arr<Item> = arr![
            Item::new_i32_i32(cx, ItemId::KLANKS_GAUNTLETS.id(), 1000)?,
            Item::new_i32_i32(cx, ItemId::LOBSTER.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::SHARK.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::RUBY_AMULET_OF_STRENGTH.id(), 1000)?,
            Item::new_i32_i32(cx, ItemId::DIAMOND_AMULET_OF_POWER.id(), 1000)?,
            Item::new_i32_i32(cx, ItemId::FULL_SUPER_ATTACK_POTION.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::FULL_SUPER_STRENGTH_POTION.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::FULL_SUPER_DEFENSE_POTION.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::FULL_RESTORE_PRAYER_POTION.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::FULL_RANGING_POTION.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::FULL_CURE_POISON_POTION.id(), 50000)?,
            Item::new_i32_i32(cx, ItemId::ANTI_DRAGON_BREATH_SHIELD.id(), 500)?,
        ];
        #[allow(unused_mut)]
        let mut this_shops: Option<Arr<Option<Shop>>> = None;
        Ok(Rc::new_cyclic(|me| PointsStore {
            me: me.clone(),
            open_pk_shop_items: Field::new(this_open_pk_shop_items),
            shops: Field::new(this_shops),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PointsStore> {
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
            accessed_shop = nn(&self.shops.get())?.get(0)?;
        } else {
            // Falador
            if (((nn(&location)?.get_x(cx)? >= 317) && (nn(&location)?.get_x(cx)? <= 322))
                && (nn(&location)?.get_y(cx)? >= 530))
                && (nn(&location)?.get_y(cx)? <= 536)
            {
                accessed_shop = nn(&self.shops.get())?.get(0)?;
            } else {
                // Varrock
                if (((nn(&location)?.get_x(cx)? >= 124) && (nn(&location)?.get_x(cx)? <= 129))
                    && (nn(&location)?.get_y(cx)? >= 513))
                    && (nn(&location)?.get_y(cx)? <= 518)
                {
                    accessed_shop = nn(&self.shops.get())?.get(0)?;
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
impl AbstractShop for PointsStore {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        if self.shops.get().is_none() {
            self.shops.set(Some(Arr::filled(1, None)?));
            let gen_shop: Shop = Shop::new(
                cx,
                false,
                500,
                130,
                40,
                3,
                &self.open_pk_shop_items.get().copy_of_range_present(0, self.open_pk_shop_items.get().len())?.to_vec(),
            )?;
            nn(&self.shops.get())?.set(
                0,
                Some(Shop::new_shop_str_i32s(
                    cx,
                    Some(gen_shop),
                    "General Store",
                    &[
                        NpcId::SHOPKEEPER_EDGEVILLE.id(),
                        NpcId::SHOP_ASSISTANT_EDGEVILLE.id(),
                        NpcId::SHOPKEEPER_LUMBRIDGE.id(),
                        NpcId::SHOP_ASSISTANT_LUMBRIDGE.id(),
                        NpcId::SHOPKEEPER_VARROCK.id(),
                        NpcId::SHOP_ASSISTANT_VARROCK.id(),
                    ],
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
impl OpNpcTrigger for PointsStore {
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
            if player.get_config(cx)?.want_openpk_points(cx)? {
                player.set_accessing_shop(cx, shop)?;
                action_sender::show_shop(cx, Some(player), shop)?;
            }
            Ok(())
        })
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for PointsStore {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if !player.get_config(cx)?.want_openpk_points(cx)? {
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
            if player.get_config(cx)?.want_openpk_points(cx)? {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some("Would you like to sell your points for Gp?".to_string()),
                        Some(format!("1 Gp costs {} Points.", player.get_config(cx)?.openpk_points_to_gp_ratio(cx)?)),
                    ],
                )
                .await?;
                let option: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Yes please", "No thanks", "I would like to see your items for sale"],
                )
                .await?;
                if option == 0 {
                    say(cx, Some(player), Some(n), &["Yes Please"]).await?;
                    action_sender::show_points_to_gp(cx, player)?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["No thanks"]).await?;
                } else if option == 2 {
                    player.set_accessing_shop(cx, shop)?;
                    action_sender::show_shop(cx, Some(player), shop)?;
                }
            }
            Ok(())
        })
    }
}
