//! `BanksGoldenTest`.

use std::sync::Arc;

use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::transports::banks;

use crate::real_defs;

#[test]
fn bank_tiles_are_exactly_the_validated_set() {
    let tiles: Vec<Point> = banks::all().iter().map(|b| b.tile).collect();
    let expected = [
        (89, 695),   // Al Kharid
        (151, 505),  // Varrock West
        (102, 513),  // Varrock East
        (332, 553),  // Falador West
        (283, 567),  // Falador East
        (219, 449),  // Edgeville
        (220, 635),  // Draynor
        (501, 450),  // Seers' Village
        (440, 492),  // Catherby
        (581, 574),  // East Ardougne North
        (552, 613),  // East Ardougne South
        (587, 754),  // Yanille
        (454, 3378), // Mage Arena
        (173, 3524), // Zanaris
        (714, 1453), // Tree Gnome Stronghold
        (715, 1401), // Grand Tree
        (402, 851),  // Shilo Village
        (514, 2423), // Legends' Guild, upstairs
        (59, 731),   // Shantay Pass bank chest
        (604, 505),  // Fishing Guild bank chest
        (345, 609),  // Crafting Guild bank chest
    ];
    assert_eq!(expected.len(), tiles.len(), "bank tile count");
    for (i, &(x, y)) in expected.iter().enumerate() {
        assert_eq!(Point::of(x, y), tiles[i], "bank tile #{i}");
    }
}

#[test]
fn each_world_has_the_banks_its_locs_have() {
    let coleslaw_only = [Point::of(604, 505), Point::of(345, 609)];
    let uranium = banks::tiles(real_defs::server_data());
    assert_eq!(banks::all().len() - coleslaw_only.len(), uranium.len(), "Uranium: every bank but the guild chests");
    for g in coleslaw_only {
        assert!(!uranium.contains(&g), "Uranium has no bank at {g}");
    }
    assert!(uranium.contains(&Point::of(332, 553)), "Uranium's Falador west bankers open it");
    let coleslaw = banks::tiles(real_defs::server_data_of(real_defs::COLESLAW));
    assert_eq!(banks::all().len(), coleslaw.len(), "Coleslaw: every bank, the guild chests too");
    assert!(
        Location::BankWoodcuttingGuild.exists_in(real_defs::server_data_of(real_defs::COLESLAW)),
        "Coleslaw has McGrubor's chest"
    );
    assert!(!coleslaw.contains(&Location::BankWoodcuttingGuild.point()), "but no stop is planned there");
    assert!(
        Arc::ptr_eq(&banks::on(real_defs::server_data()), &banks::on(real_defs::server_data())),
        "one list per world"
    );
}
