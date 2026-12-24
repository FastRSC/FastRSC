//! `UsersTest`: users (docs/2026-11-27-users-and-accounts.md) on a deployment's database: a provider's first sign-in
//! makes the user and later ones find it; a new account's name follows registration's rules, free across the deployment
//! and of every former name; the creation bucket holds against creates at once, refills and outlives a restart, the
//! operator's tools outside it; an admin sets the online limit; the game password is the user's and every account's; a
//! change of any account's rank or ban is the user's, every account's version moved on; and every staff action on a
//! user is a staff row, lookups included, refused below the capability. A user's state is every account of theirs,
//! a deliberate deviation (design §2, D-user-state).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod users_kit;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Barrier};

use fastrsc_admin::accounts::{MapPolicy, Refusal};
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::staff_reads::DELETED;
use fastrsc_admin::users::{By, OnlineLimit, Proved, STEP_UP_MS, SignedIn, Users};
use fastrsc_server::login::passwords;
use fastrsc_server::staff::staff_rules::Capability;
use users_kit::{Kit, refused, run, sign_in, wall};

const PASSWORD: &str = "hunter22";

fn discord(users: &Users, subject: &str, name: &str) -> SignedIn {
    users.sign_in(&Proved::of("discord", subject, name, &format!("{name} Display"), "abc123")).expect("the sign-in")
}

fn check(plain: &str, hash: &str) -> bool {
    passwords::check(plain, "", hash).expect("a stored password")
}

fn staff(k: &Kit, account: &str, peer: &str) -> StaffActor {
    let policy = MapPolicy::of(true);
    let token = sign_in(&k.accounts, account, peer, "", &policy).token;
    k.accounts.staff_actor(token.as_deref(), Some(peer), &policy).expect("a staff member")
}

fn too_soon<T: std::fmt::Debug>(r: Result<T, fastrsc_admin::accounts::Error>) -> i64 {
    match r {
        Err(fastrsc_admin::accounts::Error::Refused(r)) if r.at_ms().is_some() => {
            assert_eq!(Refusal::Forbidden, r.kind());
            r.at_ms().expect("a time")
        }
        other => panic!("TooSoon expected: {other:?}"),
    }
}

#[test]
fn a_first_sign_in_makes_the_user_and_later_ones_find_it_with_the_names_brought_up_to_date() {
    run("users test", wall(), |k| {
        let users = k.users();
        let first = discord(users, "1001", "wren");
        assert!(first.made);
        let again = users.sign_in(&Proved::of("discord", "1001", "wren2", "Wren Two", "")).expect("again");
        assert!(!again.made);
        assert_eq!(first.user, again.user);
        assert_eq!(first.login, again.login);
        let u = users.user(first.user).expect("the user");
        assert_eq!("wren Display", u.label, "the label is the first sign-in's display name");
        assert_eq!("wren2 Wren Two", format!("{} {}", u.logins[0].username, u.logins[0].display_name));
        assert_eq!(10, u.rank);
        assert_eq!(
            vec![""],
            k.query(&format!("SELECT password FROM users WHERE id = {}", first.user)),
            "no game password"
        );
        assert_eq!(OnlineLimit { online: BTreeMap::new(), limit: 300, r#override: None }, u.online_limit);
        assert_eq!(0, u.next_create_ms, "a full creation bucket");
        assert_ne!(first.user, discord(users, "1002", "kestrel").user, "another subject is another user");
        assert_eq!(
            vec!["1 user_made"],
            k.query(&format!("SELECT count(*), min(action) FROM staff_actions WHERE user_id = {}", first.user))
        );
        assert_eq!(
            first.user,
            users
                .sign_in_making(&Proved::of("discord", "1001", "wren2", "Wren Two", ""), false)
                .expect("the sign-in")
                .expect("a user")
                .user,
            "a sign-in that may not make a user still finds one"
        );
        assert_eq!(
            None,
            users.sign_in_making(&Proved::of("discord", "1003", "new", "New", ""), false).expect("the sign-in"),
            "and makes none"
        );
        assert_eq!(vec!["0"], k.query("SELECT count(*) FROM user_logins WHERE subject = '1003'"));
    });
}

#[test]
fn first_sign_ins_of_one_subject_at_once_make_one_user() {
    run("users test", wall(), |k| {
        let users = k.users();
        let go = Barrier::new(8);
        let all: Vec<i64> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        go.wait();
                        discord(users, "2001", "racer").user
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().expect("a sign-in")).collect()
        });
        for user in &all {
            assert_eq!(all[0], *user);
        }
        assert_eq!(vec!["1"], k.query("SELECT count(*) FROM users"));
    });
}

#[test]
fn a_name_is_registrations_and_free_of_every_account_and_former_name() {
    run("users test", wall(), |k| {
        let users = k.users();
        let u = discord(users, "3001", "namer").user;
        let check = |n: &str| users.name_check(Some(n)).expect("the check");
        assert!(check("Fresh Name").available);
        assert_eq!(None, check("Fresh Name").code);
        assert_eq!(Some("length"), check("a").code.as_deref(), "too short, as registration's rule");
        assert_eq!(Some("not_allowed"), check("Mod Steve").code.as_deref(), "a staff prefix: the reserved names");
        assert_eq!(Some("length"), check(&"a".repeat(13)).code.as_deref(), "too long");
        assert_eq!(Some("characters"), check("a_b").code.as_deref());
        assert_eq!(Some("characters"), check(" ab").code.as_deref());
        assert!(!check("a").available);
        users.create_account(u, Some("Taken One"), Some("10.0.0.1")).expect("the account");
        let taken = check("taken one");
        assert!(!taken.available, "taken ignoring case");
        assert_eq!(Some("taken one is taken"), taken.reason.as_deref());
        assert_eq!(Some("taken"), taken.code.as_deref());
        k.accounts.rename("Taken One", "Renamed One", false, Some(""), "operator").expect("the rename");
        let former = check("Taken One");
        assert!(!former.available, "a former name is kept for its account, whose login by it still finds it");
        assert_eq!(Some("Taken One was another account's name, and is kept for it"), former.reason.as_deref());
        assert_eq!(Some("kept"), former.code.as_deref());
        refused(Refusal::Taken, users.create_account(u, Some("taken ONE"), Some("")));
        refused(Refusal::Rules, users.create_account(u, Some("Mod Steve"), Some("")));
    });
}

#[test]
fn creating_an_account_needs_a_login_while_the_policy_says_so() {
    run("users test", wall(), |k| {
        let users = k.users();
        let u = users.create(Some("nobody")).expect("the user");
        refused(Refusal::Forbidden, users.create_account(u, Some("Loginless"), Some("")));
        users.set_policy(None, Some(false), None, None).expect("the policy");
        assert_eq!("Loginless", users.create_account(u, Some("Loginless"), Some("")).expect("the account").name);
    });
}

/// The creation bucket: the policy's burst at once, then one back each refill, kept in the user's row so another
/// process (a restart of the website) finds it as it was; a name refused takes nothing from it; the operator's tools
/// make accounts outside it, and nothing caps how many a user owns.
#[test]
fn the_creation_bucket_bursts_refills_and_outlives_a_restart() {
    run("users test", wall(), |k| {
        let now = Arc::new(AtomicI64::new(1_800_000_000_000));
        let clock = {
            let now = now.clone();
            Arc::new(move || now.load(Ordering::SeqCst))
        };
        let paced_accounts = k.accounts_at(clock.clone());
        let paced = paced_accounts.users();
        let u = paced.sign_in(&Proved::of("discord", "4001", "hoarder", "Hoarder", "")).expect("the sign-in").user;
        k.users().set_policy(Some(1), None, Some(3), Some(600)).expect("the policy");
        paced.create_account(u, Some("Hoard One"), Some("")).expect("one");
        refused(Refusal::Taken, paced.create_account(u, Some("hoard one"), Some("")));
        paced.create_account(u, Some("Hoard Two"), Some("")).expect("two");
        paced.create_account(u, Some("Hoard Three"), Some("")).expect("three");
        let at = too_soon(paced.create_account(u, Some("Hoard Four"), Some("")));
        let t = now.load(Ordering::SeqCst);
        assert_eq!(t + 600_000, at, "three at once, then one more after a refill");
        assert_eq!(t + 600_000, paced.user(u).expect("the user").next_create_ms);

        let restarted_accounts = k.accounts_at(clock);
        let restarted = restarted_accounts.users();
        now.fetch_add(599_999, Ordering::SeqCst);
        too_soon(restarted.create_account(u, Some("Hoard Four"), Some("")));
        now.fetch_add(1, Ordering::SeqCst);
        assert_eq!(0, restarted.user(u).expect("the user").next_create_ms);
        restarted.create_account(u, Some("Hoard Four"), Some("")).expect("four");
        assert_eq!(
            now.load(Ordering::SeqCst) + 600_000,
            too_soon(restarted.create_account(u, Some("Hoard Five"), Some("")))
        );

        now.fetch_add(3 * 600_000, Ordering::SeqCst);
        for name in ["Hoard Five", "Hoard Six", "Hoard Seven"] {
            restarted.create_account(u, Some(name), Some("")).expect(name);
        }
        too_soon(restarted.create_account(u, Some("Hoard Eight"), Some("")));
        assert_eq!(
            "Hoard Eight",
            k.accounts.create_for(u, "Hoard Eight", "", false).expect("the operator's").username,
            "the operator's tools are outside it"
        );
        assert_eq!(
            8,
            paced.user(u).expect("the user").accounts.len(),
            "however many it owns, past its online limit of one too"
        );
    });
}

#[test]
fn an_admin_sets_the_online_limit_and_takes_it_back_to_the_default() {
    run("users test", wall(), |k| {
        let users = k.users();
        let u = discord(users, "4501", "limited").user;
        users.set_online_limit(None, u, Some(3)).expect("the limit");
        assert_eq!(
            OnlineLimit { online: BTreeMap::new(), limit: 3, r#override: Some(3) },
            users.user(u).expect("the user").online_limit
        );
        users.set_online_limit(None, u, None).expect("the default");
        users.set_policy(Some(7), None, None, None).expect("the policy");
        assert_eq!(
            OnlineLimit { online: BTreeMap::new(), limit: 7, r#override: None },
            users.user(u).expect("the user").online_limit,
            "back to the policy's default"
        );
        refused(Refusal::Rules, users.set_online_limit(None, u, Some(-1)));
    });
}

#[test]
fn creates_at_once_never_take_the_buckets_last_together() {
    run("users test", wall(), |k| {
        let users = k.users();
        let u = discord(users, "5001", "racer").user;
        users.set_policy(None, None, Some(3), Some(86_400)).expect("the policy");
        users.create_account(u, Some("Race Zero"), Some("")).expect("zero");
        let n = 12;
        let go = Barrier::new(n);
        let made: usize = std::thread::scope(|s| {
            let threads: Vec<_> = (0..n)
                .map(|i| {
                    let go = &go;
                    s.spawn(move || {
                        let name = format!("Race {}", (b'A' + i as u8) as char);
                        go.wait();
                        match users.create_account(u, Some(&name), Some("")) {
                            Ok(_) => true,
                            Err(e) => {
                                refused(Refusal::Forbidden, Err::<(), _>(e));
                                false
                            }
                        }
                    })
                })
                .collect();
            threads.into_iter().map(|t| usize::from(t.join().expect("a create"))).sum()
        });
        assert_eq!(2, made, "two of twelve at once empty a bucket of three that one was taken from");
        assert_eq!(
            vec!["3"],
            k.query(&format!("SELECT count(*) FROM accounts a JOIN users u ON u.id = a.user_id WHERE u.id = {u}"))
        );
    });
}

#[test]
fn the_game_password_is_the_users_and_every_accounts() {
    run("users test", wall(), |k| {
        let users = k.users();
        let u = discord(users, "6001", "pair").user;
        users.create_account(u, Some("Pair One"), Some("")).expect("one");
        users.create_account(u, Some("Pair Two"), Some("")).expect("two");
        refused(Refusal::Rules, k.accounts.set_password("Pair One", "abc"));
        refused(Refusal::Rules, k.accounts.set_password("Pair One", " abcd"));
        let before = k.query(&format!("SELECT version FROM accounts WHERE user_id = {u} ORDER BY id"));
        k.accounts.set_password("Pair Two", PASSWORD).expect("the password");
        let hash = k.query(&format!("SELECT password FROM users WHERE id = {u}")).remove(0);
        assert!(check(PASSWORD, &hash), "the user's, which either account logs in with");
        let after = k.query(&format!("SELECT version FROM accounts WHERE user_id = {u} ORDER BY id"));
        for i in 0..2 {
            assert_eq!(
                before[i].parse::<i64>().expect("a version") + 1,
                after[i].parse::<i64>().expect("a version"),
                "an account change of each account"
            );
        }
        assert_eq!(
            vec!["2 operator"],
            k.query(&format!(
                "SELECT count(*), min(issuer) FROM staff_actions WHERE action = 'password' AND user_id = {u}"
            ))
        );
    });
}

#[test]
fn a_rank_or_a_ban_of_any_account_is_the_users_in_every_account() {
    run("users test", wall(), |k| {
        let users = k.users();
        let u = discord(users, "7001", "twin").user;
        users.create_account(u, Some("Twin One"), Some("")).expect("one");
        users.create_account(u, Some("Twin Two"), Some("")).expect("two");
        let before = k.query(&format!("SELECT version FROM accounts WHERE user_id = {u} ORDER BY id"));
        k.accounts.set_group("Twin One", "Moderator", false).expect("the group");
        assert_eq!(3, k.accounts.lookup("Twin Two").expect("Twin Two").group, "the other account has the user's rank");
        k.accounts.ban("Twin Two", 60, Some("operator")).expect("the ban");
        assert!(k.accounts.lookup("Twin One").expect("Twin One").banned_until > 0, "and the user's ban");
        let after = k.query(&format!("SELECT version FROM accounts WHERE user_id = {u} ORDER BY id"));
        for i in 0..2 {
            assert_eq!(
                before[i].parse::<i64>().expect("a version") + 2,
                after[i].parse::<i64>().expect("a version"),
                "each change moved every account's version on"
            );
        }
        assert_eq!(
            vec!["account_made 2", "setgroup 2", "ban 2"],
            k.query(&format!(
                "SELECT action, count(*) FROM staff_actions WHERE account_id IN (SELECT id FROM accounts WHERE user_id = {u}) GROUP BY action ORDER BY min(id)"
            ))
        );
        // A banned user still signs in to the website, a player's session; the game's login is refused
        // (UsersOnRunningWorldsTest).
        let signed = discord(users, "7001", "twin");
        let s = k
            .accounts
            .user_login(signed.user, signed.login, Some("10.0.0.1"), Some(""), &MapPolicy::of(true))
            .expect("the session");
        assert!(!s.staff, "a ban takes every staff capability");
        assert_eq!(vec!["Twin One", "Twin Two"], s.characters);
        assert_eq!("discord", s.via);
    });
}

#[test]
fn a_user_made_by_registration_owns_one_account_with_its_password_and_rank() {
    run("users test", wall(), |k| {
        k.accounts.create("Solo", PASSWORD, "10.0.0.9").expect("Solo");
        let a = k.accounts.lookup("Solo").expect("Solo");
        let u = k.users().user(a.user_id).expect("the user");
        assert_eq!("Solo", u.label);
        let password = |k: &Kit| k.query(&format!("SELECT password FROM users WHERE id = {}", a.user_id)).remove(0);
        assert!(check(PASSWORD, &password(k)));
        assert_eq!(vec!["Solo"], u.accounts.iter().map(|a| a.name.as_str()).collect::<Vec<_>>());
        k.accounts.set_password("Solo", "newpass1").expect("the password");
        assert!(check("newpass1", &password(k)));
    });
}

#[test]
fn staff_find_and_change_users_each_a_staff_row_and_below_the_capability_nothing() {
    run("users test", wall(), |k| {
        k.accounts.create("Boss", PASSWORD, "0.0.0.0").expect("Boss");
        k.accounts.set_group("Boss", "Admin", false).expect("Admin");
        k.accounts.create("Kestrel", PASSWORD, "0.0.0.0").expect("Kestrel");
        k.accounts.set_group("Kestrel", "Moderator", false).expect("Moderator");
        let admin = staff(k, "Boss", "10.0.0.2");
        let m = staff(k, "Kestrel", "10.0.0.3");
        let users = k.users();
        let u = discord(users, "8001", "lost").user;
        users.create_account(u, Some("Lost Soul"), Some("")).expect("the account");

        refused(Refusal::Forbidden, users.find(&m, By::Subject, Some("8001")));
        refused(Refusal::Forbidden, users.look(&m, u));
        refused(Refusal::Forbidden, users.unlink(Some(&m), u, Some("discord")));
        let known = users.user(u).expect("the user").handle;
        for h in [known.as_str(), "zzzzzzzz"] {
            assert_eq!(
                "Kestrel's group (3) may not users",
                refused(Refusal::Forbidden, users.user_of(&m, Capability::Users, "user", Some(h))),
                "refused before the handle is looked up, alike for one that names a user and one that does not"
            );
        }
        assert_eq!(
            vec!["0"],
            k.query("SELECT count(*) FROM staff_actions WHERE issuer = 'Kestrel' AND action LIKE 'user%'")
        );

        let ids =
            |by: By, q: &str| users.find(&admin, by, Some(q)).expect("found").iter().map(|f| f.id).collect::<Vec<_>>();
        assert_eq!(vec![u], ids(By::Subject, "8001"));
        assert_eq!(vec![u], ids(By::Account, "lost soul"));
        assert_eq!(vec![u], ids(By::Login, "LOS"));
        let handle = users.user(u).expect("the user").handle;
        assert!(
            handle.len() == 8
                && handle.chars().all(|c| c.is_ascii_digit() || (c.is_ascii_lowercase() && !"ilou".contains(c))),
            "{handle}"
        );
        assert_eq!(
            vec![handle.clone()],
            users
                .find(&admin, By::Handle, Some(&handle))
                .expect("found")
                .into_iter()
                .map(|f| f.handle)
                .collect::<Vec<_>>()
        );
        assert_eq!(u, users.user_of(&admin, Capability::Users, "user", Some(&handle)).expect("the user"));
        refused(Refusal::NotFound, users.user_of(&admin, Capability::Users, "user", Some("zzzzzzzz")));
        assert_eq!(
            vec!["{\"read\": \"user\", \"error\": \"not_found\", \"by_handle\": \"zzzzzzzz\"}"],
            k.query(
                "SELECT (detail - 'session' - 'peer')::text FROM staff_actions WHERE issuer = 'Boss' AND detail ->> 'by_handle' IS NOT NULL"
            ),
            "an unknown handle asked by staff who may ask is a staff row"
        );
        assert_eq!("lost Display", users.look(&admin, u).expect("the look").label);
        let stale =
            test_actors::signed_in(admin.user_id(), admin.name(), admin.group(), admin.signed_in_ms() - STEP_UP_MS - 1);
        refused(Refusal::StepUp, users.link(Some(&stale), u, Some("discord"), Some("8003"), false));
        refused(Refusal::StepUp, users.unlink(Some(&stale), u, Some("discord")));
        // The recovery: the person's lost Discord unlinked, their new one linked.
        users.unlink(Some(&admin), u, Some("discord")).expect("the unlink");
        assert_eq!(None, users.resolve(Some("discord:8001")).expect("the resolve"));
        users.link(Some(&admin), u, Some("discord"), Some("8002"), false).expect("the link");
        users.set_online_limit(Some(&admin), u, Some(5)).expect("the limit");
        assert_eq!(
            u,
            users.sign_in(&Proved::of("discord", "8002", "found", "Found", "")).expect("the sign-in").user,
            "the new login signs in as them"
        );
        let a = admin.user_id();
        let mut expected: Vec<String> = (0..6).map(|_| format!("user_lookup {a}")).collect();
        expected.extend([
            format!("user_login_unlinked {a}"),
            format!("user_login_linked {a}"),
            format!("user_online_limit {a}"),
        ]);
        assert_eq!(
            expected,
            k.query("SELECT action, issuer_user_id FROM staff_actions WHERE issuer = 'Boss' AND action LIKE 'user%' ORDER BY id")
        );
    });
}

#[test]
fn an_admin_never_takes_a_user_as_senior_as_themself_and_the_tools_name_users_unambiguously() {
    run("users test", wall(), |k| {
        for (name, group, owner) in
            [("Boss", "Admin", false), ("Peer", "Admin", false), ("Top", "Owner", true), ("Mid", "Moderator", false)]
        {
            k.accounts.create(name, PASSWORD, "0.0.0.0").expect(name);
            k.accounts.set_group(name, group, owner).expect(group);
        }
        let admin = staff(k, "Boss", "10.0.0.2");
        let users = k.users();
        for senior in ["Top", "Peer"] {
            let u = k.accounts.lookup(senior).expect(senior).user_id;
            users.link(None, u, Some("discord"), Some(&format!("sub-{senior}")), false).expect("the link");
            refused(Refusal::Forbidden, users.unlink(Some(&admin), u, Some("discord")));
            refused(Refusal::Forbidden, users.link(Some(&admin), u, Some("github"), Some("mine"), false));
            sign_in(&k.accounts, senior, "10.0.0.1", "", &MapPolicy::of(true));
        }
        let mid = k.accounts.lookup("Mid").expect("Mid").user_id;

        let wolf = discord(users, "8101", "wolf").user;
        users.create_account(wolf, Some("Lone Wolf"), Some("")).expect("the account");
        let label = users.create(Some("Lone Wolf")).expect("the user");
        refused(Refusal::Rules, users.resolve(Some("Lone Wolf")));
        assert_eq!(Some(wolf), users.resolve(Some("account:lone wolf")).expect("the account's"));
        assert_eq!(Some(label), users.resolve(Some("label:Lone Wolf")).expect("the label's"));
        users.create(Some("Mid")).expect("the user");
        refused(Refusal::Rules, users.resolve(Some("label:Mid")));
        assert_eq!(Some(mid), users.resolve(Some(&format!("#{mid}"))).expect("by id"));
        assert_eq!(
            Some(k.accounts.lookup("Top").expect("Top").user_id),
            users.resolve(Some("discord:sub-Top")).expect("by login")
        );
        assert_eq!(None, users.resolve(Some("nobody here")).expect("none"));
    });
}

#[test]
fn a_subject_another_user_holds_is_linked_only_from_an_empty_user_and_never_taken_from_one_owning_accounts() {
    run("users test", wall(), |k| {
        let users = k.users();
        let owner = discord(users, "9001", "owner").user;
        users.create_account(owner, Some("Owned Acc"), Some("")).expect("the account");
        let other = users.create(Some("support case")).expect("the user");
        refused(Refusal::Taken, users.link(None, other, Some("discord"), Some("9001"), false));
        refused(Refusal::Taken, users.link(None, other, Some("discord"), Some("9001"), true));
        assert_eq!(owner, users.sign_in(&Proved::of("discord", "9001", "owner", "", "")).expect("the sign-in").user);

        // A person whose new Discord made an empty user by signing in first: the admin moves that login to their user.
        let stray = discord(users, "9002", "newme").user;
        let policy = MapPolicy::of(true);
        let stray_session = k
            .accounts
            .user_login(stray, discord(users, "9002", "newme").login, Some("10.0.0.5"), Some(""), &policy)
            .expect("the session");
        let person = users.create(Some("person")).expect("the user");
        users.link(None, person, Some("discord"), Some("9002"), true).expect("the move");
        assert_eq!(person, discord(users, "9002", "newme").user);
        assert_eq!(
            vec!["0"],
            k.query(&format!("SELECT count(*) FROM users WHERE id = {stray}")),
            "the empty user is gone"
        );
        assert!(
            k.accounts.map_resolve(stray_session.token.as_deref(), &policy).expect("the resolve").is_none(),
            "and its session with it"
        );
        refused(Refusal::Taken, users.link(None, person, Some("discord"), Some("9003"), false));
    });
}

#[test]
fn an_unlinked_login_ends_the_sessions_it_started_and_a_game_password_change_none() {
    run("users test", wall(), |k| {
        let users = k.users();
        let signed = discord(users, "9101", "sess");
        users.create_account(signed.user, Some("Sess One"), Some("")).expect("the account");
        let policy = MapPolicy::of(true);
        let via_discord =
            k.accounts.user_login(signed.user, signed.login, Some("10.0.0.1"), Some(""), &policy).expect("the session");
        assert_eq!("discord", via_discord.via);
        k.accounts.set_password("Sess One", PASSWORD).expect("the password");
        assert_eq!(
            signed.user,
            k.accounts.map_resolve(via_discord.token.as_deref(), &policy).expect("the resolve").expect("live").user_id,
            "a game password change leaves it"
        );
        users.unlink(None, signed.user, Some("discord")).expect("the unlink");
        assert!(k.accounts.map_resolve(via_discord.token.as_deref(), &policy).expect("the resolve").is_none());
        assert_eq!(
            vec!["revoked: login unlinked"],
            k.query(&format!(
                "SELECT detail ->> 'reason' FROM staff_actions WHERE action = 'map_session' AND detail ->> 'session' = '{}' AND detail ->> 'event' = 'end'",
                via_discord.id
            ))
        );
    });
}

#[test]
fn the_operator_gives_an_account_to_another_user_which_takes_its_password_and_rank() {
    run("users test", wall(), |k| {
        let users = k.users();
        k.accounts.create("Bot001", PASSWORD, "0.0.0.0").expect("Bot001");
        k.accounts.create("Bot000", "botpass1", "0.0.0.0").expect("Bot000");
        let bots = k.accounts.lookup("Bot000").expect("Bot000").user_id;
        users.give("Bot001", bots, false).expect("the give");
        let a = k.accounts.lookup("Bot001").expect("Bot001");
        assert_eq!(bots, a.user_id);
        let hash = k
            .query("SELECT u.password FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Bot001'")
            .remove(0);
        assert!(!check(PASSWORD, &hash), "its own password no longer");
        assert!(check("botpass1", &hash), "the user's");
        assert_eq!(
            vec!["1"],
            k.query(&format!(
                "SELECT count(*) FROM staff_actions WHERE action = 'user_account_moved' AND account_id = {}",
                a.id
            ))
        );
        assert_eq!(10, users.set_rank(bots, "Moderator", false).expect("the rank"));
        assert_eq!(3, k.accounts.lookup("Bot001").expect("Bot001").group);
        assert!(users.set_rank(bots, "Owner", false).is_err_and(|e| e.refused().is_some()));
        users.set_rank(bots, "Owner", true).expect("the Owner");
        assert_eq!(0, k.accounts.lookup("Bot001").expect("Bot001").group);
    });
}

#[test]
fn a_user_who_signs_in_keeps_their_last_account() {
    run("users test", wall(), |k| {
        let users = k.users();
        k.accounts.create("Keeper", PASSWORD, "0.0.0.0").expect("Keeper");
        let keeper = k.accounts.lookup("Keeper").expect("Keeper").user_id;
        users.link(None, keeper, Some("discord"), Some("sub-keeper"), false).expect("the link");
        let other = users.create(Some("other")).expect("the user");
        refused(Refusal::Rules, users.give("Keeper", other, false));
        assert_eq!(keeper, k.accounts.lookup("Keeper").expect("Keeper").user_id, "refused whole: the account stays");
        k.accounts.create("Spare", PASSWORD, "0.0.0.0").expect("Spare");
        users.give("Spare", keeper, false).expect("the spare");
        users.give("Keeper", other, false).expect("the keeper");
        assert_eq!(other, k.accounts.lookup("Keeper").expect("Keeper").user_id, "one left: the other may go");
        assert!(users.has_account(keeper).expect("the read"));
    });
}

/// The operator moves a signed-in user's last account to another user with `--last`, then deletes the user it left:
/// refused while they own an account, and for the last Owner; their login, website session and session token go with
/// them, and the staff rows naming them stay, the staff pages showing them as deleted.
#[test]
fn the_operator_moves_a_last_account_and_deletes_the_user_it_left() {
    run("users test", wall(), |k| {
        let users = k.users();
        k.accounts.create("Beep Bop", PASSWORD, "0.0.0.0").expect("Beep Bop");
        let old = discord(users, "sub-old", "old");
        users.give("Beep Bop", old.user, false).expect("the give");
        let me = discord(users, "sub-me", "me").user;
        refused(Refusal::Rules, users.give("Beep Bop", me, false));
        let owns = refused(Refusal::Rules, users.delete(old.user));
        assert!(owns.contains("owns 1 account"), "{owns}");

        users.give("Beep Bop", me, true).expect("the last");
        assert_eq!(me, k.accounts.lookup("Beep Bop").expect("Beep Bop").user_id);
        assert!(!users.has_account(old.user).expect("the read"));
        k.accounts
            .user_login(old.user, old.login, Some("10.0.0.1"), Some(""), &MapPolicy::of(true))
            .expect("the session");
        k.query(&format!(
            "INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, expires_ms, idle_ms) VALUES (decode(repeat('01', 32), 'hex'), 'launcher', {}, 0, 9000000000000, 600000) RETURNING user_id",
            old.user
        ));
        let handle = k.handle(old.user);

        users.delete(old.user).expect("the delete");
        for table in [
            "users WHERE id",
            "user_logins WHERE user_id",
            "website_sessions WHERE user_id",
            "session_tokens WHERE user_id",
        ] {
            assert_eq!(vec!["0"], k.query(&format!("SELECT count(*) FROM {table} = {}", old.user)), "{table}");
        }
        assert_eq!(
            vec!["user_deleted", "user_made"],
            k.query(&format!(
                "SELECT DISTINCT action FROM staff_actions WHERE user_id = {} AND action IN ('user_made', 'user_deleted') ORDER BY action",
                old.user
            )),
            "the rows naming them stay"
        );
        assert_eq!(None, users.resolve(Some(&format!("handle:{handle}"))).expect("the resolve"));

        k.accounts.create("Boss", PASSWORD, "0.0.0.0").expect("Boss");
        k.accounts.set_group("Boss", "Admin", false).expect("Admin");
        let admin = staff(k, "Boss", "10.0.0.2");
        let reads = k.accounts.staff_reads();
        let only = |action: &str| vec![Some(action.to_string())];
        let deleted = reads
            .actions(&admin, None, None, Some(&only("user_deleted")), false, None, None, None, None, None, 10)
            .expect("the read")
            .rows
            .remove(0);
        assert_eq!(Some(DELETED), deleted.user.as_deref());
        assert_eq!(Some("operator"), deleted.issuer.as_deref());
        assert_eq!(
            Some(handle.as_str()),
            deleted.detail.as_ref().and_then(|d| d.get("handle")).and_then(|h| h.as_str())
        );
        let made = reads
            .actions(&admin, None, None, Some(&only("user_made")), false, None, None, None, None, None, 50)
            .expect("the read")
            .rows
            .into_iter()
            .find(|r| r.user_id == Some(old.user))
            .expect("the made row");
        assert_eq!(Some(DELETED), made.user.as_deref());
    });
}

#[test]
fn the_last_owner_is_never_deleted() {
    run("users test", wall(), |k| {
        let users = k.users();
        let first = discord(users, "sub-o1", "first").user;
        users.set_rank(first, "Owner", true).expect("the Owner");
        let last = refused(Refusal::Rules, users.delete(first));
        assert!(last.contains("last Owner"), "{last}");
        let second = discord(users, "sub-o2", "second").user;
        users.set_rank(second, "Owner", true).expect("the Owner");
        users.delete(first).expect("the delete");
        assert_eq!(None, users.resolve(Some(&format!("#{first}"))).expect("the resolve"));
        assert!(users.delete(second).is_err_and(|e| e.refused().is_some()), "the Owner left");
        refused(Refusal::NotFound, users.delete(first));
    });
}
