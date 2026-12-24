//! `Shop` (model/Shop.java of the content API) as plugins make them when they are loaded: a view over the engine's
//! shop, which holds the stock, the rates and the players looking, and which the engine's trade packets and restock
//! event act on.

use crate::api::model::container::item::Item;
use crate::api::model::shop::Shop;
use crate::cx::Cx;
use crate::eng::api::model::shop_cycles;
use crate::eng::objects::{self, ShopObj};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::Arr;
use fastrsc_server::model::shop::{Shop as EngineShop, Stock};
use std::cell::{Cell, RefCell};

/// `Shop(general, respawnRate, buyModifier, sellModifier, priceModifier, items...)` (Shop.java:25-35): the stock as
/// it stands starts as copies of the base items.
pub fn shop_new(
    cx: &Cx,
    general: bool,
    respawn_rate: i32,
    buy_modifier: i32,
    sell_modifier: i32,
    price_modifier: i32,
    items: &[Item],
) -> Result<Shop> {
    let mut stock = Vec::with_capacity(items.len());
    for item in items {
        let o = objects::item(cx, *item)?;
        stock.push(Stock::new(o.item.id(), o.amount.unwrap_or_else(|| o.item.amount())));
    }
    let ids: Vec<i32> = stock.iter().map(|s| s.id).collect();
    let amounts: Vec<i32> = stock.iter().map(|s| s.amount).collect();
    let mut shop = EngineShop::new(general, respawn_rate, buy_modifier, sell_modifier, price_modifier, stock);
    // A deliberate deviation (design §2, U243): an authentic shop restocks on Jagex's cycle, each item on its period.
    if let Some(cycles) =
        shop_cycles::of(general, respawn_rate, buy_modifier, sell_modifier, price_modifier, &ids, &amounts)
    {
        shop.set_on_cycle(&cycles)?;
    }
    Ok(cx.content().heap.alloc(ShopObj { pending: RefCell::new(Some(shop)), at: Cell::new(None) }))
}

/// `Shop(oldShop, name, ids...)` (Shop.java:37-50): another area's shop with this one's base stock and rates.
pub fn shop_new_shop_str_i32s(cx: &Cx, old_shop: Option<Shop>, name: &str, ids: &[i32]) -> Result<Shop> {
    let old = objects::shop(cx, old_shop.ok_or_else(Fault::null)?)?;
    let shop = old.read(cx, |old| EngineShop::of(old, name, ids.to_vec()));
    Ok(cx.content().heap.alloc(ShopObj { pending: RefCell::new(Some(shop)), at: Cell::new(None) }))
}

pub fn shop_owner_ids(cx: &Cx, this: Shop) -> Result<Option<Arr<i32>>> {
    let shop = objects::shop(cx, this)?;
    Ok(shop.read(cx, |s| s.owner_ids.clone()).map(Arr::from_vec))
}

impl ShopObj {
    /// The engine's shop, in the world's list once registered.
    pub(crate) fn read<R>(&self, cx: &Cx, f: impl FnOnce(&EngineShop) -> R) -> R {
        match self.at.get() {
            Some(at) => world(cx, |w| f(&w.shops[at])),
            None => f(self.pending.borrow().as_ref().expect("a shop is pending until it is registered")),
        }
    }
}
