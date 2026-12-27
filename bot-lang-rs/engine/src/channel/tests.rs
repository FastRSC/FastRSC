//! A seat's client view kept from its VIEW records as the custom client keeps its lists; and the seats' records split
//! from them, the vectors' among them.

use super::*;
use fastrsc_engine_link::Out;
use fastrsc_engine_link::view::{
    AddedNpc, AddedPlayer, GroundItem, NpcUpdate, Npcs, Object as Placed, PlayerUpdate, Players,
};

fn bytes(views: &[View]) -> Vec<u8> {
    let mut o = Out::default();
    for v in views {
        v.write(&mut o);
    }
    o.0
}

fn look(name: &str, skulled: bool) -> Appearance {
    Appearance {
        name: name.into(),
        worn: vec![1, 2],
        hair: 0,
        top: 0,
        trousers: 0,
        skin: 0,
        combat_level: 12,
        skulled,
        clan_tag: None,
        invisible: false,
        invulnerable: false,
        group: 10,
        crown: 0,
    }
}

fn players(x: u16, y: u16, known: Vec<Known>, added: Vec<AddedPlayer>) -> View {
    View::Players(Players { x, y, sprite: 2, known, added })
}

#[test]
fn a_step_of_each_sprite_is_the_clients() {
    let steps: Vec<(u16, u16)> = (0..8).map(|s| stepped(10, 10, s)).collect();
    assert_eq!(steps, vec![(10, 9), (11, 9), (11, 10), (11, 11), (10, 11), (9, 11), (9, 10), (9, 9)]);
}

#[test]
fn the_lists_are_kept_as_the_client_keeps_them() {
    let mut v = ClientView::default();
    let first = [
        players(
            100,
            200,
            vec![],
            vec![
                AddedPlayer { index: 7, dx: 1, dy: -2, sprite: 4 },
                AddedPlayer { index: 9, dx: -3, dy: 0, sprite: 0 },
            ],
        ),
        View::Npcs(Npcs { known: vec![], added: vec![AddedNpc { index: 3, dx: 2, dy: 2, sprite: 0, id: 11 }] }),
        View::PlayerUpdates {
            count: 1,
            updates: vec![PlayerUpdate { index: 7, shown: PlayerShown::Appearance(Box::new(look("Bob", true))) }],
        },
        View::Scenery(vec![
            Placed { id: Some(5), dx: 1, dy: 1, direction: 2 },
            Placed { id: None, dx: 2, dy: 1, direction: 0 },
        ]),
        View::Boundaries(vec![Placed { id: Some(8), dx: 0, dy: 3, direction: 1 }]),
        View::Items(vec![
            GroundItem { op: ItemOp::Added, id: 10, dx: 0, dy: 0, noted: false },
            GroundItem { op: ItemOp::Added, id: 10, dx: 0, dy: 0, noted: false },
            GroundItem { op: ItemOp::Added, id: 20, dx: 5, dy: 0, noted: false },
        ]),
    ];
    v.apply(100, 200, &first).unwrap();
    assert_eq!(v.players.iter().map(|p| (p.index, p.x, p.y)).collect::<Vec<_>>(), vec![(7, 101, 198), (9, 97, 200)]);
    assert_eq!(v.npcs, vec![Held { index: 3, id: 11, x: 102, y: 202, sprite: 0 }]);
    assert_eq!(v.looked, vec![7]);
    assert_eq!(v.looks[&7].name, "Bob");
    assert_eq!(
        v.scenery,
        vec![Object { x: 101, y: 201, id: Some(5), dir: 2 }, Object { x: 102, y: 201, id: None, dir: 0 }]
    );
    assert_eq!(v.items, vec![(100, 200, 10), (100, 200, 10), (105, 200, 20)]);

    // Bob steps north-east and goes; the other turns; the NPC steps south; a scenery replaced, an item taken.
    let second = [
        players(100, 200, vec![Known::Moved(1), Known::Turned(9)], vec![]),
        View::Npcs(Npcs { known: vec![Known::Moved(4)], added: vec![] }),
        View::NpcUpdates {
            count: 1,
            updates: vec![NpcUpdate { index: 3, shown: NpcShown::Damage(Damage { damage: 1, hits: 4, max: 5 }) }],
        },
        View::Scenery(vec![Placed { id: Some(6), dx: 1, dy: 1, direction: 0 }]),
        View::Items(vec![GroundItem { op: ItemOp::Removed, id: 10, dx: 0, dy: 0, noted: false }]),
    ];
    v.apply(100, 200, &second).unwrap();
    assert_eq!(
        v.players,
        vec![Held { index: 7, id: 0, x: 102, y: 197, sprite: 1 }, Held { index: 9, id: 0, x: 97, y: 200, sprite: 9 }]
    );
    assert!(v.looked.is_empty(), "the updates of one tick");
    assert_eq!((v.npcs[0].x, v.npcs[0].y), (102, 203));
    assert_eq!(v.npc_hits, vec![(3, Damage { damage: 1, hits: 4, max: 5 })]);
    assert_eq!(v.scenery[1], Object { x: 101, y: 201, id: Some(6), dir: 0 }, "the tile's object replaced, last");
    assert_eq!(v.items, vec![(100, 200, 10), (105, 200, 20)], "one of the two taken");

    let third = [
        players(100, 200, vec![Known::Removed, Known::Kept], vec![]),
        View::Items(vec![GroundItem { op: ItemOp::OutOfRange, id: 0, dx: 0, dy: 0, noted: false }]),
        View::Clears(vec![fastrsc_engine_link::view::Clear { dx: 0, dy: 3 }]),
    ];
    v.apply(100, 200, &third).unwrap();
    assert_eq!(v.players.iter().map(|p| p.index).collect::<Vec<_>>(), vec![9]);
    assert!(!v.looks.contains_key(&7), "a look goes with its player");
    assert_eq!(v.items, vec![(105, 200, 20)], "the region of (100, 200) out of range: (105, 200) is in the next");
    assert!(v.walls.is_empty(), "the region of (100, 203) forgotten");
}

#[test]
fn a_list_that_is_not_the_mobs_held_is_malformed() {
    let mut v = ClientView::default();
    let e = v.apply(1, 1, &[players(1, 1, vec![Known::Kept], vec![])]).unwrap_err();
    assert!(e.0.contains("1 known, its client holding 0"), "{}", e.0);
}

#[test]
fn a_seats_view_records_are_taken_from_its_records_and_the_rest_kept() {
    let v = [View::Npcs(Npcs { known: vec![], added: vec![] })];
    let mut records = bytes(&v);
    let other = [0u8, 4, 1, 9];
    records.extend_from_slice(&other);
    records.extend(bytes(&v));
    let (views, rest) = split(&records).unwrap();
    assert_eq!(views.len(), 2);
    assert_eq!(rest, other);
    assert!(split(&[0, 2, 1]).is_err(), "a record shorter than its head");
    assert!(split(&[0, 9, 1, 0]).is_err(), "a record past the records' end");
}

#[test]
fn the_vectors_view_records_read_into_a_view() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rust/server/tests/vectors/hosted-family.txt");
    let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let line = all.lines().find_map(|l| l.strip_prefix("view-records\t")).expect("the view-records vector");
    let records: Vec<u8> =
        (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).unwrap()).collect();
    let (views, rest) = split(&records).unwrap();
    assert!(rest.is_empty());
    // A view holding as many mobs as the lists know.
    let mut v = ClientView::default();
    let dummy = |index| Held { index, id: 1, x: 120, y: 648, sprite: 0 };
    for view in &views {
        match view {
            View::Players(p) => v.players = (0..p.known.len() as u16).map(dummy).collect(),
            View::Npcs(n) => v.npcs = (0..n.known.len() as u16).map(dummy).collect(),
            _ => {}
        }
    }
    v.apply(120, 648, &views).unwrap();
    assert!(!v.scenery.is_empty() || !v.players.is_empty() || !v.npcs.is_empty(), "{v:?}");
}
