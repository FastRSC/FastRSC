//! A client is sent no more friends or ignores than its family's lists hold, the rest kept stored, and nothing about a
//! name it was not sent: a deliberate deviation (design §2, U259). Each player's client is modelled as its packet
//! handlers keep the lists, and panics past their lengths as the client throws. Needs the data root.

mod support;

use fastrsc_prelogin::usernames::{hash_to_username, username_to_hash};
use fastrsc_server::fault::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::persist::character_store::Account;
use fastrsc_server::player::friends;
use fastrsc_server::player::packets::{Cx, NotBuilt, Packets};
use fastrsc_server::protocol::client_profile::{ClientProfile, Family, LoginLimits};
use fastrsc_server::protocol::codecs::Framing;
use fastrsc_server::protocol::generator::Generator;
use fastrsc_server::protocol::inbound::Op;
use fastrsc_server::protocol::outbound::{FriendUpdate, Outbound};
use fastrsc_server::protocol::outbox::Outbox;
use fastrsc_server::rng::Streams;
use fastrsc_server::social::backbone::{self, LocalBackbone};
use fastrsc_server::social::notice::{Notice, SocialChange};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

/// The versions of every family's list lengths: 50 and 50, 100 and 50, 200 and 50, 200 and 100, and the custom client.
const VERSIONS: [i32; 9] = [38, 69, 115, 177, 196, 199, 203, 235, 10010];

/// What the modelled client holds, and what it was sent since the last look.
#[derive(Default)]
struct Held {
    friends: Vec<i64>,
    ignores: Vec<i64>,
    sent: Vec<Outbound>,
}

/// A client of `profile`'s family as its handlers keep the lists, as its generator: a whole friend list in place of
/// its own where it takes one, else each update kept, a name it lacks added at the end unless the update is a rename
/// it applies itself; an ignore list in place of its own, a rename applied to the old name it holds.
struct Client {
    profile: ClientProfile,
    held: Rc<RefCell<Held>>,
}

fn add(list: &mut Vec<i64>, hash: i64, length: i32) {
    assert!((list.len() as i32) < length, "the client's list of {length} is written past");
    list.push(hash);
}

fn update(profile: &ClientProfile, friends: &mut Vec<i64>, u: &FriendUpdate) {
    let rename = profile.friend_renames && (u.online_status & 1) != 0;
    let key = username_to_hash(if rename { &u.former_name } else { &u.name });
    match friends.iter().position(|h| *h == key) {
        Some(i) => friends[i] = username_to_hash(&u.name),
        None if !rename => add(friends, username_to_hash(&u.name), profile.max_friends),
        None => {}
    }
}

impl Generator for Client {
    fn opcode(&self, p: &Outbound) -> i32 {
        p.opcode()
    }

    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn write(&self, _p: &Outbound, _o: &mut Outbox) -> Result<bool, Fault> {
        Ok(false)
    }

    fn send(&self, p: &Outbound, _o: &mut Outbox) -> Result<(), Fault> {
        let mut held = self.held.borrow_mut();
        held.sent.push(p.clone());
        match p {
            Outbound::FriendList(l) => {
                if self.profile.friend_list_whole {
                    held.friends.clear();
                }
                for u in &l.friends {
                    update(&self.profile, &mut held.friends, u);
                }
            }
            Outbound::FriendUpdate(u) => update(&self.profile, &mut held.friends, u),
            Outbound::IgnoreList(l) => {
                held.ignores.clear();
                for name in &l.names {
                    add(&mut held.ignores, username_to_hash(name), self.profile.max_ignore);
                }
            }
            Outbound::IgnoreRenamed(r) => {
                let former = username_to_hash(&r.former_name);
                if let Some(i) = held.ignores.iter().position(|h| *h == former)
                    && self.profile.friend_renames
                {
                    held.ignores[i] = username_to_hash(&r.name);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn friend_name(i: usize) -> String {
    format!("friend{i}")
}

fn ignore_name(i: usize) -> String {
    format!("ignored{i}")
}

/// One world's socials with one player online, whose client is modelled.
struct Setup {
    world: GameWorld,
    packets: Packets,
    p: PlayerId,
    held: Rc<RefCell<Held>>,
}

impl Setup {
    fn new(version: i32, friend_count: usize, ignore_count: usize) -> Option<Setup> {
        let data_root = support::common::data_root()?;
        let overrides = BTreeMap::from([("want_global_friend".to_string(), "false".to_string())]);
        let loaded = fastrsc_server::boot::load(&data_root, "uranium.conf", &overrides).expect("the conf loads");
        let tick = loaded.config.game.game_tick;
        let mut world =
            GameWorld::new(loaded.config, loaded.image, Streams::seeded(support::SEED), support::CLOCK_ORIGIN, tick);
        let packets = Packets {
            security_change_millis: 0,
            password_changes: true,
            test_capability: true,
            keys: Arc::new(loaded.keys),
            jag_words: fastrsc_server::protocol::JagWords::load(&data_root),
            relabel_misses: Default::default(),
        };
        world.social.backbone = Box::new(LocalBackbone::new(Vec::new()));
        let prayers = world.image.definitions.prayers.len();
        let mut q = Player::new("lister".to_string(), username_to_hash("lister"), world.skills.count(), prayers);
        let profile = ClientProfile::of(version, LoginLimits::NONE, false).expect("a client's version");
        let held = Rc::new(RefCell::new(Held::default()));
        q.out.plain(Framing::Custom, Rc::new(Client { profile: profile.clone(), held: held.clone() }));
        q.profile = Rc::new(profile);
        q.client_version = version;
        q.group_id = 10;
        for i in 0..friend_count {
            q.friends.insert(username_to_hash(&friend_name(i)), friend_name(i));
            q.friend_former_names.insert(username_to_hash(&friend_name(i)), String::new());
        }
        for i in 0..ignore_count {
            q.ignores.push(username_to_hash(&ignore_name(i)));
            q.ignore_former_hashes.insert(username_to_hash(&ignore_name(i)), 0);
        }
        let p = world.make_player(q);
        world.hold_player(p);
        let mut s = Setup { world, packets, p, held };
        s.admit(p, 1);
        friends::new_client(s.world.player_mut(p));
        world_entry::send_friend_list(&mut s.world, p, &mut friends::SocialSeams).expect("the login's friends");
        world_entry::send_ignore_list(&mut s.world, p).expect("the login's ignores");
        Some(s)
    }

    fn admit(&mut self, p: PlayerId, index: usize) {
        let world = &mut self.world;
        world.player_mut(p).logged_in = true;
        world.roster.put(&mut world.players, p, index).expect("a slot");
        friends::entered(world, p).expect("entered");
    }

    fn player(&self) -> &Player {
        self.world.player(self.p)
    }

    fn stored(&self) -> Vec<i64> {
        self.player().friends.keys().copied().collect()
    }

    fn client_friends(&self) -> Vec<i64> {
        self.held.borrow().friends.clone()
    }

    fn client_ignores(&self) -> Vec<i64> {
        self.held.borrow().ignores.clone()
    }

    /// The packets sent since the last look.
    fn taken(&self) -> Vec<Outbound> {
        std::mem::take(&mut self.held.borrow_mut().sent)
    }

    fn handle(&mut self, op: Op, name: &str) {
        let mut seams = NotBuilt;
        let mut cx = Cx { packets: &self.packets, seams: &mut seams };
        friends::handle(&mut self.world, self.p, op, name, &mut cx).expect("the packet");
    }

    fn notice(&mut self, n: Notice) {
        friends::everyone(&mut self.world, &n).expect("the notice");
    }

    fn holds_what_the_server_says(&self) {
        let player = self.player();
        let held = self.held.borrow();
        assert!(held.friends.len() as i32 <= player.profile.max_friends, "friends within the client's list");
        assert!(held.ignores.len() as i32 <= player.profile.max_ignore, "ignores within the client's list");
        let shown = player.shown_friends.clone().expect("a list sent");
        assert_eq!(shown, held.friends.iter().copied().collect::<BTreeSet<_>>(), "the friends the client holds");
        assert_eq!(shown.len(), held.friends.len(), "no friend twice");
    }
}

fn updates(sent: &[Outbound]) -> usize {
    sent.iter().filter(|o| matches!(o, Outbound::FriendUpdate(_))).count()
}

#[test]
fn a_long_list_logs_in_as_each_client_holds_it() {
    for version in VERSIONS {
        let Some(s) = Setup::new(version, 200, 150) else { return };
        let (friends, ignores) = (s.player().profile.max_friends as usize, s.player().profile.max_ignore as usize);
        assert_eq!(
            s.stored()[..friends].to_vec(),
            s.client_friends(),
            "{version}: the first friends in the stored order"
        );
        let first: Vec<i64> = s.player().ignores.iter().take(ignores).copied().collect();
        assert_eq!(first, s.client_ignores(), "{version}: the first ignores");
        assert_eq!(200, s.player().friends.len(), "{version}: every friend stays stored");
        assert_eq!(150, s.player().ignores.len(), "{version}: every ignore stays stored");
        assert!(
            s.player().ignores.contains(username_to_hash(&ignore_name(149))),
            "{version}: an ignore not sent still ignores"
        );
        s.holds_what_the_server_says();
    }
}

#[test]
fn lists_under_the_cap_are_sent_whole_and_updated_as_before() {
    for version in VERSIONS {
        let profile = ClientProfile::of(version, LoginLimits::NONE, false).expect("a version");
        let friends = profile.max_friends as usize - 1;
        let Some(mut s) = Setup::new(version, friends, profile.max_ignore as usize - 1) else { return };
        assert_eq!(s.stored(), s.client_friends(), "{version}: every friend");
        let all: Vec<i64> = s.player().ignores.iter().copied().collect();
        assert_eq!(all, s.client_ignores(), "{version}: every ignore");
        let lists: Vec<_> = s
            .taken()
            .into_iter()
            .filter_map(|o| if let Outbound::FriendList(l) = o { Some(l) } else { None })
            .collect();
        assert_eq!(1, lists.len());
        assert_eq!(friends, lists[0].friends.len());
        for i in (0..friends).step_by(17) {
            let n = Notice::LoggedOut {
                username_hash: username_to_hash(&friend_name(i)),
                username: friend_name(i),
                former_name: String::new(),
            };
            s.notice(n);
            assert_eq!(1, updates(&s.taken()), "{version}: the update of a friend held");
        }
        s.world.social.backbone.put(Account {
            username: "Newcomer".to_string(),
            former_name: String::new(),
            group_id: 10,
        });
        s.handle(Op::SocialAddFriend, "Newcomer");
        assert!(s.client_friends().contains(&username_to_hash("Newcomer")), "{version}: a friend added fills the list");
        s.holds_what_the_server_says();
    }
}

#[test]
fn no_update_is_sent_about_a_friend_the_client_lacks() {
    for version in [38, 177, 10010] {
        let Some(mut s) = Setup::new(version, 210, 0) else { return };
        s.taken();
        let hidden = *s.stored().last().expect("friends");
        let name = s.player().friends[&hidden].clone();
        assert!(!s.client_friends().contains(&hidden));
        s.notice(Notice::LoggedOut { username_hash: hidden, username: name.clone(), former_name: String::new() });
        s.notice(Notice::PrivateBlockChanged {
            username_hash: hidden,
            username: name,
            former_name: String::new(),
            index: 7,
        });
        assert_eq!(0, updates(&s.taken()), "{version}: nothing about a friend not held");
        let held = s.stored()[0];
        let name = s.player().friends[&held].clone();
        s.notice(Notice::LoggedOut { username_hash: held, username: name, former_name: String::new() });
        assert_eq!(1, updates(&s.taken()), "{version}: a friend held is updated");
        s.holds_what_the_server_says();
    }
}

#[test]
fn a_remove_makes_room_for_the_first_stored_friend_the_client_lacks() {
    for version in [38, 177, 235, 10010] {
        let Some(mut s) = Setup::new(version, 210, 0) else { return };
        let length = s.player().profile.max_friends as usize;
        let next = s.stored()[length];
        let gone = s.client_friends()[3];
        s.taken();
        s.held.borrow_mut().friends.retain(|h| *h != gone);
        let name = s.player().friends[&gone].clone();
        s.handle(Op::SocialRemoveFriend, &name);
        assert_eq!(length, s.client_friends().len(), "{version}: the room is filled");
        assert!(s.client_friends().contains(&next), "{version}: by the first stored friend it lacked");
        let sent = s.taken();
        assert_eq!(1, sent.len(), "{version}: one packet: {sent:?}");
        let whole = matches!(sent[0], Outbound::FriendList(_));
        assert_eq!(s.player().profile.friend_list_whole, whole, "{version}: {sent:?}");
        s.holds_what_the_server_says();
    }
}

#[test]
fn a_rename_is_sent_only_for_a_friend_the_client_holds() {
    for version in [38, 177, 235, 10010] {
        let Some(mut s) = Setup::new(version, 210, 0) else { return };
        s.taken();
        let hidden = *s.stored().last().expect("friends");
        let former = s.player().friends[&hidden].clone();
        friends::renamed(&mut s.world, &former, "renamedhid", false).expect("renamed");
        assert!(
            s.player().friends.contains_key(&username_to_hash("renamedhid")),
            "{version}: stored under its new name"
        );
        let sent = s.taken();
        assert!(
            !sent.iter().any(|o| matches!(o, Outbound::FriendUpdate(_) | Outbound::FriendList(_))),
            "{version}: nothing of a friend not held: {sent:?}"
        );
        let held = s.client_friends()[5];
        let former = s.player().friends[&held].clone();
        friends::renamed(&mut s.world, &former, "renamedheld", false).expect("renamed");
        assert!(
            s.client_friends().contains(&username_to_hash("renamedheld")),
            "{version}: the client holds the new name"
        );
        s.holds_what_the_server_says();
    }
}

#[test]
fn ignores_past_the_cap_stay_ignored_and_their_renames_are_not_sent() {
    for version in [38, 177, 235, 10010] {
        let Some(mut s) = Setup::new(version, 0, 150) else { return };
        let length = s.player().profile.max_ignore as usize;
        s.taken();
        friends::renamed(&mut s.world, &ignore_name(149), "ignorednew", false).expect("renamed");
        assert!(s.player().ignores.contains(username_to_hash("ignorednew")), "{version}: still ignored");
        let renames = |sent: &[Outbound]| sent.iter().filter(|o| matches!(o, Outbound::IgnoreRenamed(_))).count();
        assert_eq!(0, renames(&s.taken()), "{version}: no rename of an ignore not held");
        friends::renamed(&mut s.world, &ignore_name(0), "ignoredone", false).expect("renamed");
        assert_eq!(1, renames(&s.taken()), "{version}: a held ignore's rename");
        assert_eq!(length, s.client_ignores().len(), "{version}");
        s.handle(Op::SocialAddDelayedIgnore, "latecomer");
        assert_eq!(length, s.client_ignores().len(), "{version}: a list past the cap refuses another");
    }
}

#[test]
fn private_messages_reach_and_leave_friends_the_client_lacks() {
    let Some(mut s) = Setup::new(177, 210, 0) else { return };
    let hidden = *s.stored().last().expect("friends");
    let name = s.player().friends[&hidden].clone();
    assert!(!s.client_friends().contains(&hidden));
    let prayers = s.world.image.definitions.prayers.len();
    let other = Player::new(name.clone(), hidden, s.world.skills.count(), prayers);
    let other = s.world.make_player(other);
    s.world.hold_player(other);
    s.admit(other, 2);
    let peer = backbone::online(&s.world, hidden).expect("the friend is online");
    assert_eq!(
        friends::Delivery::Delivered,
        friends::delivery(&s.world, s.p, &peer),
        "a message to a friend not held goes"
    );
    s.taken();
    s.notice(Notice::PrivateMessage {
        from: hidden,
        from_name: name,
        from_icon: 0,
        message: "hello".to_string(),
        from_icon_authentic: 0,
        from_world: 1,
    });
    let sent = s.taken();
    assert_eq!(
        1,
        sent.iter().filter(|o| matches!(o, Outbound::PrivateMessage(_))).count(),
        "a message from a friend not held arrives"
    );
    s.holds_what_the_server_says();
}

/// A small seeded generator, so each run takes the same steps.
struct Steps(u64);

impl Steps {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

/// Whatever a script does, in any order: friends added from another realm's session, removed by the client or there,
/// renamed, logging out, a full list's refusals and ignores added and renamed, the client holds no more than its
/// lists' lengths and the friends the server says it holds.
#[test]
fn no_sequence_of_changes_passes_the_clients_lists() {
    for version in [38, 177, 199, 235, 10010] {
        let Some(mut s) = Setup::new(version, 180, 90) else { return };
        let mut r = Steps(version as u64);
        let mut fresh = 0;
        let mut name = || {
            fresh += 1;
            format!("fresh{fresh}")
        };
        for _ in 0..600 {
            let stored = s.stored();
            let any = if stored.is_empty() { username_to_hash("nobody") } else { stored[r.below(stored.len())] };
            let own = s.player().username_hash;
            match r.below(9) {
                0 | 1 => {
                    let n = name();
                    let change =
                        SocialChange::FriendAdded { hash: username_to_hash(&n), name: n, former_name: String::new() };
                    s.notice(Notice::Socials { username_hash: own, change });
                }
                2 => {
                    let held = s.client_friends();
                    if !held.is_empty() {
                        let gone = held[r.below(held.len())];
                        s.held.borrow_mut().friends.retain(|h| *h != gone);
                        s.handle(Op::SocialRemoveFriend, &hash_to_username(gone));
                    }
                }
                3 => {
                    if !s.client_friends().contains(&any) {
                        s.handle(Op::SocialRemoveFriend, &hash_to_username(any));
                    }
                }
                4 => {
                    s.notice(Notice::Socials { username_hash: own, change: SocialChange::FriendRemoved { hash: any } })
                }
                5 => {
                    if let Some(former) = s.player().friends.get(&any).cloned() {
                        let released = r.below(2) == 0;
                        friends::renamed(&mut s.world, &former, &name(), released).expect("renamed");
                    }
                }
                6 => s.notice(Notice::LoggedOut {
                    username_hash: any,
                    username: hash_to_username(any),
                    former_name: String::new(),
                }),
                7 => {
                    let n = name();
                    s.world.social.backbone.put(Account {
                        username: n.clone(),
                        former_name: String::new(),
                        group_id: 10,
                    });
                    s.handle(Op::SocialAddFriend, &n);
                }
                _ => {
                    let n = name();
                    let change = SocialChange::IgnoreAdded { hash: username_to_hash(&n), former_hash: 0 };
                    s.notice(Notice::Socials { username_hash: own, change });
                    let ignores: Vec<i64> = s.player().ignores.iter().copied().collect();
                    if !ignores.is_empty() {
                        let ignored = ignores[r.below(ignores.len())];
                        friends::renamed(&mut s.world, &hash_to_username(ignored), &name(), false).expect("renamed");
                    }
                }
            }
            s.holds_what_the_server_says();
        }
    }
}

#[test]
fn every_familys_lists_are_its_clients_arrays() {
    let lengths = [
        (38, 50, 50),
        (69, 50, 50),
        (115, 100, 50),
        (140, 100, 50),
        (177, 100, 50),
        (196, 200, 50),
        (198, 200, 50),
        (199, 200, 50),
        (201, 200, 100),
        (202, 200, 100),
        (203, 200, 100),
        (235, 200, 100),
        (10010, 200, 100),
    ];
    for (version, friends, ignores) in lengths {
        let p = ClientProfile::of(version, LoginLimits::NONE, false).expect("a version");
        assert_eq!(friends, p.max_friends, "{version}'s friends");
        assert_eq!(ignores, p.max_ignore, "{version}'s ignores");
        assert_eq!(version == 235 || version == 10010, !p.friend_list_whole, "{version}: a list sent as updates");
    }
}
