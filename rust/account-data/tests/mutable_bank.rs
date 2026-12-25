//! `MutableBankTest`.

use fastrsc_account_data::container::{BankSlot, MutableBank};
use fastrsc_game_data::data::item_id;

const COINS: i32 = item_id::COINS;
const LOGS: i32 = item_id::LOGS;
const FEATHER: i32 = item_id::FEATHER;

#[test]
fn a_full_bank_refuses_a_new_stack_but_stacks_onto_an_old_one() {
    let mut bank = MutableBank::new();
    bank.set_capacity(2);
    bank.set_all(&[BankSlot::new(0, COINS, 100), BankSlot::new(1, LOGS, 20)]);

    bank.added(FEATHER, 30);
    bank.added(LOGS, 5);

    assert_eq!(vec![BankSlot::new(0, COINS, 100), BankSlot::new(1, LOGS, 25)], bank.snapshot().slots());
}

#[test]
fn a_full_bank_still_takes_an_overflow_stack() {
    let mut bank = MutableBank::new();
    bank.set_capacity(1);
    bank.set_all(&[BankSlot::new(0, LOGS, i32::MAX - 10)]);

    bank.added(LOGS, 25);

    assert_eq!(vec![BankSlot::new(0, LOGS, i32::MAX), BankSlot::new(1, LOGS, 15)], bank.snapshot().slots());
}
