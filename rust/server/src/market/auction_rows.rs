//! `fastrsc.server.market.AuctionRows`: an operation's change to a player's containers made on copies of them, for
//! the character row its transaction writes before the engine changes the player: the same rules as `Items`' adds
//! and removal, with none of their effects. A world whose game thread waits for the store checks the engine's
//! result against it (`Market`).

use crate::model::player::item_list::ItemList;

/// A slot of a copied container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
    pub wielded: bool,
}

pub fn copy(items: &ItemList) -> Vec<Slot> {
    items.iter().map(|i| Slot { id: i.id(), amount: i.amount(), noted: i.noted(), wielded: i.wielded() }).collect()
}

/// `Items.inventoryAdd` where the item fits (Inventory.java:85-224): onto the first stack of the id and notedness
/// with room, when stackable or noted, else a new slot; a stack it overfills is filled and the rest opens a second.
pub fn inventory_add(inventory: &mut Vec<Slot>, stackable: bool, id: i32, amount: i32, noted: bool) {
    if amount <= 0 {
        return;
    }
    let stack = if stackable || noted {
        inventory.iter().position(|i| i.id == id && i.noted == noted && i.amount != i32::MAX)
    } else {
        None
    };
    match stack {
        None => inventory.push(Slot { id, amount, noted, wielded: false }),
        Some(s) if i32::MAX - inventory[s].amount >= amount => inventory[s].amount += amount,
        Some(s) => {
            let rest = amount - (i32::MAX - inventory[s].amount);
            inventory[s].amount = i32::MAX;
            inventory.push(Slot { id, amount: rest, noted, wielded: false });
        }
    }
}

/// `Items.bankAdd` (Bank.java:44-128): onto the first stack of the id with room, else a new slot while the bank has
/// one; a stack it overfills is filled and the rest opens a second whatever the bank's size. Whether it was added.
#[must_use]
pub fn bank_add(bank: &mut Vec<Slot>, max_bank_size: i32, id: i32, amount: i32) -> bool {
    if amount <= 0 {
        return false;
    }
    match bank.iter().position(|b| b.id == id && b.amount != i32::MAX) {
        None => {
            if bank.len() as i64 >= i64::from(max_bank_size) {
                return false;
            }
            bank.push(Slot { id, amount, noted: false, wielded: false });
        }
        Some(s) if i32::MAX - bank[s].amount >= amount => bank[s].amount += amount,
        Some(s) => {
            let rest = amount - (i32::MAX - bank[s].amount);
            bank[s].amount = i32::MAX;
            bank.push(Slot { id, amount: rest, noted: false, wielded: false });
        }
    }
    true
}

/// `Items.carriedRemove` of a stackable's unnoted `amount` from the inventory (CarriedItems.java:98-124,
/// Inventory.java:234-341): from the last slot of the id down through the earlier ones until it is met. Whether the
/// inventory held enough.
#[must_use]
pub fn remove_stackable(inventory: &mut Vec<Slot>, id: i32, amount: i32) -> bool {
    let mut held = 0i64;
    let mut last = None;
    for (i, it) in inventory.iter().enumerate() {
        if it.id == id && !it.noted {
            held += i64::from(it.amount);
            last = Some(i);
        }
    }
    let Some(last) = last else { return false };
    if held < i64::from(amount) {
        return false;
    }
    let mut left = amount;
    let mut i = last as isize;
    while i >= 0 && left > 0 {
        let at = inventory[i as usize];
        if at.id == id && !at.noted {
            if at.amount > left {
                inventory[i as usize].amount = at.amount - left;
                left = 0;
            } else {
                left -= at.amount;
                inventory.remove(i as usize);
            }
        }
        i -= 1;
    }
    true
}

/// Whether a player's container holds the same items in the same slots as a copy.
pub fn same(a: &ItemList, b: &[Slot]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.id() == y.id && x.amount() == y.amount && x.noted() == y.noted)
}
