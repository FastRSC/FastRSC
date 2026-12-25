//! `InventoryWornOffPackTest`.

use fastrsc_account_data::container::inventory;

#[test]
fn an_empty_pack_keeps_whether_worn_items_leave_it() {
    assert!(inventory::of_worn_off_pack(&[], true).worn_off_pack());
    assert!(!inventory::of_worn_off_pack(&[], false).worn_off_pack());
}
