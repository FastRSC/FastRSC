//! `WorldFullTest`, translated: a world is full ([`worlds_endpoint::full`]) at its realm's capacity
//! ([`WorldCapacity`]), counting every player the feed sends, hidden staff too, as the login's `max_players` test
//! counts the world list.

use std::collections::HashMap;

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::{Node, Value};
use fastrsc_map::row::COLUMNS;
use fastrsc_map::view_scope::ViewScope;
use fastrsc_realm_http::world_capacity::WorldCapacity;
use fastrsc_realm_http::worlds_endpoint;

#[test]
fn a_world_is_full_at_its_capacity_counting_hidden_staff() {
    let mut w = FeedWorld::new(1);
    let columns = Value::Array(COLUMNS.iter().map(|c| Value::str(*c)).collect()).to_json();
    let hello = format!(
        "{{\"e\":\"hello\",\"d\":{{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":{columns}}}}}"
    );
    w.apply_json(&Node::parse(&hello).expect("JSON"), 0).expect("the hello");
    let tick = "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":[\
                [1,0,200,650,\"A\",2,null,10,10,3,\"l\",null,null,null,null,null,null,null,null,10],\
                [2,0,201,650,\"B\",2,null,10,10,3,\"l\",null,null,null,null,null,null,null,4,1]]}}}";
    w.apply_json(&Node::parse(tick).expect("JSON"), 640).expect("the tick");
    let listing = ViewScope::Public.listing(&w).expect("the public's listing");
    let players = listing.get("players").expect("a count");
    assert_eq!(&Value::Int(1), players, "the public's count");
    assert!(worlds_endpoint::full(&w, 2), "the hidden staff member fills the second place");
    assert!(!worlds_endpoint::full(&w, 3));
}

#[test]
fn the_capacity_is_the_confs_max_players_at_most_the_world_lists_slots() {
    let c = WorldCapacity { max_players: HashMap::from([("small".to_string(), 50), ("big".to_string(), 5000)]) };
    assert_eq!(50, c.full_at("small"));
    assert_eq!(2000, c.full_at("big"), "the world list's slots");
    assert_eq!(2000, c.full_at("unnamed"));
    assert_eq!(2000, WorldCapacity::slots_only().full_at("small"), "the map without the website");
}
