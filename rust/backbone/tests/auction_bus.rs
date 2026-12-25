//! `AuctionStoreTest.the_rows_go_on_the_bus_with_the_transaction`: an auction house operation's rows go to every
//! world of the realm, and a sale's lines to its seller's, on the bus in the database with the operation's
//! transaction, a deliberate deviation (design §2, D-auction-shared).

mod common;
mod fixtures;

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::market::auction_store::{AuctionStore, Op};
use fastrsc_server::persist::character_store::{CharacterStore, ToSave};
use fastrsc_server::persist::{NewCharacter, RowRef};
use std::sync::Arc;

const LEVELS: [i32; 18] = [1, 1, 1, 10, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
const XP: [i32; 18] = [0, 0, 0, 4616, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const PICKAXE: i32 = 156;

fn defaults() -> RealmDefaults {
    RealmDefaults { x: 216, y: 744, level: LEVELS.to_vec(), xp: XP.to_vec() }
}

/// `name`'s character made and held by `store`'s world.
fn held(store: &PgCharacterStore, name: &str) -> RowRef {
    store
        .create(NewCharacter {
            username: name.to_string(),
            password: "pass".to_string(),
            creation_ip: "10.0.0.1".to_string(),
            last_ip: "10.0.0.1".to_string(),
            group_id: 0,
            x: 216,
            y: 744,
            created_at: 1_700_000_000,
            last_login: 0,
            level: LEVELS.to_vec(),
            xp: XP.to_vec(),
        })
        .join()
        .expect("the character is made");
    let read = store.load_for_login(name, None).join().expect("the login reads").expect("a character");
    store.claim(&read.row, false).join().expect("the claim answers").expect("the character is held")
}

#[test]
fn the_rows_go_on_the_bus_with_the_transaction() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let deployment = fixtures::pg(fresh.open("auction bus test"), Mode::Stepped);
    let one = deployment.register(1, "One", fixtures::KIMCHI, false).expect("world 1 registers");
    let two = deployment.register(2, "Two", fixtures::KIMCHI, false).expect("world 2 registers");
    for node in [&one, &two] {
        node.set_log(Arc::new(|_| {}));
    }
    let a = PgCharacterStore::new(one, Some(defaults()), 2).expect("world 1's store");
    let b = PgCharacterStore::new(two, Some(defaults()), 2).expect("world 2's store");
    let seller = held(&a, "Seller");
    let buyer = held(&b, "Buyer");
    let sell = Op::Sell {
        key: 1,
        item_id: PICKAXE,
        amount: 1,
        price: 10,
        seller: seller.id as i32,
        seller_name: "Seller".to_string(),
        time: 1_700_000_100,
    };
    let sold = a.auction(sell, vec![ToSave::of(seller, false, false)]).expect("the sale is asked for");
    let Ok(listed) = sold.answer.join().expect("the store answers") else { panic!("the listing is made") };
    let id = listed.auctions[0].id;
    let buy = Op::Buy {
        key: 2,
        auction: id,
        buyer: buyer.id as i32,
        buyer_name: "Buyer".to_string(),
        amount: 1,
        price: 10,
        now_sec: 1_700_000_200,
        item_name: "Pickaxe".to_string(),
    };
    let bought = b.auction(buy, vec![ToSave::of(buyer, false, false)]).expect("the purchase is asked for");
    assert!(bought.answer.join().expect("the store answers").is_ok(), "the purchase is made");
    let kind = fastrsc_backbone::social::wire::AUCTION;
    assert_eq!(
        fresh.one(&format!("SELECT count(*) FROM bus_messages WHERE kind = {kind} AND to_world = -1")),
        2,
        "the listing's rows and the sale's"
    );
    assert_eq!(
        fresh
            .one(&format!("SELECT count(*) FROM bus_messages WHERE kind = {kind} AND to_world = 0 AND from_world = 2")),
        1,
        "the sale's lines"
    );
}
