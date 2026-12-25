//! The empty [`Inventory`], one keeping worn items on the pack and one taking them off it, and the empty [`Bank`].

use std::sync::{Arc, LazyLock};

use super::{Bank, Inventory, MutableBank, MutableInventory};

pub(crate) static INVENTORY: LazyLock<Arc<dyn Inventory>> = LazyLock::new(|| MutableInventory::new().snapshot());
pub(crate) static INVENTORY_WORN_OFF_PACK: LazyLock<Arc<dyn Inventory>> =
    LazyLock::new(|| MutableInventory::with_worn_off_pack(true).snapshot());
pub(crate) static BANK: LazyLock<Arc<dyn Bank>> = LazyLock::new(|| MutableBank::new().snapshot());
