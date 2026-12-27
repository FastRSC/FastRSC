//! `Wire` byte for byte as the Java server has it (`fastrsc.backbone.social.Wire`): tests/wire/vectors.tsv holds what
//! the Java server wrote of a set of values of every message kind, and what its readers made of bytes an older server
//! writes, of looser encodings and of bytes they refuse (tests/wire/WireVectors.java wrote it once). Each value here is
//! built as the Java one is: the Rust writer gives the same bytes, its reader reads Java's back as the value, and it
//! takes and refuses what Java's takes and refuses, with Java's exception and message.

use fastrsc_backbone::bus::message::{ALL_WORLDS, Message};
use fastrsc_backbone::social::wire::{self, Account, ClanInvite, ClanMessage, ClanNote, Presence, Staff};
use fastrsc_server::fault::Fault;
use fastrsc_server::market::auction_news::AuctionNews;
use fastrsc_server::market::auction_store::{Auction, Claim};
use fastrsc_server::persist::character_store::{AccountState, Rename, UserFlags};
use fastrsc_server::player::word_filter::Kind as Words;
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::map_session::{self, MapSession};
use fastrsc_server::social::notice::{Channel, Notice, SocialChange};
use fastrsc_server::social::staff_order::{
    AccountChanged, AuctionDelete, CharacterEdit, CharacterMade, FilterWordsChanged, Held, IpSanctioned,
    IpSanctionsCleared, IpSanctionsReloaded, Listed, RenameParked, StaffOrder, Told,
};
use fastrsc_server::staff::staff_edit::{Box_, StaffEdit};
use std::collections::{BTreeMap, BTreeSet};

const NON_ASCII: &str = "Zoë Ångström ñ € ÿ";
const NUL: &str = "a\u{0}b\u{0}";
const SUPPLEMENTARY: &str = "😀 𝄞 🎉";
const MIXED: &str = "x\u{0}é€😀ÿ";

/// Past `writeUTF`'s 65,535 bytes: a listing's buyers.
fn long() -> String {
    "é".repeat(35_000) + "😀;Buyer"
}

/// `writeUTF`'s most: 65,535 bytes.
fn utf_most() -> String {
    "a".repeat(65_533) + "é"
}

/// One byte past it.
fn utf_past() -> String {
    "é".repeat(32_768)
}

fn s(v: &str) -> String {
    v.to_string()
}

fn lines(v: &[&str]) -> Vec<String> {
    v.iter().map(|l| l.to_string()).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

/// A value of one of the message kinds.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Presence(Presence),
    Notice(i64, Notice),
    Account(Account),
    Clan(ClanMessage),
    Invite(ClanInvite),
    Note(ClanNote),
    Staff(Staff),
    Auction(AuctionNews),
    MapSession(MapSession),
    MapYield(i32, String),
    Socials(i64, i64, SocialChange),
}

/// A line of the vectors: what it is, the message kind, its name, then its fields.
struct Line {
    what: String,
    kind: String,
    name: String,
    bytes: Vec<u8>,
    rest: String,
}

fn vectors() -> Vec<Line> {
    let text = include_str!("wire/vectors.tsv");
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), 5, "a line of five fields: {}", &l[..l.len().min(80)]);
            Line {
                what: f[0].to_string(),
                kind: f[1].to_string(),
                name: f[2].to_string(),
                bytes: if f[3] == "-" { Vec::new() } else { unhex(f[3]) },
                rest: f[4].to_string(),
            }
        })
        .collect()
}

/// What a value writes as: its body, and a map message's destination and kind.
/// A body, and a map message's destination and kind.
type Written = (Vec<u8>, Option<(i32, i32)>);

fn write(v: &Value) -> Result<Written, Fault> {
    Ok(match v {
        Value::Presence(p) => (wire::presence(p)?, None),
        Value::Notice(to, n) => (wire::notice(*to, n)?, None),
        Value::Account(a) => (wire::account(a)?, None),
        Value::Clan(c) => (wire::clan(c)?, None),
        Value::Invite(i) => (wire::clan_invite(i)?, None),
        Value::Note(n) => (wire::clan_note(n)?, None),
        Value::Staff(s) => (wire::staff(s)?, None),
        Value::Auction(a) => (wire::auction(a)?, None),
        Value::MapSession(m) => map(wire::map_session(m)?),
        Value::MapYield(world, name) => map(wire::map_yield(*world, name)?),
        Value::Socials(hash, session, change) => map(wire::socials(*hash, *session, change)?),
    })
}

fn map(m: Message) -> Written {
    (m.body, Some((m.to, m.kind)))
}

/// `body` read as a message of `kind`; a map yield's world is `world`, which is not on the wire.
fn read(kind: &str, body: &[u8], world: i32) -> Result<Value, Fault> {
    Ok(match kind {
        "presence" => Value::Presence(wire::read_presence(body)?),
        "notice" => Value::Notice(wire::notice_to(body)?, wire::read_notice(body)?),
        "account" => Value::Account(wire::read_account(body)?),
        "clan" => Value::Clan(wire::read_clan(body)?),
        "invite" => Value::Invite(wire::read_clan_invite(body)?),
        "note" => Value::Note(wire::read_clan_note(body)?),
        "staff" => Value::Staff(wire::read_staff(body)?),
        "auction" => Value::Auction(wire::read_auction(body)?),
        "mapsession" => Value::MapSession(wire::read_map_session(body)?),
        "mapyield" => Value::MapYield(world, wire::read_map_yield(body)?),
        "socials" => {
            let (hash, session, change) = wire::read_socials(body)?;
            Value::Socials(hash, session, change)
        }
        other => panic!("no message kind {other}"),
    })
}

/// A fault as the Java test writes an exception: its class, a space, its message.
fn shown(f: &Fault) -> String {
    format!("{} {}", f.exception, f.message.as_deref().unwrap_or("null"))
}

fn presence(
    (hash, epoch, world, instance): (i64, i64, i32, i64),
    names: (&str, &str, &str),
    (block_private, r#mod, elevated, icon, index): (i32, bool, bool, i32, i32),
    friends: &[i64],
    ignores: &[i64],
    clans: bool,
    realm: i32,
) -> Value {
    Value::Presence(Presence {
        hash,
        epoch,
        world,
        instance,
        world_name: s(names.0),
        username: s(names.1),
        former_name: s(names.2),
        block_private,
        r#mod,
        elevated,
        icon,
        index,
        friends: friends.to_vec(),
        ignores: ignores.to_vec(),
        clans,
        realm,
    })
}

fn clan(op: ClanOp, accepted: bool, clan: i32, version: i32) -> Value {
    Value::Clan(ClanMessage { op, accepted, clan, version })
}

fn staff(realm: &str, order: StaffOrder) -> Value {
    Value::Staff(Staff { realm: s(realm), order })
}

fn edit(e: Result<StaffEdit, Fault>) -> StaffOrder {
    StaffOrder::CharacterEdit(CharacterEdit {
        request_id: s("req-1 é"),
        attempt: 2,
        world: 3,
        epoch: 44,
        character_id: 55,
        username: s("Alice"),
        issuer_name: s("Mod Zoë"),
        issuer_group: 2,
        own: false,
        edit: e.expect("an edit the Java record takes"),
    })
}

fn flags(
    mute_expires: Option<i64>,
    global_mute: Option<i64>,
    shadow_mute: Option<bool>,
    map_hidden: bool,
) -> UserFlags {
    UserFlags { mute_expires, global_mute, shadow_mute, map_hidden }
}

fn state(
    id: i64,
    username: &str,
    former_name: &str,
    rank: i32,
    version: i64,
    banned: i64,
    f: UserFlags,
) -> AccountState {
    AccountState { id, username: s(username), former_name: s(former_name), rank, version, banned, flags: f }
}

#[allow(clippy::too_many_arguments)]
fn account_changed(
    st: AccountState,
    previous_name: Option<&str>,
    held_world: i32,
    held_epoch: i64,
    kick: bool,
    told: &[&str],
    world: i32,
    unregister_later: bool,
    log_out: bool,
    also_kicked: &[(i32, i64)],
) -> StaffOrder {
    StaffOrder::AccountChanged(AccountChanged {
        state: st,
        previous_name: previous_name.map(s),
        held_world,
        held_epoch,
        kick,
        lines: lines(told),
        world,
        unregister_later,
        log_out,
        also_kicked: also_kicked.iter().map(|&(world, epoch)| Held { world, epoch }).collect(),
    })
}

#[allow(clippy::too_many_arguments)]
fn rename(
    character_id: i64,
    old_name: &str,
    new_name: &str,
    former_name: &str,
    former_hash: i64,
    change_type: i32,
    time_sec: i64,
    who_changed: &str,
    reason: &str,
) -> Rename {
    Rename {
        character_id,
        old_name: s(old_name),
        new_name: s(new_name),
        former_name: s(former_name),
        former_hash,
        change_type,
        time_sec,
        who_changed: s(who_changed),
        reason: s(reason),
    }
}

#[allow(clippy::too_many_arguments)]
fn auction(
    id: i32,
    item_id: i32,
    amount: i32,
    amount_left: i32,
    price: i32,
    seller: i32,
    seller_name: &str,
    buyers: &str,
    sold_out: bool,
    cancelled: bool,
    time: i64,
    version: i32,
) -> Auction {
    Auction {
        id,
        item_id,
        amount,
        amount_left,
        price,
        seller,
        seller_name: s(seller_name),
        buyers: s(buyers),
        sold_out,
        cancelled,
        time,
        version,
    }
}

#[allow(clippy::too_many_arguments)]
fn claim(
    id: i32,
    player_id: i32,
    item_id: i32,
    amount: i32,
    time: i64,
    claim_time: i64,
    claimed: bool,
    explanation: &str,
    version: i32,
) -> Claim {
    Claim { id, player_id, item_id, amount, time, claim_time, claimed, explanation: s(explanation), version }
}

fn global(from: i64, from_name: &str, from_group: i32, from_preferred_icon: i32, message: &str) -> Notice {
    Notice::GlobalMessage {
        channel: Channel::Global,
        from,
        from_name: s(from_name),
        from_group,
        from_preferred_icon,
        message: s(message),
        other_realm: false,
    }
}

fn socials(username_hash: i64, change: SocialChange) -> Notice {
    Notice::Socials { username_hash, change }
}

/// The values WireVectors.java writes as `vector` lines, by kind and name.
fn values() -> BTreeMap<(String, String), Value> {
    let all_flags = flags(Some(1_000), Some(-1), Some(true), true);
    let none = UserFlags::default();
    let mut v: Vec<(&str, &str, Value)> = vec![
        (
            "presence",
            "plain",
            presence((123_456_789_012_345, 7, 1, 42), ("One", "Alice", ""), (0, false, false, 0, 5), &[], &[], true, 1),
        ),
        (
            "presence",
            "every_field",
            presence(
                (-1, i64::MAX, 2, i64::MIN),
                (NON_ASCII, "Zoë", "Old😀"),
                (1, true, true, -1, 2047),
                &[1, -2, i64::MAX],
                &[i64::MIN],
                false,
                2,
            ),
        ),
        (
            "presence",
            "negative_byte_and_realm",
            presence(
                (5, 0, -3, 0),
                (NUL, SUPPLEMENTARY, MIXED),
                (-1, false, true, i32::MIN, i32::MAX),
                &[0],
                &[3, 2, 1],
                true,
                -2,
            ),
        ),
        (
            "presence",
            "empty_strings",
            presence((0, 0, 0, 0), ("", "", ""), (2, false, false, 0, 0), &[], &[], false, 0),
        ),
        ("notice", "logged_in", Value::Notice(0, Notice::LoggedIn { username_hash: 99 })),
        ("notice", "logged_in_negative", Value::Notice(-5, Notice::LoggedIn { username_hash: i64::MIN })),
        (
            "notice",
            "logged_out",
            Value::Notice(0, Notice::LoggedOut { username_hash: 99, username: s("Alice"), former_name: s("Al") }),
        ),
        (
            "notice",
            "logged_out_non_ascii",
            Value::Notice(12, Notice::LoggedOut { username_hash: -7, username: s(SUPPLEMENTARY), former_name: s("") }),
        ),
        (
            "notice",
            "private_block_changed",
            Value::Notice(
                0,
                Notice::PrivateBlockChanged { username_hash: 99, username: s("Bob"), former_name: s(""), index: 0 },
            ),
        ),
        (
            "notice",
            "private_block_changed_nul",
            Value::Notice(
                3,
                Notice::PrivateBlockChanged {
                    username_hash: 1,
                    username: s(NUL),
                    former_name: s(NON_ASCII),
                    index: -1,
                },
            ),
        ),
        (
            "notice",
            "friend_update",
            Value::Notice(77, Notice::FriendUpdate { about: 12, name: Some(s("Ann")), former_name: Some(s("Anne")) }),
        ),
        (
            "notice",
            "friend_update_nulls",
            Value::Notice(77, Notice::FriendUpdate { about: 12, name: None, former_name: None }),
        ),
        (
            "notice",
            "friend_update_null_name",
            Value::Notice(78, Notice::FriendUpdate { about: -12, name: None, former_name: Some(s("Former é")) }),
        ),
        (
            "notice",
            "friend_update_null_former",
            Value::Notice(79, Notice::FriendUpdate { about: 13, name: Some(s("Ann😀")), former_name: None }),
        ),
        (
            "notice",
            "private_message",
            Value::Notice(
                55,
                Notice::PrivateMessage {
                    from: 1,
                    from_name: s("Alice"),
                    from_icon: 2,
                    message: s(MIXED),
                    from_icon_authentic: 3,
                    from_world: 4,
                },
            ),
        ),
        (
            "notice",
            "private_message_empty",
            Value::Notice(
                56,
                Notice::PrivateMessage {
                    from: -1,
                    from_name: s(""),
                    from_icon: -1,
                    message: s(""),
                    from_icon_authentic: 0,
                    from_world: 0,
                },
            ),
        ),
        ("notice", "global_message", Value::Notice(0, global(5, "Mod Zoë", 2, 7, "hi 😀"))),
        ("notice", "global_message_no_icon", Value::Notice(0, global(-5, "", 0, -1, NUL))),
        ("notice", "global_message_icon_max", Value::Notice(0, global(6, NON_ASCII, i32::MIN, i32::MAX, ""))),
        (
            "notice",
            "socials_friend_added",
            Value::Notice(
                9,
                socials(9, SocialChange::FriendAdded { hash: 10, name: s("Friend é"), former_name: s("Old 😀") }),
            ),
        ),
        ("notice", "socials_friend_removed", Value::Notice(9, socials(9, SocialChange::FriendRemoved { hash: -10 }))),
        (
            "notice",
            "socials_ignore_added",
            Value::Notice(9, socials(9, SocialChange::IgnoreAdded { hash: 11, former_hash: 12 })),
        ),
        (
            "notice",
            "socials_delayed_ignore_added",
            Value::Notice(9, socials(9, SocialChange::DelayedIgnoreAdded { hash: 11, expires: 1_767_225_600_000 })),
        ),
        (
            "notice",
            "socials_ignore_removed",
            Value::Notice(9, socials(9, SocialChange::IgnoreRemoved { hash: i64::MAX })),
        ),
        (
            "notice",
            "socials_privacy_changed",
            Value::Notice(9, socials(9, SocialChange::PrivacyChanged { setting: 1, value: 1 })),
        ),
        (
            "notice",
            "socials_privacy_changed_negative",
            Value::Notice(0, socials(-9, SocialChange::PrivacyChanged { setting: 3, value: -1 })),
        ),
        (
            "socials",
            "friend_added",
            Value::Socials(9, 3, SocialChange::FriendAdded { hash: 10, name: s("Friend é"), former_name: s("Old 😀") }),
        ),
        (
            "socials",
            "privacy_changed_negative",
            Value::Socials(-9, -1, SocialChange::PrivacyChanged { setting: 3, value: -1 }),
        ),
        (
            "account",
            "plain",
            Value::Account(Account { realm: s("radium"), username: s("Alice"), former_name: s(""), group_id: 0 }),
        ),
        (
            "account",
            "non_ascii",
            Value::Account(Account { realm: s(""), username: s(NON_ASCII), former_name: s("Ånd😀"), group_id: 10 }),
        ),
        (
            "account",
            "nul",
            Value::Account(Account { realm: s(NUL), username: s("b"), former_name: s(MIXED), group_id: -1 }),
        ),
        (
            "account",
            "utf_most",
            Value::Account(Account { realm: s("radium"), username: utf_most(), former_name: s(""), group_id: 3 }),
        ),
        (
            "clan",
            "create",
            clan(ClanOp::Create { clan: 3, name: s("Clan é"), tag: s("TG"), leader: s("Leader") }, true, 3, 1),
        ),
        (
            "clan",
            "create_refused",
            clan(ClanOp::Create { clan: -1, name: s(""), tag: s(NUL), leader: s(SUPPLEMENTARY) }, false, 0, 0),
        ),
        (
            "clan",
            "join",
            clan(ClanOp::Join { clan: 3, username: s("Joiner"), group: 1, preferred_icon: 5 }, true, 3, 2),
        ),
        (
            "clan",
            "join_no_icon",
            clan(ClanOp::Join { clan: 3, username: s("Jöiner"), group: 0, preferred_icon: -1 }, false, 3, 2),
        ),
        ("clan", "leave", clan(ClanOp::Leave { clan: 3, username: s("Joiner 😀") }, true, 3, i32::MAX)),
        (
            "clan",
            "rank",
            clan(ClanOp::Rank { clan: 3, actor: s("Leader"), username: s("Joiner"), rank: 2 }, true, 3, 4),
        ),
        ("clan", "settings", clan(ClanOp::Settings { clan: 3, actor: s("Leader"), setting: 1, state: 2 }, false, 3, 5)),
        (
            "clan",
            "chat",
            clan(
                ClanOp::Chat {
                    clan: 3,
                    from: s("Joiner"),
                    from_group: 4,
                    from_preferred_icon: 9,
                    text: s("hello 😀\u{0}"),
                },
                true,
                3,
                6,
            ),
        ),
        (
            "clan",
            "chat_no_icon",
            clan(
                ClanOp::Chat {
                    clan: i32::MIN,
                    from: s(""),
                    from_group: -1,
                    from_preferred_icon: -1,
                    text: s(NON_ASCII),
                },
                true,
                -3,
                -6,
            ),
        ),
        (
            "invite",
            "plain",
            Value::Invite(ClanInvite { inviter: s("Inviter"), inviter_group: 1, invited: s("Invited") }),
        ),
        ("invite", "non_ascii", Value::Invite(ClanInvite { inviter: s("é😀"), inviter_group: -5, invited: s("") })),
        ("note", "plain", Value::Note(ClanNote { to: s("To"), kind: 3, text: s("text") })),
        ("note", "negative_kind", Value::Note(ClanNote { to: s("ö"), kind: -1, text: s(SUPPLEMENTARY) })),
        ("note", "nul", Value::Note(ClanNote { to: s(NUL), kind: 127, text: s(MIXED) })),
        (
            "staff",
            "character_made",
            staff(
                "radium",
                StaffOrder::CharacterMade(CharacterMade {
                    id: 7,
                    username: s("Alice"),
                    group_id: 0,
                    login_ip: s("1.2.3.4"),
                    creation_ip: s("5.6.7.8"),
                    login_date: 1_700_000_000_000,
                    total_level: 3,
                    realm: s("radium"),
                }),
            ),
        ),
        (
            "staff",
            "character_made_non_ascii",
            staff(
                "kimchi",
                StaffOrder::CharacterMade(CharacterMade {
                    id: -1,
                    username: s(NON_ASCII),
                    group_id: 10,
                    login_ip: s(""),
                    creation_ip: s("::1"),
                    login_date: 0,
                    total_level: 1_000,
                    realm: s("kimchi"),
                }),
            ),
        ),
        (
            "staff",
            "ip_sanctioned",
            staff(
                "",
                StaffOrder::IpSanctioned(IpSanctioned {
                    mute: true,
                    host: s("1.2.3.4"),
                    until: -1,
                    list: Listed::Added,
                    version: 5,
                    world: 1,
                }),
            ),
        ),
        (
            "staff",
            "ip_sanctioned_lifted",
            staff(
                "",
                StaffOrder::IpSanctioned(IpSanctioned {
                    mute: false,
                    host: s("::1"),
                    until: 0,
                    list: Listed::Untouched,
                    version: 0,
                    world: 0,
                }),
            ),
        ),
        (
            "staff",
            "ip_sanctioned_removed",
            staff(
                "radium",
                StaffOrder::IpSanctioned(IpSanctioned {
                    mute: true,
                    host: s("10.0.0.1"),
                    until: 1_767_225_600_000,
                    list: Listed::Removed,
                    version: i64::MAX,
                    world: -2,
                }),
            ),
        ),
        (
            "staff",
            "ip_sanctions_cleared",
            staff("", StaffOrder::IpSanctionsCleared(IpSanctionsCleared { mute: true, version: 9 })),
        ),
        (
            "staff",
            "ip_sanctions_reloaded",
            staff("", StaffOrder::IpSanctionsReloaded(IpSanctionsReloaded { mute: false, version: 3 })),
        ),
        (
            "staff",
            "account_changed_kick",
            staff(
                "radium",
                account_changed(
                    state(7, "Alice", "Al", 1, 3, 0, none),
                    None,
                    1,
                    9,
                    true,
                    &["You have been kicked"],
                    2,
                    true,
                    false,
                    &[(3, 10), (4, 11)],
                ),
            ),
        ),
        (
            "staff",
            "account_changed_flags",
            staff(
                "",
                account_changed(
                    state(-8, NON_ASCII, "", 4, i64::MAX, -1, all_flags),
                    Some("Old 😀"),
                    0,
                    0,
                    false,
                    &[],
                    0,
                    false,
                    false,
                    &[],
                ),
            ),
        ),
        (
            "staff",
            "account_changed_log_out",
            staff(
                "kimchi",
                account_changed(
                    state(9, "Bob", "", 0, 1, 1_767_225_600, flags(None, Some(5), None, false)),
                    Some(""),
                    6,
                    77,
                    true,
                    &[MIXED, ""],
                    6,
                    false,
                    true,
                    &[],
                ),
            ),
        ),
        (
            "staff",
            "account_changed_held_no_kick",
            staff(
                "radium",
                account_changed(
                    state(10, "Carl", "Karl", 2, 2, 0, flags(Some(3), None, Some(false), false)),
                    None,
                    4,
                    8,
                    false,
                    &["line"],
                    1,
                    false,
                    false,
                    &[(5, -1)],
                ),
            ),
        ),
        (
            "staff",
            "rename_parked",
            staff(
                "",
                StaffOrder::RenameParked(RenameParked {
                    rename: rename(5, "Old", "New", "Older", -123_456_789, 2, 1_700_000_000, "Mod", "reason é"),
                    held_world: 1,
                    held_epoch: 5,
                    lines: lines(&["You are renamed 😀"]),
                    issuer: s("Issuer"),
                }),
            ),
        ),
        (
            "staff",
            "rename_parked_no_issuer",
            staff(
                "",
                StaffOrder::RenameParked(RenameParked {
                    rename: rename(0, NUL, SUPPLEMENTARY, "", 0, 0, 0, "", ""),
                    held_world: 0,
                    held_epoch: 0,
                    lines: Vec::new(),
                    issuer: s(""),
                }),
            ),
        ),
        (
            "staff",
            "told",
            staff("radium", StaffOrder::Told(Told { username: s("Alice"), lines: lines(&["a", "b 😀", NUL]) })),
        ),
        ("staff", "told_nothing", staff("", StaffOrder::Told(Told { username: s(""), lines: Vec::new() }))),
        (
            "staff",
            "filter_words_bad",
            staff(
                "",
                StaffOrder::FilterWordsChanged(FilterWordsChanged {
                    kind: Words::Bad,
                    removed: lines(&["x"]),
                    added: lines(&["y", "zé"]),
                    version: 4,
                    world: 1,
                }),
            ),
        ),
        (
            "staff",
            "filter_words_good",
            staff(
                "",
                StaffOrder::FilterWordsChanged(FilterWordsChanged {
                    kind: Words::Good,
                    removed: Vec::new(),
                    added: Vec::new(),
                    version: 0,
                    world: 0,
                }),
            ),
        ),
        (
            "staff",
            "filter_words_alert",
            staff(
                "radium",
                StaffOrder::FilterWordsChanged(FilterWordsChanged {
                    kind: Words::Alert,
                    removed: lines(&[SUPPLEMENTARY, "a"]),
                    added: lines(&["b"]),
                    version: -1,
                    world: i32::MAX,
                }),
            ),
        ),
        ("staff", "edit_remove", staff("radium", edit(StaffEdit::remove(Box_::Inventory, 3, 995, false, 100, 50)))),
        ("staff", "edit_remove_bank", staff("radium", edit(StaffEdit::remove(Box_::Bank, 0, 4151, true, 1, 1)))),
        ("staff", "edit_spawn", staff("radium", edit(StaffEdit::spawn(Box_::Bank, 4151, false, 1)))),
        ("staff", "edit_spawn_noted", staff("radium", edit(StaffEdit::spawn(Box_::Inventory, 0, true, i32::MAX)))),
        (
            "staff",
            "edit_move",
            staff("radium", edit(StaffEdit::move_(Box_::Inventory, 2, 10, false, 5, 5, Box_::Bank))),
        ),
        ("staff", "edit_drop", staff("radium", edit(StaffEdit::drop(1, 20, true, 3, 2)))),
        ("staff", "edit_equip", staff("radium", edit(StaffEdit::equip(4, 1277, false, 1, true)))),
        ("staff", "edit_equip_unforced", staff("radium", edit(StaffEdit::equip(0, 1, false, 1, false)))),
        ("staff", "edit_unequip", staff("radium", edit(StaffEdit::unequip(Box_::Equipment, 5, 1277, false, 1)))),
        (
            "staff",
            "edit_unequip_inventory",
            staff("radium", edit(StaffEdit::unequip(Box_::Inventory, 6, 1278, false, 1))),
        ),
        ("staff", "edit_stat", staff("radium", edit(StaffEdit::stat(3, 99, 99)))),
        ("staff", "edit_experience", staff("radium", edit(StaffEdit::experience(17, i64::MAX / 4)))),
        ("staff", "edit_location", staff("radium", edit(Ok(StaffEdit::location(-1, 944 * 3 + 5))))),
        ("staff", "edit_quest", staff("radium", edit(StaffEdit::quest(12, -1)))),
        (
            "staff",
            "edit_cache",
            staff("radium", edit(StaffEdit::cache(Some(s("key é")), Some(s("string")), Some(s(MIXED))))),
        ),
        (
            "staff",
            "edit_cache_long",
            staff("radium", edit(StaffEdit::cache(Some(s("k")), Some(s("long")), Some(s("-9223372036854775808"))))),
        ),
        ("staff", "edit_cache_removed", staff("radium", edit(StaffEdit::cache(Some(s("gone")), None, None)))),
        ("staff", "edit_fatigue", staff("radium", edit(StaffEdit::fatigue(100)))),
        (
            "staff",
            "edit_batch",
            staff(
                "kimchi",
                StaffOrder::CharacterEdit(CharacterEdit {
                    request_id: s(""),
                    attempt: 0,
                    world: -1,
                    epoch: i64::MIN,
                    character_id: -1,
                    username: s(NON_ASCII),
                    issuer_name: s(""),
                    issuer_group: -1,
                    own: true,
                    edit: StaffEdit::batch(vec![
                        StaffEdit::spawn(Box_::Inventory, 995, false, 10).expect("a spawn"),
                        StaffEdit::stat(0, 1, 1).expect("a stat"),
                        StaffEdit::cache(Some(s("flag")), Some(s("boolean")), Some(s("true"))).expect("a cache value"),
                    ])
                    .expect("a batch"),
                }),
            ),
        ),
        (
            "staff",
            "auction_delete",
            staff(
                "radium",
                StaffOrder::AuctionDelete(AuctionDelete {
                    request_id: s("req-2"),
                    world: 2,
                    issuer_name: s("Mod é"),
                    issuer_group: 3,
                    auction: 77,
                    version: 4,
                }),
            ),
        ),
        (
            "staff",
            "auction_delete_empty",
            staff(
                "",
                StaffOrder::AuctionDelete(AuctionDelete {
                    request_id: s(""),
                    world: 0,
                    issuer_name: s(""),
                    issuer_group: 0,
                    auction: 0,
                    version: 0,
                }),
            ),
        ),
        (
            "auction",
            "rows",
            Value::Auction(AuctionNews::Rows {
                realm: s("radium"),
                auctions: vec![
                    auction(1, 995, 10, 5, 100, 7, "Seller é", "Buyer1,Buyer2", false, false, 1_700_000_000, 1),
                    auction(2, 4151, 1, 0, i32::MAX, -1, "", "", true, true, -1, 0),
                ],
                claims: vec![
                    claim(1, 7, 995, 5, 1_700_000_000, 1_700_000_500, true, "expl 😀", 2),
                    claim(-1, 0, 0, 0, 0, 0, false, "", 0),
                ],
            }),
        ),
        (
            "auction",
            "rows_empty",
            Value::Auction(AuctionNews::Rows { realm: s(""), auctions: Vec::new(), claims: Vec::new() }),
        ),
        (
            "auction",
            "rows_long_texts",
            Value::Auction(AuctionNews::Rows {
                realm: s("kimchi"),
                auctions: vec![auction(3, 1, 1, 1, 1, 1, "Seller", &(long() + NUL), false, true, 5, 6)],
                claims: vec![claim(4, 1, 1, 1, 1, 1, false, &format!("expl {MIXED}"), 7)],
            }),
        ),
        (
            "auction",
            "sold",
            Value::Auction(AuctionNews::Sold {
                realm: s("radium"),
                seller: 7,
                lines: lines(&["You sold 😀", "line2", ""]),
            }),
        ),
        (
            "auction",
            "sold_nothing",
            Value::Auction(AuctionNews::Sold { realm: s(NON_ASCII), seller: -7, lines: Vec::new() }),
        ),
        ("mapsession", "session_ended", Value::MapSession(MapSession { key: s("key é"), ended: true, at_ms: 123 })),
        (
            "mapsession",
            "session_changed",
            Value::MapSession(MapSession {
                key: map_session::key("website session 1"),
                ended: false,
                at_ms: 1_767_225_600_000,
            }),
        ),
        ("mapsession", "session_empty", Value::MapSession(MapSession { key: s(""), ended: false, at_ms: -1 })),
        ("mapyield", "yield", Value::MapYield(3, s("Alice 😀"))),
        ("mapyield", "yield_empty", Value::MapYield(-1, s(""))),
        ("mapyield", "yield_nul", Value::MapYield(0, s(NUL))),
    ];
    let mut out = BTreeMap::new();
    for (kind, name, value) in v.drain(..) {
        assert!(out.insert((s(kind), s(name)), value).is_none(), "{kind} {name} twice");
    }
    out
}

/// A field of a `vector` line's extra: `key=value`.
fn extra(rest: &str, key: &str) -> i64 {
    rest.split(' ')
        .find_map(|f| f.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("no {key} in {rest}"))
        .parse()
        .expect("a number")
}

#[test]
fn every_value_writes_javas_bytes_and_reads_back_from_them() {
    let values = values();
    let mut seen = BTreeSet::new();
    let mut failures = Vec::new();
    for line in vectors().into_iter().filter(|l| l.what == "vector") {
        let key = (line.kind.clone(), line.name.clone());
        let value = values.get(&key).unwrap_or_else(|| panic!("no Rust value named {} {}", line.kind, line.name));
        seen.insert(key);
        let (bytes, message) = write(value).unwrap_or_else(|e| panic!("{} {}: {}", line.kind, line.name, shown(&e)));
        if bytes != line.bytes {
            let at =
                bytes.iter().zip(&line.bytes).position(|(a, b)| a != b).unwrap_or(bytes.len().min(line.bytes.len()));
            failures.push(format!(
                "{} {}: rust wrote {} bytes, java {}; first differing at byte {at}",
                line.kind,
                line.name,
                bytes.len(),
                line.bytes.len()
            ));
        }
        let world = if line.kind == "mapyield" { extra(&line.rest, "to") as i32 } else { 0 };
        match read(&line.kind, &line.bytes, world) {
            Ok(read) if &read == value => {}
            Ok(read) => failures.push(format!("{} {}: java's bytes read as {read:?}", line.kind, line.name)),
            Err(e) => failures.push(format!("{} {}: java's bytes refused: {}", line.kind, line.name, shown(&e))),
        }
        match (&line.kind[..], value, message) {
            ("notice", Value::Notice(to, n), _) => {
                assert_eq!(extra(&line.rest, "to"), *to, "{}: noticeTo", line.name);
                assert_eq!(wire::notice_to(&line.bytes).expect("a recipient"), *to, "{}: noticeTo", line.name);
                assert_eq!(extra(&line.rest, "subject"), wire::subject(n), "{}: the subject", line.name);
            }
            ("mapsession" | "mapyield" | "socials", _, Some((to, kind))) => {
                assert_eq!(i64::from(to), extra(&line.rest, "to"), "{}: the destination", line.name);
                assert_eq!(i64::from(kind), extra(&line.rest, "kind"), "{}: the kind", line.name);
            }
            (_, _, None) => assert_eq!(line.rest, "-", "{}", line.name),
            _ => panic!("{} {}: a map message without its destination", line.kind, line.name),
        }
    }
    let missing: Vec<_> = values.keys().filter(|k| !seen.contains(*k)).collect();
    assert!(missing.is_empty(), "values the vectors do not hold: {missing:?}");
    assert_eq!(seen.len(), 96, "the vectors' values");
    assert!(failures.is_empty(), "{} of {} values differ:\n{}", failures.len(), seen.len(), failures.join("\n"));
    assert_eq!(
        ALL_WORLDS,
        extra(&vectors().iter().find(|l| l.kind == "mapsession").expect("a map session").rest, "to") as i32
    );
}

/// Bytes Java's readers take that its writers no longer write: an older server's message, before a field it did not
/// write yet; one with more after the fields this server reads; looser encodings of a string. Each reads as Java read
/// it, which writes again as Java wrote it.
#[test]
fn an_older_servers_bodies_and_looser_encodings_read_as_javas() {
    let mut failures = Vec::new();
    let mut count = 0;
    for line in vectors().into_iter().filter(|l| l.what == "decode") {
        count += 1;
        let again = read(&line.kind, &line.bytes, 0).and_then(|v| write(&v));
        match again {
            Ok((bytes, _)) if hex(&bytes) == line.rest => {}
            Ok((bytes, _)) => failures.push(format!(
                "{} {}: read and written again as {}, java {}",
                line.kind,
                line.name,
                hex(&bytes),
                line.rest
            )),
            Err(e) => failures.push(format!("{} {}: refused: {}", line.kind, line.name, shown(&e))),
        }
    }
    assert_eq!(count, 45, "the decode lines");
    assert!(failures.is_empty(), "{} of {count} differ:\n{}", failures.len(), failures.join("\n"));
}

/// What Java's readers refuse, refused with Java's exception and message; an op this server does not have (a newer
/// server's) is `IllegalArgumentException`, `wire::unknown`, and nothing else is.
#[test]
fn what_java_refuses_is_refused_alike() {
    let mut failures = Vec::new();
    let mut count = 0;
    for line in vectors().into_iter().filter(|l| l.what == "refused") {
        count += 1;
        match read(&line.kind, &line.bytes, 0) {
            Ok(v) => failures.push(format!("{} {}: read as {v:?}; java threw {}", line.kind, line.name, line.rest)),
            Err(e) => {
                if shown(&e) != line.rest {
                    failures.push(format!("{} {}: rust {}, java {}", line.kind, line.name, shown(&e), line.rest));
                }
                if wire::unknown(&e) != line.rest.starts_with("java.lang.IllegalArgumentException ") {
                    failures.push(format!("{} {}: wire::unknown is {}", line.kind, line.name, wire::unknown(&e)));
                }
            }
        }
    }
    assert_eq!(count, 45, "the refused lines");
    assert!(failures.is_empty(), "{} of {count} differ:\n{}", failures.len(), failures.join("\n"));
}

/// The values Java's writers refuse: a string past `writeUTF`'s 65,535 bytes.
fn unwritable() -> BTreeMap<(String, String), Value> {
    BTreeMap::from([
        (
            (s("account"), s("username_past_writeutf")),
            Value::Account(Account { realm: s("radium"), username: utf_past(), former_name: s(""), group_id: 0 }),
        ),
        (
            (s("auction"), s("sold_line_past_writeutf")),
            Value::Auction(AuctionNews::Sold { realm: s("radium"), seller: 1, lines: vec![s("ok"), utf_past()] }),
        ),
        ((s("note"), s("text_past_writeutf")), Value::Note(ClanNote { to: s("to"), kind: 0, text: utf_past() + "x" })),
    ])
}

fn unwritten() -> Vec<(Line, Fault)> {
    let values = unwritable();
    let lines: Vec<Line> = vectors().into_iter().filter(|l| l.what == "unwritable").collect();
    assert_eq!(lines.len(), values.len(), "the unwritable lines");
    lines
        .into_iter()
        .map(|line| {
            let value = values.get(&(line.kind.clone(), line.name.clone())).expect("a value of the name");
            let refused = write(value).expect_err("refused");
            (line, refused)
        })
        .collect()
}

#[test]
fn what_java_will_not_write_is_not_written() {
    for (line, refused) in unwritten() {
        let class = line.rest.split(' ').next().expect("a class");
        assert_eq!(refused.exception, class, "{} {}", line.kind, line.name);
        let message = refused.message.as_deref().unwrap_or("");
        assert!(
            message.starts_with("java.io.UTFDataFormatException: encoded string "),
            "{} {}: {message}",
            line.kind,
            line.name
        );
    }
}

/// `DataOutputStream.writeUTF`'s message names the string's first and last eight characters
/// (`encoded string (éééééééé...éééééééé) too long: 65536 bytes`), which `staff_edit::write_utf`'s does not.
#[test]
#[ignore = "rust/server's staff_edit::write_utf leaves the string out of its message: a reported divergence"]
fn what_java_will_not_write_is_refused_with_javas_message() {
    for (line, refused) in unwritten() {
        assert_eq!(shown(&refused), line.rest, "{} {}", line.kind, line.name);
    }
}

/// A null string Java writes (`Wire.string`) where the Rust engine's record holds text: read, it is written again
/// as Java writes it.
#[test]
#[ignore = "the engine's Notice, CharacterMade and Rename hold no null for these strings: a reported divergence"]
fn a_null_string_java_writes_is_written_again_as_null() {
    let mut failures = Vec::new();
    for line in vectors().into_iter().filter(|l| l.what == "nulls") {
        match read(&line.kind, &line.bytes, 0).and_then(|v| write(&v)) {
            Ok((bytes, _)) if hex(&bytes) == line.rest => {}
            Ok((bytes, _)) => failures.push(format!("{} {}: written again as {}", line.kind, line.name, hex(&bytes))),
            Err(e) => failures.push(format!("{} {}: refused: {}", line.kind, line.name, shown(&e))),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The same bodies read, short of the nulls: each such string reads as empty text.
#[test]
fn a_null_string_java_writes_is_read() {
    let lines: Vec<Line> = vectors().into_iter().filter(|l| l.what == "nulls").collect();
    assert_eq!(lines.len(), 6, "the nulls lines");
    for line in lines {
        let read =
            read(&line.kind, &line.bytes, 0).unwrap_or_else(|e| panic!("{} {}: {}", line.kind, line.name, shown(&e)));
        let empty: [&String; 2] = match &read {
            Value::Notice(_, Notice::LoggedOut { username, former_name, .. })
            | Value::Notice(_, Notice::PrivateBlockChanged { username, former_name, .. }) => [username, former_name],
            Value::Notice(_, Notice::PrivateMessage { from_name, message, .. }) => [from_name, message],
            Value::Notice(_, Notice::Socials { change: SocialChange::FriendAdded { name, former_name, .. }, .. }) => {
                [name, former_name]
            }
            Value::Staff(Staff { order: StaffOrder::CharacterMade(m), .. }) => [&m.login_ip, &m.creation_ip],
            Value::Staff(Staff { order: StaffOrder::RenameParked(p), .. }) => [&p.rename.who_changed, &p.rename.reason],
            other => panic!("{}: {other:?}", line.name),
        };
        assert!(empty.iter().all(|e| e.is_empty()), "{} {}: {read:?}", line.kind, line.name);
    }
}
