use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::AccountFacts;
use crate::container::{NoteForm, to_int};

/// What one account holds of one item: in its inventory, noted or not, and in its bank.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Holding {
    pub username: Option<String>,
    pub item_id: i32,
    pub inventory: i32,
    pub bank: i32,
    pub equipped: bool,
}

impl Holding {
    pub fn new(username: Option<String>, item_id: i32, inventory: i32, bank: i32, equipped: bool) -> Holding {
        Holding { username, item_id, inventory, bank, equipped }
    }

    /// `Holding.MOST_FIRST`: most held first, then by username, in Java's string order. A tie with no username
    /// panics, as the Java's comparator throws.
    pub fn most_first(a: &Holding, b: &Holding) -> Ordering {
        b.total().cmp(&a.total()).then_with(|| {
            let (Some(x), Some(y)) = (a.username.as_deref(), b.username.as_deref()) else {
                panic!("Holding.MOST_FIRST compares usernames, and a holding has none");
            };
            fastrsc_java::string::compare_to(x, y).cmp(&0)
        })
    }

    pub fn total(&self) -> i32 {
        self.inventory.wrapping_add(self.bank)
    }

    /// One row per item the account holds anywhere, by ascending item id.
    pub fn rows_of(s: &dyn AccountFacts) -> Vec<Holding> {
        let mut ids: BTreeSet<i32> = s.inventory().item_ids().clone();
        ids.extend(s.bank().item_ids().iter().copied());
        ids.into_iter().map(|id| Holding::of(s, id)).collect()
    }

    /// The account's holding of the item, zero where it has none.
    pub fn of(s: &dyn AccountFacts, item_id: i32) -> Holding {
        let inv = s.inventory().count_form(NoteForm::BOTH, item_id);
        let bank = s.bank().count(item_id);
        Holding::new(
            s.username().map(str::to_string),
            item_id,
            to_int(inv),
            to_int(bank),
            s.inventory().is_equipped(item_id),
        )
    }
}
