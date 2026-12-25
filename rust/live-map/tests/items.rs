//! live-map's items tests, translated: `PerHourTest`, `ItemTopicsTest`.

#[path = "common/real_defs.rs"]
mod real_defs;

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_account_data::eligibility::Holding;
use fastrsc_live_map::items::per_hour::shown;
use fastrsc_live_map::items::{ItemHolderDto, ItemHoldings, ItemTopics};
use fastrsc_live_map::stream::TopicHub;

#[test]
fn a_rate_keeps_the_digits_the_viewer_shows() {
    assert_eq!(12_000_000.0, shown(12_345_678.9));
    assert_eq!(1_700_000.0, shown(1_743_916.2));
    assert_eq!(-8_900_000.0, shown(-8_890_985.9));
    assert_eq!(123_000.0, shown(123_456.7));
    assert_eq!(1_200.0, shown(1_234.5));
    assert_eq!(17.0, shown(16.6));
}

#[test]
fn a_decaying_rate_stays_put_until_its_shown_digits_move() {
    assert_eq!(ItemHolderDto::new("a", 1, 0, false, 5_844_887.0), ItemHolderDto::new("a", 1, 0, false, 5_832_603.5));
}

const LOBSTER: i32 = 373;
const BONES: i32 = 20;

/// Alice is shown to everyone; Bob only to logged-in viewers; Carol holds no lobsters but is gaining them.
struct Holdings;

fn holding(user: &str, id: i32, inventory: i32, bank: i32) -> Holding {
    Holding::new(Some(user.into()), id, inventory, bank, false)
}

impl ItemHoldings for Holdings {
    fn by_item(&self) -> Vec<(i32, Vec<Holding>)> {
        vec![
            (LOBSTER, vec![holding("bob", LOBSTER, 0, 300), holding("alice", LOBSTER, 5, 20)]),
            (BONES, vec![holding("bob", BONES, 1, 0)]),
        ]
    }

    fn holders_of(&self, item_id: i32) -> Vec<Holding> {
        self.by_item().into_iter().find(|(id, _)| *id == item_id).map(|(_, h)| h).unwrap_or_default()
    }

    fn visible(&self, authed: bool, username: &str) -> bool {
        authed || username == "alice"
    }

    fn rates(&self) -> HashMap<i32, f64> {
        HashMap::from([(LOBSTER, 1000.0)])
    }

    fn rates_by_bot(&self) -> Vec<(String, HashMap<i32, f64>)> {
        vec![("alice".into(), HashMap::from([(LOBSTER, 100.0)])), ("carol".into(), HashMap::from([(LOBSTER, 900.0)]))]
    }
}

fn topics() -> Arc<ItemTopics> {
    ItemTopics::new(Some(Arc::new(Holdings)), real_defs::server_data(), &TopicHub::new())
}

#[test]
fn a_logged_in_viewer_sees_every_holder_and_every_bots_rate() {
    let owned = topics().owned(true);
    assert_eq!(vec![LOBSTER, BONES], owned.iter().map(|a| a.id).collect::<Vec<_>>(), "most held first");
    let lobsters = &owned[0];
    assert_eq!(325, lobsters.total);
    assert_eq!(5, lobsters.in_inventory);
    assert_eq!(1000.0, lobsters.per_hour);
    assert_eq!("Lobster", lobsters.name);
}

#[test]
fn an_anonymous_viewer_sees_only_the_bots_shown_to_it() {
    let owned = topics().owned(false);
    assert_eq!(vec![LOBSTER], owned.iter().map(|a| a.id).collect::<Vec<_>>());
    assert_eq!(25, owned[0].total);
    assert_eq!(100.0, owned[0].per_hour, "the rates of the bots it sees, not every bot's");
}

#[test]
fn an_items_holders_include_the_bots_gaining_it_that_hold_none_yet() {
    let authed = topics().item(LOBSTER, true);
    assert_eq!(vec!["bob", "alice", "carol"], authed.holders.iter().map(|h| h.username.as_str()).collect::<Vec<_>>());
    assert_eq!(900.0, authed.holders[2].per_hour);
    let anon = topics().item(LOBSTER, false);
    assert_eq!(vec!["alice"], anon.holders.iter().map(|h| h.username.as_str()).collect::<Vec<_>>());
}
