//! No packet a client is sent passes its read buffer, 5,000 bytes for an authentic client and 30,000 for the custom
//! client, a deliberate deviation (design §2, U258): a list the client reads entry by entry goes on in another packet of
//! the same tick, a message is cut to what fits, a frame still past the buffer is a programming bug, never sent, and an
//! authentic client is shown its bank's first 255 items.

#![forbid(unsafe_code)]

mod support;

use fastrsc_server::Fault;
use fastrsc_server::model::player::{Item, ItemRef};
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::player::items;
use fastrsc_server::protocol::chat_cipher;
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::protocol::outbound::{self, Outbound};
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::protocol::view_generator::{ChatLine, Shot, ViewNpc, ViewPlayer};
use fastrsc_server::rng::Streams;
use std::collections::BTreeMap;
use std::rc::Rc;

const SCENERY: u8 = 48;
const BOUNDARIES: u8 = 91;
const GROUND_ITEMS: u8 = 99;
const NPC_UPDATE: u8 = 104;
const BANK_OPEN: u8 = 42;
const BANK_UPDATE: u8 = 249;

/// A client of `version`; a custom one with the limits its login sends.
fn profile(version: i32) -> ClientProfile {
    let limits = if version > 10000 {
        LoginLimits {
            max_item_id: 5000,
            max_npc_id: 5000,
            max_scenery_id: 5000,
            max_boundary_id: 5000,
            max_animation_id: 5000,
            max_skin_color: 100,
            android_client: false,
        }
    } else {
        LoginLimits::NONE
    };
    ClientProfile::of(version, limits, false).expect("a client's version")
}

/// The frames of an outbox in the custom framing (a u16 of the frame's own size, the opcode, the payload).
fn frames(o: &mut Outbox) -> Vec<Vec<u8>> {
    let b = o.take();
    let mut out = Vec::new();
    let mut at = 0;
    while at < b.len() {
        let size = usize::from(b[at]) << 8 | usize::from(b[at + 1]);
        out.push(b[at + 2..at + size].to_vec());
        at += size;
    }
    out
}

fn within(frames: &[Vec<u8>], limit: i32) {
    for f in frames {
        assert!(f.len() as i32 <= limit, "a packet of {} bytes, opcode {}, past the client's {limit}", f.len(), f[0]);
    }
}

/// An outbox whose frames a `version` client's generator writes, in the custom framing, bounded at its buffer.
fn outbox(version: i32) -> Outbox {
    let p = profile(version);
    let mut o = Outbox::new();
    o.plain(Framing::Custom, codecs::generator(p.family, None));
    o.bound(p.max_packet_length);
    o
}

/// The scenery, boundaries and ground items a view adds, 2,000 entries for a 235 client and 8,000 for the custom
/// client: packets of the same opcode, each within the buffer, whose entries in order are an unbounded packet's.
#[test]
fn a_list_past_the_buffer_goes_on_in_another_packet() {
    for version in [235, 10010] {
        let profile = profile(version);
        let n = if version == 235 { 2000 } else { 8000 };
        for opcode in [SCENERY, BOUNDARIES, GROUND_ITEMS] {
            let mut g = codecs::view_generator(profile.family, false);
            let mut entry = 0;
            let mut bounded = Outbox::new();
            let mut whole = Outbox::new();
            for o in [&mut bounded, &mut whole] {
                match opcode {
                    SCENERY => g.scenery_begin(o),
                    BOUNDARIES => g.boundaries_begin(o),
                    _ => g.items_begin(o),
                }
            }
            for i in 0..n {
                let (id, dx, dy, dir) = (1 + i % 200, i % 31 - 15, i / 31 % 31 - 15, i % 4);
                for (o, split) in [(&mut bounded, true), (&mut whole, false)] {
                    let at = o.position();
                    match opcode {
                        SCENERY => g.scenery_added(o, id, dx, dy, dir),
                        BOUNDARIES => g.boundary_added(o, id, dx, dy, dir),
                        _ => g.item_added(o, id, dx, dy, false),
                    }
                    if split {
                        entry = o.position() - at;
                        o.entry(at, profile.max_packet_length);
                    }
                }
            }
            g.handler_end(&mut bounded, true);
            g.handler_end(&mut whole, true);
            let split = frames(&mut bounded);
            let one = frames(&mut whole).remove(0);
            assert!(one.len() as i32 > profile.max_packet_length, "the list passes the buffer whole");
            assert!(split.len() > 1, "it goes in more than one packet");
            within(&split, profile.max_packet_length);
            let mut read = Vec::new();
            for f in &split {
                assert_eq!(opcode, f[0]);
                assert_eq!(0, (f.len() - 1) % entry, "a packet holds whole entries");
                read.extend_from_slice(&f[1..]);
            }
            assert_eq!(
                one[1..],
                read[..],
                "the client, reading each packet's entries in order, applies the whole list"
            );
        }
    }
}

/// A viewer that a generator reads only the profile of.
struct Viewer(ClientProfile);

impl ViewPlayer for Viewer {
    fn index(&self) -> i32 {
        1
    }
    fn username(&self) -> &str {
        "viewer"
    }
    fn username_hash(&self) -> i64 {
        0
    }
    fn appearance_id(&self) -> i32 {
        0
    }
    fn profile(&self) -> &ClientProfile {
        &self.0
    }
    fn is_admin(&self) -> bool {
        false
    }
    fn has_elevated_privileges(&self) -> bool {
        false
    }
    fn known_player(&self, _index: i32) -> bool {
        false
    }
    fn action_bubble(&self) -> i32 {
        -1
    }
    fn damage_update(&self) -> i32 {
        0
    }
    fn hp_update(&self) -> i32 {
        0
    }
    fn level(&self, _skill: usize) -> i32 {
        1
    }
    fn max_level(&self, _skill: usize) -> i32 {
        1
    }
    fn chat(&self) -> ChatLine<'_> {
        ChatLine { recipient: None, muted: false, message: "" }
    }
    fn in_bounds(&self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> bool {
        false
    }
    fn impersonating_npc(&self) -> bool {
        false
    }
    fn possessing(&self) -> bool {
        false
    }
    fn worn_items(&self) -> &[i32] {
        &[]
    }
    fn shown_hair_colour(&self) -> i32 {
        0
    }
    fn shown_top_colour(&self) -> i32 {
        0
    }
    fn shown_trouser_colour(&self) -> i32 {
        0
    }
    fn shown_skin_colour(&self, _limit: i32) -> i32 {
        0
    }
    fn skulled(&self) -> bool {
        false
    }
    fn cache_bool(&self, _key: &str, default: bool) -> bool {
        default
    }
    fn cache_int(&self, _key: &str, default: i32) -> i32 {
        default
    }
    fn group_id(&self) -> i32 {
        10
    }
    fn icon(&self) -> i32 {
        0
    }
    fn icon_authentic(&self) -> i32 {
        0
    }
    fn combat_level(&self) -> Result<i32, Fault> {
        Ok(3)
    }
    fn clan_tag(&self) -> Option<String> {
        None
    }
    fn is_muted(&self) -> bool {
        false
    }
}

struct Npc {
    index: i32,
    line: String,
}

impl ViewNpc for Npc {
    fn index(&self) -> i32 {
        self.index
    }
    fn chat(&self) -> ChatLine<'_> {
        ChatLine { recipient: None, muted: false, message: &self.line }
    }
    fn damage_update(&self) -> i32 {
        0
    }
    fn hits(&self) -> i32 {
        0
    }
    fn max_hits(&self) -> i32 {
        0
    }
    fn shot(&self) -> Shot {
        panic!("no projectile")
    }
}

/// 255 NPCs speaking long lines to a 235 viewer: NPC updates of the same tick, each within the buffer and counted.
#[test]
fn npc_updates_past_the_buffer_go_on_in_another_packet() {
    let viewer = Viewer(profile(235));
    let line = format!("{} the long line every NPC in view says at once, {}", "x".repeat(70), "y".repeat(60));
    let npcs: Vec<Npc> = (1..=255).map(|index| Npc { index, line: line.clone() }).collect();
    let chats: Vec<&dyn ViewNpc> = npcs.iter().map(|n| n as &dyn ViewNpc).collect();
    let mut g = codecs::view_generator(Family::R235, false);
    let mut o = Outbox::new();
    g.npc_updates(&mut o, &viewer, &chats, &[], &[], &[], 0).expect("the updates");
    let updates: Vec<Vec<u8>> = frames(&mut o).into_iter().filter(|f| f[0] == NPC_UPDATE).collect();
    assert!(updates.len() > 1, "more than one packet");
    within(&updates, 5000);
    let entry = 5 + chat_cipher::encode(&line).expect("a line").len();
    let mut indices = Vec::new();
    for f in &updates {
        let count = usize::from(f[1]) << 8 | usize::from(f[2]);
        assert_eq!(3 + count * entry, f.len(), "a packet's count is the entries it holds");
        for at in (3..f.len()).step_by(entry) {
            indices.push(i32::from(f[at]) << 8 | i32::from(f[at + 1]));
        }
    }
    assert_eq!((1..=255).collect::<Vec<i32>>(), indices, "every NPC's line, in order");
}

/// A message past the buffer is sent cut to the most that fits; one within it is sent as it is.
#[test]
fn a_message_past_the_buffer_is_cut_to_what_fits() {
    let mut o = outbox(235);
    o.send(&outbound::ServerMessage { icon: 0, r#type: 0, message: "a".repeat(10_000) }.into()).expect("sent");
    let sent = frames(&mut o);
    assert_eq!(1, sent.len());
    assert_eq!(5000, sent[0].len(), "the type, its flags and the text zero-quoted, to the buffer's end");
    assert_eq!("a".repeat(4995).as_bytes(), &sent[0][4..4999]);

    let mut custom = outbox(10010);
    custom.send(&outbound::Box { big: true, message: "b".repeat(40_000) }.into()).expect("sent");
    assert_eq!(30_000, frames(&mut custom)[0].len(), "the custom client's box, to its buffer's end");

    let mut bounded = outbox(235);
    let mut unbounded = Outbox::new();
    unbounded.plain(Framing::Custom, codecs::generator(Family::R235, None));
    let within: Outbound = outbound::ServerMessage { icon: 0, r#type: 0, message: "c".repeat(4000) }.into();
    bounded.send(&within).expect("sent");
    unbounded.send(&within).expect("sent");
    assert_eq!(unbounded.take(), bounded.take(), "a message within the buffer is sent as ever");
    for o in [&mut o, &mut custom, &mut bounded] {
        assert_eq!(None, o.take_oversized());
    }
}

/// A 235 ignore list of 100 entries with former names is sent its first entries that fit.
#[test]
fn an_ignore_list_past_the_buffer_is_sent_its_first_entries() {
    let mut o = outbox(235);
    let names = (0..100).map(|i| format!("ignoredname{}", i % 10)).collect();
    let former_names = (0..100).map(|i| format!("formername{i:02}")).collect();
    o.send(&outbound::IgnoreList { names, former_names }.into()).expect("sent");
    let f = frames(&mut o).remove(0);
    let count = usize::from(f[1]);
    let entry = 4 * (12 + 2);
    assert_eq!((5000 - 2) / entry, count, "as many entries as fit");
    assert_eq!(2 + count * entry, f.len());
    assert_eq!(b"formername00", &f[2 + 2 * 14 + 1..2 + 2 * 14 + 13], "the first entry first");
    assert_eq!(None, o.take_oversized());
}

/// A frame past the buffer that nothing cuts is never sent, and is told as a programming bug.
#[test]
fn a_frame_past_the_buffer_is_a_programming_bug_and_never_sent() {
    let mut o = outbox(235);
    let before: Outbound = outbound::ServerMessage { icon: 0, r#type: 0, message: "before".into() }.into();
    o.send(&before).expect("sent");
    let alone = o.take();
    o.send(&before).expect("sent");
    o.send(&outbound::Built { opcode: i32::from(BANK_OPEN), payload: vec![0; 6000] }.into()).expect("sent");
    assert!(o.take_oversized().is_some(), "told");
    assert_eq!(None, o.take_oversized(), "once");
    assert_eq!(alone, o.take(), "the frame is not sent, the one before it is");

    o.begin(i32::from(SCENERY));
    o.write(&[0; 5000]);
    o.end();
    assert!(o.take_oversized().is_some(), "a frame ended past the buffer is told too");
    assert!(o.take().is_empty());

    let mut unbound = Outbox::new();
    unbound.begin(i32::from(SCENERY));
    unbound.write(&[0; 6000]);
    unbound.end();
    assert_eq!(None, unbound.take_oversized(), "an outbox not yet bound holds any frame");
    assert_eq!(6003, unbound.take().len());
}

/// `items`' updates applied as a 177 or 235 client applies them to its bank of 256 slots.
#[derive(Default)]
struct ClientBank {
    slots: Vec<(i32, i32)>,
}

/// `writeUnsignedShortInt`'s value at `at`, and where it ends.
fn amount(f: &[u8], at: usize) -> (i32, usize) {
    let hi = i32::from(f[at]);
    if hi < 128 {
        return (hi << 8 | i32::from(f[at + 1]), at + 2);
    }
    ((hi & 0x7F) << 24 | i32::from(f[at + 1]) << 16 | i32::from(f[at + 2]) << 8 | i32::from(f[at + 3]), at + 4)
}

impl ClientBank {
    fn read(&mut self, frames: &[Vec<u8>]) {
        for f in frames {
            if f[0] == BANK_OPEN {
                self.slots.clear();
                let count = usize::from(f[1]);
                let mut at = 3;
                for _ in 0..count {
                    let id = i32::from(f[at]) << 8 | i32::from(f[at + 1]);
                    let (n, next) = amount(f, at + 2);
                    self.slots.push((id, n));
                    at = next;
                }
                assert_eq!(f.len(), at, "the bank packet holds the items its count says");
            } else if f[0] == BANK_UPDATE {
                let slot = usize::from(f[1]);
                let id = i32::from(f[2]) << 8 | i32::from(f[3]);
                let n = amount(f, 4).0;
                assert!(slot < 255, "an update of slot {slot}, past what the client is shown");
                if n == 0 {
                    self.slots.remove(slot);
                } else if slot < self.slots.len() {
                    self.slots[slot] = (id, n);
                } else {
                    assert_eq!(self.slots.len(), slot, "an update adds at the end");
                    self.slots.push((id, n));
                }
            }
        }
    }

    /// Whether the client shows the bank's first slots, each the item the bank holds there.
    fn shows(&self, bank: &[ItemRef], n: usize) {
        assert_eq!(n.min(bank.len()), self.slots.len(), "the client shows the bank's first {n}");
        for (i, s) in self.slots.iter().enumerate() {
            assert_eq!((bank[i].id(), bank[i].amount()), *s, "slot {i}");
        }
    }
}

fn bank(world: &GameWorld, p: PlayerId) -> Vec<ItemRef> {
    world.player(p).bank.iter().cloned().collect()
}

/// A player of `version` in `world`, its outbox in the custom framing.
fn player(world: &mut GameWorld, name: &str, k: usize, version: i32) -> PlayerId {
    let prayers = world.image.definitions.prayers.len();
    let mut q = Player::new(name.to_string(), username_to_hash(name), world.skills.count(), prayers);
    q.set_database_id(100 + k as i64);
    q.mob.x = 120;
    q.mob.y = 648;
    q.membership.admitted().expect("a loaded player");
    q.logged_in = true;
    let profile = profile(version);
    q.out.plain(Framing::Custom, codecs::generator(profile.family, None));
    q.profile = Rc::new(profile);
    let p = world.make_player(q);
    world.hold_player(p);
    world.roster.put(&mut world.players, p, k).expect("a free slot");
    world.regions.moved_player(&mut world.players, p);
    p
}

/// A 235 client with 300 items banked is shown the first 255; a withdraw empties slots among them and the next one
/// comes in, a deposit past them and a withdraw of one past them send nothing, and nothing is lost on the way.
#[test]
fn an_authentic_client_is_shown_its_banks_first_255_items() {
    let data_root = support::common::data_root().expect("the data root (FASTRSC_DATA_ROOT)");
    let overrides = BTreeMap::from([("want_custom_banks".to_string(), "true".to_string())]);
    let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
    let tick = loaded.config.game.game_tick;
    let mut world =
        GameWorld::new(loaded.config, loaded.image, Streams::seeded(support::SEED), support::CLOCK_ORIGIN, tick);
    let p = player(&mut world, "banker", 1, 235);
    let ids: Vec<i32> = (1..=301).collect();
    for (i, &id) in ids.iter().enumerate().take(300) {
        world.player_mut(p).bank.push(Item::new(id, 10 + i as i32, false, false));
    }
    let mut client = ClientBank::default();
    items::show_bank(&mut world, p).expect("shown");
    client.read(&frames(&mut world.player_mut(p).out));
    client.shows(&bank(&world, p), 255);

    assert!(items::bank_remove(&mut world, p, ids[10], 20, true).expect("taken"), "slot 10 taken whole");
    client.read(&frames(&mut world.player_mut(p).out));
    client.shows(&bank(&world, p), 255);
    assert_eq!(ids[255], client.slots[254].0, "the first item past the client's slots comes into its last");

    assert!(items::bank_remove(&mut world, p, ids[3], 5, true).expect("taken"), "slot 3 taken in part");
    client.read(&frames(&mut world.player_mut(p).out));
    client.shows(&bank(&world, p), 255);

    assert!(items::bank_remove(&mut world, p, ids[280], 1, true).expect("taken"), "an item past the client's slots");
    assert!(frames(&mut world.player_mut(p).out).is_empty(), "nothing sent of a slot the client is not shown");
    client.shows(&bank(&world, p), 255);

    assert!(items::bank_add(&mut world, p, ids[300], 7, true).expect("added"), "a deposit of an item new to the bank");
    assert!(frames(&mut world.player_mut(p).out).is_empty(), "it goes past the client's slots, unsent");
    assert_eq!(ids[300], bank(&world, p).last().expect("a bank").id(), "and stays in the bank");
    let stored: i64 = bank(&world, p).iter().map(|b| i64::from(b.amount())).sum();
    let want: i64 = 7 - 20 - 5 - 1 + (0..300).map(|i| 10 + i).sum::<i64>();
    assert_eq!(want, stored, "nothing lost or made");

    let c = player(&mut world, "custom", 2, 10010);
    for b in bank(&world, p) {
        world.player_mut(c).bank.push(Item::new(b.id(), b.amount(), false, false));
    }
    items::show_bank(&mut world, c).expect("shown");
    let open = frames(&mut world.player_mut(c).out).into_iter().find(|f| f[0] == BANK_OPEN).expect("the bank");
    assert_eq!(
        world.player(c).bank.len(),
        usize::from(open[1]) << 8 | usize::from(open[2]),
        "the custom client is shown every item"
    );
}
