//! The VIEW records of `hosted-family.txt` read as values, field by field against what `HostedView` and `hosted_view`
//! were given for them, and written back to their bytes; records of every kind written and read back; and every cut and
//! every changed byte of them read without a panic.

use super::*;

/// `name`'s bytes in `rust/server/tests/vectors/hosted-family.txt`.
fn vector(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/hosted-family.txt");
    let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let line = all
        .lines()
        .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix('\t')))
        .unwrap_or_else(|| panic!("no vector {name}"));
    (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).expect("hex")).collect()
}

/// Each record of `b`, framed, by the framing alone.
fn split(b: &[u8]) -> Vec<&[u8]> {
    let mut v = Vec::new();
    let mut at = 0;
    while at < b.len() {
        let size = usize::from(u16::from_be_bytes([b[at], b[at + 1]]));
        v.push(&b[at..at + size]);
        at += size;
    }
    v
}

fn bytes(views: &[View]) -> Vec<u8> {
    let mut o = Out::default();
    for v in views {
        v.write(&mut o);
    }
    o.0
}

fn appearance() -> PlayerUpdate {
    PlayerUpdate {
        index: 9,
        shown: PlayerShown::Appearance(Box::new(Appearance {
            name: "Bob".into(),
            worn: vec![1, 2],
            hair: 1,
            top: 2,
            trousers: 3,
            skin: 4,
            combat_level: 30,
            skulled: false,
            clan_tag: Some("TAG".into()),
            invisible: false,
            invulnerable: false,
            group: 0,
            crown: 5,
        })),
    }
}

/// Those after the player updates, the same in both vectors.
fn rest() -> Vec<View> {
    vec![
        View::NpcUpdates {
            count: 2,
            updates: vec![
                NpcUpdate { index: 9, shown: NpcShown::Chat { to: None, text: "Moo".into() } },
                NpcUpdate { index: 9, shown: NpcShown::Damage(Damage { damage: 3, hits: 7, max: 10 }) },
            ],
        },
        View::Scenery(vec![Object { id: Some(1), dx: 2, dy: -2, direction: 0 }]),
        View::Items(vec![
            GroundItem { op: ItemOp::Added, id: 10, dx: 1, dy: 2, noted: false },
            GroundItem { op: ItemOp::Removed, id: 11, dx: 3, dy: 4, noted: true },
            GroundItem { op: ItemOp::OutOfRange, id: 0, dx: 5, dy: 6, noted: false },
        ]),
        View::Clears(vec![Clear { dx: -8, dy: 16 }]),
    ]
}

fn npcs() -> View {
    View::Npcs(Npcs {
        known: vec![Known::Turned(6)],
        added: vec![AddedNpc { index: 9, dx: 5, dy: -1, sprite: 4, id: 123 }],
    })
}

#[test]
fn the_view_records_are_read_as_hosted_view_was_given_them() {
    let mut want = vec![
        View::Players(Players {
            x: 120,
            y: 648,
            sprite: 2,
            known: vec![Known::Kept, Known::Moved(5), Known::Removed],
            added: vec![AddedPlayer { index: 7, dx: -3, dy: 4, sprite: 1 }],
        }),
        npcs(),
        View::PlayerUpdates {
            count: 3,
            updates: vec![
                PlayerUpdate { index: 9, shown: PlayerShown::Bubble(12) },
                PlayerUpdate { index: 1, shown: PlayerShown::Chat { crown: 0, text: "hi".into() } },
                appearance(),
            ],
        },
    ];
    want.extend(rest());
    assert_eq!(views(&vector("view-records")).unwrap(), want);
}

#[test]
fn with_no_players_interest_there_is_no_players_list_and_the_bots_own_updates_alone() {
    let mut want = vec![
        npcs(),
        View::PlayerUpdates {
            count: 2,
            updates: vec![PlayerUpdate { index: 9, shown: PlayerShown::Bubble(12) }, appearance()],
        },
    ];
    want.extend(rest());
    assert_eq!(views(&vector("view-records-no-players")).unwrap(), want);
}

#[test]
fn a_seats_records_give_their_view_records_and_pass_the_others_by() {
    let seat = vector("seat-view");
    // u32 length, u8 SEAT, u32 tick, u8 flags, u16 index, x and y.
    let records = &seat[16..];
    assert_eq!(views(records).unwrap(), views(&vector("view-records")).unwrap());
    let mut mixed = vec![0, 4, 1, 0xAB];
    mixed.extend_from_slice(records);
    mixed.extend_from_slice(&[0, 3, 92, 0, 5, 83, 1, 2]);
    assert_eq!(views(&mixed).unwrap(), views(records).unwrap());
    assert!(views(&[0, 2, 1]).is_err(), "a record smaller than its own framing");
}

/// A record of every kind and every update type, and the cases the vectors lack: a removed boundary, no clan tag, flags
/// set, an NPC speaking to a player.
fn every_kind() -> Vec<View> {
    vec![
        View::Players(Players {
            x: 2047,
            y: 8191,
            sprite: 15,
            known: vec![Known::Turned(11), Known::Moved(7)],
            added: vec![
                AddedPlayer { index: 2047, dx: -32, dy: 31, sprite: 15 },
                AddedPlayer { index: 0, dx: 0, dy: 0, sprite: 0 },
            ],
        }),
        View::Npcs(Npcs { known: vec![], added: vec![AddedNpc { index: 4095, dx: 31, dy: -32, sprite: 8, id: 1023 }] }),
        View::PlayerUpdates {
            count: 9,
            updates: vec![
                PlayerUpdate { index: 3, shown: PlayerShown::QuestChat("Hello there".into()) },
                PlayerUpdate {
                    index: 4,
                    shown: PlayerShown::MutedChat { crown: -1, muted: true, tutorial: false, text: String::new() },
                },
                PlayerUpdate { index: 5, shown: PlayerShown::Damage(Damage { damage: 12, hits: 0, max: 99 }) },
                PlayerUpdate {
                    index: 6,
                    shown: PlayerShown::ProjectileAtNpc(Projectile { projectile: 1, victim: 40 }),
                },
                PlayerUpdate {
                    index: 7,
                    shown: PlayerShown::ProjectileAtPlayer(Projectile { projectile: 2, victim: 8 }),
                },
                PlayerUpdate { index: 8, shown: PlayerShown::PartyHits { hits: 50, max: 60 } },
                PlayerUpdate {
                    index: 9,
                    shown: PlayerShown::Appearance(Box::new(Appearance {
                        name: "Zoë".into(),
                        worn: vec![],
                        hair: 0,
                        top: 0,
                        trousers: 0,
                        skin: 0,
                        combat_level: 3,
                        skulled: true,
                        clan_tag: None,
                        invisible: true,
                        invulnerable: true,
                        group: 10,
                        crown: i32::MIN,
                    })),
                },
                PlayerUpdate { index: 1, shown: PlayerShown::Chat { crown: 3, text: "a\u{FFFD}".into() } },
                PlayerUpdate { index: 1, shown: PlayerShown::Bubble(0xFFFF) },
            ],
        },
        View::NpcUpdates {
            count: 3,
            updates: vec![
                NpcUpdate { index: 2, shown: NpcShown::Chat { to: Some(17), text: "Halt!".into() } },
                NpcUpdate { index: 2, shown: NpcShown::ProjectileAtNpc(Projectile { projectile: 3, victim: 4 }) },
                NpcUpdate { index: 2, shown: NpcShown::ProjectileAtPlayer(Projectile { projectile: 5, victim: 6 }) },
            ],
        },
        View::Scenery(vec![]),
        View::Boundaries(vec![
            Object { id: Some(5), dx: -1, dy: 1, direction: 1 },
            Object { id: None, dx: 127, dy: -128, direction: 255 },
        ]),
        View::Items(vec![GroundItem { op: ItemOp::Added, id: 0x7FFF, dx: 0, dy: 0, noted: true }]),
        View::Clears(vec![Clear { dx: i16::MIN, dy: i16::MAX }, Clear { dx: 0, dy: -1 }]),
    ]
}

#[test]
fn every_vector_record_is_written_back_to_its_bytes() {
    for name in ["view-records", "view-records-no-players"] {
        let b = vector(name);
        for r in split(&b) {
            let v = View::read(r[2], &r[3..]).unwrap();
            assert_eq!(bytes(&[v]), r, "{name}");
        }
        assert_eq!(bytes(&views(&b).unwrap()), b, "{name}");
    }
}

#[test]
fn records_of_every_kind_are_written_and_read_back() {
    let all = every_kind();
    let b = bytes(&all);
    assert_eq!(views(&b).unwrap(), all);
    let kinds: Vec<u8> = all.iter().map(View::kind).collect();
    assert_eq!(kinds, (PLAYERS..=CLEARS).collect::<Vec<_>>());
}

/// Every record the tests know, framed.
fn records() -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = Vec::new();
    for name in ["view-records", "view-records-no-players"] {
        v.extend(split(&vector(name)).into_iter().map(<[u8]>::to_vec));
    }
    v.extend(split(&bytes(&every_kind())).into_iter().map(<[u8]>::to_vec));
    v
}

/// `View::read` of a body either refuses it or takes it as what [`View::write`] gives back.
fn read_exact(kind: u8, body: &[u8]) -> bool {
    match View::read(kind, body) {
        Ok(v) => {
            let mut framed = (body.len() as u16 + 3).to_be_bytes().to_vec();
            framed.push(kind);
            framed.extend_from_slice(body);
            assert_eq!(bytes(&[v]), framed, "a record taken is written back as it came");
            true
        }
        Err(_) => false,
    }
}

#[test]
fn every_cut_of_a_record_is_refused_and_a_cut_body_never_panics() {
    for r in records() {
        for cut in 1..r.len() {
            assert!(views(&r[..cut]).is_err(), "{r:02x?} cut at {cut}");
        }
        for cut in 0..r.len() - 3 {
            read_exact(r[2], &r[3..3 + cut]);
        }
    }
}

#[test]
fn every_byte_of_a_record_changed_is_refused_or_read_exactly() {
    for r in records() {
        for at in 2..r.len() {
            for b in 0..=255u8 {
                let mut m = r.clone();
                m[at] = b;
                read_exact(m[2], &m[3..]);
            }
        }
    }
}

#[test]
fn a_kind_outside_view_is_no_view_record() {
    let b = vector("view-records");
    let r = split(&b)[0];
    let (kind, body) = (r[2], &r[3..]);
    assert_eq!(kind, PLAYERS);
    assert!(View::read(kind, body).is_ok());
    for k in (0..=255u8).filter(|k| !is_view(*k)) {
        assert!(View::read(k, body).is_err(), "kind {k}");
    }
}

#[test]
fn unknown_types_and_ops_are_refused() {
    for k in 0..=255u8 {
        if !matches!(k, 0..=7 | 9) {
            let body = [&[0, 1, 0, 1, k][..], &[0; 16]].concat();
            assert!(View::read(PLAYER_UPDATES, &body).is_err(), "player update type {k}");
        }
        if !matches!(k, 1..=4) {
            let body = [&[0, 1, 0, 1, k][..], &[0; 16]].concat();
            assert!(View::read(NPC_UPDATES, &body).is_err(), "NPC update type {k}");
        }
        if k > REMOVED {
            assert!(View::read(NPCS, &[1, k, 0]).is_err(), "known op {k}");
        }
        assert_eq!(View::read(NPCS, &[0, k, 0, 1, 0, 0, 0, 0, 1]).is_ok(), k == ADDED, "added op {k}");
        assert_eq!(View::read(ITEMS, &[k, 0, 0, 0, 0, 0]).is_ok(), k <= 2, "ground item op {k}");
    }
}

#[test]
fn fields_past_their_packed_bits_or_flags_past_one_are_refused() {
    assert!(View::read(PLAYERS, &[0x08, 0, 0, 0, 0, 0]).is_err(), "an x of 2048");
    assert!(View::read(PLAYERS, &[0, 0, 0, 0, 16, 0]).is_err(), "a sprite of 16");
    assert!(View::read(NPCS, &[1, MOVED, 8]).is_err(), "a step to sprite 8");
    assert!(View::read(NPCS, &[1, TURNED, 12]).is_err(), "a turn to sprite 12");
    assert!(View::read(NPCS, &[0, ADDED, 0x10, 0, 0, 0, 0, 0, 0]).is_err(), "an NPC index of 4096");
    assert!(View::read(NPCS, &[0, ADDED, 0, 1, 32, 0, 0, 0, 0]).is_err(), "an offset of 32");
    assert!(View::read(NPCS, &[0, ADDED, 0, 1, 0, 0, 0, 4, 0]).is_err(), "an NPC id of 1024");
    assert!(View::read(ITEMS, &[0, 0x80, 0, 0, 0, 0]).is_err(), "an item id past 15 bits");
    assert!(View::read(ITEMS, &[2, 0, 1, 0, 0, 0]).is_err(), "an id out of range");
    assert!(View::read(ITEMS, &[0, 0, 1, 0, 0, 2]).is_err(), "a noted byte of 2");
    assert!(View::read(PLAYER_UPDATES, &[0, 1, 0, 1, 7, 0, 0, 0, 0, 2, 0, 0, 0]).is_err(), "muted 2");
    assert!(View::read(PLAYER_UPDATES, &[0, 1, 0, 1, 6, 0, 1, 0xFF]).is_err(), "a string not UTF-8");
}
