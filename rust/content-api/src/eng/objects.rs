//! The objects content makes or is handed that the engine has no object for, as the world's heap holds them
//! ([`super::handles::Heap`]).

// What the facade's bodies not yet written name is kept with what those written do.
#![allow(dead_code)]

use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::fault::Result;
use fastrsc_server::model::player::ItemRef;
use std::cell::Cell;
use std::rc::Rc;

/// Upstream's `Item` as the facade has it (model/container/Item.java): a view over an engine item, or one content
/// made, not yet in a container.
pub(crate) struct ItemObj {
    pub item: ItemRef,
    /// A container's item, which the world's ids name; false for one content made.
    pub assigned: bool,
    /// For an item naming a slot's item with an amount of its own (CarriedItems.java:98-124).
    pub amount: Option<i32>,
}

/// `Item.of(world, item)`: the view of a container's item.
pub(crate) fn item_of(cx: &Cx, item: &ItemRef) -> Item {
    cx.content().heap.alloc(ItemObj { item: item.clone(), assigned: true, amount: None })
}

/// `new Item(id, amount, noted)`: an item content made.
pub(crate) fn item_made(cx: &Cx, id: i32, amount: i32, noted: bool) -> Item {
    let item = fastrsc_server::model::player::Item::new(id, amount, noted, false);
    cx.content().heap.alloc(ItemObj { item, assigned: false, amount: None })
}

pub(crate) fn item(cx: &Cx, item: Item) -> Result<Rc<ItemObj>> {
    cx.content().heap.get::<ItemObj>(item.0)
}

/// `EquipRequest` (model/struct/EquipRequest.java) and `UnequipRequest`, whose fields a wear or a removal reads.
pub(crate) struct WearRequest {
    pub player: Option<Player>,
    pub item: Option<Item>,
    pub sound: Cell<bool>,
    /// `RequestType`'s ordinal, of the request's own enum.
    pub request_type: i32,
    pub inventory_slot: i32,
    /// The bank slot of a wear; the equipment slot of a removal, below 0 for none.
    pub other_slot: i32,
}

/// `Shop` as the facade has it: the engine's shop, which the world's list takes as its plugin registers it
/// (PluginHandler.java:107-114).
pub(crate) struct ShopObj {
    /// The engine's shop, until it is registered.
    pub pending: std::cell::RefCell<Option<fastrsc_server::model::shop::Shop>>,
    /// Its place in the world's list, once registered.
    pub at: Cell<Option<usize>>,
}

pub(crate) fn shop(cx: &Cx, shop: crate::api::model::shop::Shop) -> Result<Rc<ShopObj>> {
    cx.content().heap.get::<ShopObj>(shop.0)
}

impl ShopObj {
    /// The shop's place in the world's list. The engine's shop screen and its viewers go by that place, so a shop
    /// no plugin registered cannot be shown.
    pub(crate) fn registered(&self) -> Result<usize> {
        self.at.get().ok_or_else(|| crate::fault::Fault::not_built("a shop no plugin registered, shown to a player"))
    }
}

/// A `Query` of the game log (database/impl/mysql/queries/Query.java): its row, stamped as the query is made
/// (Query.java:13-15), which the game logger's `addQuery` hands the store.
pub(crate) struct LogQuery {
    pub row: fastrsc_server::persist::game_log_row::GameLogRow,
}

/// A `Snapshot` (model/snapshot/Snapshot.java): its owner, and the message of one that is a `Chatlog`.
pub(crate) struct SnapshotObj {
    pub owner: String,
    pub message: Option<String>,
}
