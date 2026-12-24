//! AccountsCliTest: the command line on a config file as the importer's: each command's line, a refusal's exit code 1
//! and a usage error's 2. The realms' name rules come from their worlds' confs, here a data root holding only empty
//! confs, upstream's defaults.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../backbone/tests/fixtures/mod.rs"]
mod fixtures;

use fastrsc_admin::{accounts_cli, users_cli};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::store::pg_character_store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::login::session_tokens;
use fastrsc_server::persist::character_store::CharacterStore;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;

struct Test {
    fresh: fixtures::Fresh,
    dir: PathBuf,
    config: PathBuf,
    _alone: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Test {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn up() -> Option<Test> {
    let alone = fixtures::alone();
    let pg = fixtures::server()?;
    let fresh = fixtures::fresh(&pg);
    // The schema, as Pg.fresh leaves it.
    fresh.open("accounts cli test").close();
    let dir = std::env::temp_dir().join(format!(
        "fastrsc-accounts-cli-test-{}-{}",
        std::process::id(),
        fresh.config.database
    ));
    let root = dir.join("root");
    std::fs::create_dir_all(&root).expect("the data root");
    std::fs::write(root.join("connections.conf"), "").expect("written");
    std::fs::write(root.join("empty.conf"), "").expect("written");
    let config = dir.join("tools.properties");
    let url = format!("jdbc:postgresql://{}/{}", pg.host(), fresh.config.database);
    std::fs::write(
        &config,
        [
            format!("database.url = {url}").as_str(),
            "database.user = postgres",
            "database.pool = 2",
            "realms = radium, kimchi",
            "world.1.name = Authentic 1",
            "world.1.realm = radium",
            "world.1.data_root = root",
            "world.1.conf = empty.conf",
            "world.6.name = Cabbage 1",
            "world.6.realm = kimchi",
            "world.6.data_root = root",
            "world.6.conf = empty.conf",
            "",
        ]
        .join("\n"),
    )
    .expect("written");
    std::fs::write(dir.join("pw"), "hunter22\n").expect("written");
    Some(Test { fresh, dir, config, _alone: alone })
}

fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

impl Test {
    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_str().expect("a path").to_string()
    }

    fn with_config(&self, args: &[&str]) -> Vec<String> {
        std::iter::once(self.config.to_str().expect("a path").to_string())
            .chain(args.iter().map(|s| s.to_string()))
            .collect()
    }

    fn run(&self, args: &[&str]) -> Ran {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = accounts_cli::run(&self.with_config(args), &mut out, &mut err);
        Ran { code, out: String::from_utf8(out).expect("UTF-8"), err: String::from_utf8(err).expect("UTF-8") }
    }

    fn users(&self, args: &[&str]) -> Ran {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = users_cli::run(&self.with_config(args), &mut out, &mut err);
        Ran { code, out: String::from_utf8(out).expect("UTF-8"), err: String::from_utf8(err).expect("UTF-8") }
    }

    /// The account's first login in the Radium realm, whose world's boot makes its character there.
    fn first_login(&self, name: &str) {
        let d = fixtures::pg(self.fresh.open("accounts cli test"), Mode::Stepped);
        let node = d.register(1, "Authentic 1", fixtures::RADIUM, false).expect("the world");
        node.set_log(Arc::new(|_| {}));
        let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store");
        let loaded = store.load(name).join().expect("loaded").expect("the character");
        let row = store.claim(&loaded, false).join().expect("claimed").expect("the claim");
        store.release(row.id).join().expect("released");
        store.close();
        node.close();
        d.close();
    }
}

#[test]
fn each_command_says_what_it_did() {
    let Some(t) = up() else { return };
    let pw = t.path("pw");
    let made = t.run(&["create", "Bob", "--password-file", &pw, "--ip", "10.0.0.1"]);
    assert_eq!(0, made.code, "{}", made.err);
    assert!(made.out.starts_with("made Bob (identity 1, user #1)"), "{}", made.out);
    assert_eq!("Bob cannot be taken: Bob is taken\n", t.run(&["name", "Bob"]).out);
    assert_eq!(1, t.run(&["name", "Bob"]).code);
    assert_eq!("Fresh is free\n", t.run(&["name", "Fresh"]).out);

    let reserved = t.run(&["create", "Mod Bob", "--password-file", &pw]);
    assert_eq!(1, reserved.code);
    assert_eq!("refused: Mod Bob is not allowed\n", reserved.err);

    assert_eq!("set Bob to group 3 (Moderator) from 10\n", t.run(&["group", "Bob", "moderator"]).out);
    assert_eq!(2, t.run(&["group", "Bob", "radium", "3"]).code, "a group names no realm");
    t.first_login("Bob");
    assert!(t.run(&["group", "Bob", "owner"]).err.starts_with("refused: no one is made an Owner without --owner"));
    assert_eq!("set Bob to group 0 (Owner) from 3\n", t.run(&["group", "Bob", "0", "--owner"]).out);

    assert_eq!("banned Bob in every realm for good\n", t.run(&["ban", "Bob", "-1"]).out);
    assert!(t.run(&["ban", "Bob", "30"]).out.starts_with("banned Bob in every realm until "));
    assert_eq!(2, t.run(&["ban", "Bob", "30", "--realm", "kimchi"]).code, "a ban names no realm");
    assert_eq!(2, t.run(&["unban", "Bob", "--realm", "kimchi"]).code);
    assert_eq!("lifted 1 ban of Bob\n", t.run(&["unban", "Bob"]).out);
    assert_eq!("lifted 0 bans of Bob\n", t.run(&["unban", "Bob"]).out);
    assert_eq!("muted Bob's global chat in every realm for good\n", t.run(&["mute", "Bob", "-1", "--global-chat"]).out);
    assert_eq!("lifted the mute of Bob in every realm\n", t.run(&["mute", "Bob", "0"]).out);
    assert_eq!(2, t.run(&["mute", "Bob", "5", "--realm", "radium"]).code, "a mute names no realm");
    std::fs::write(t.dir.join("pw2"), "newpass1\n").expect("written");
    assert_eq!(
        "set the game password of Bob's user, which every account of theirs logs in with\n",
        t.run(&["password", "Bob", "--password-file", &t.path("pw2")]).out
    );
    assert_eq!(
        "renamed Bob to Robert (change type 0, former name \"Bob\")\n",
        t.run(&["rename", "Bob", "Robert", "--reason", "asked"]).out
    );

    let look = t.run(&["lookup", "robert"]);
    assert_eq!(0, look.code, "{}", look.err);
    let lines: Vec<&str> = look.out.lines().collect();
    assert_eq!("Robert (identity 1, user #1), formerly Bob", lines[0]);
    assert!(lines[1].ends_with(" from 10.0.0.1"), "{}", lines[1]);
    assert_eq!("  offline", lines[2]);
    assert_eq!("  group 0 (Owner)", lines[3]);
    assert!(lines[4].starts_with("  radium: character 1, last login "), "{}", lines[4]);
    assert!(look.out.contains("  was Bob until "), "{}", look.out);
    assert!(look.out.contains("(change type 0, by operator: asked)"), "{}", look.out);

    assert_eq!(1, t.run(&["lookup", "Nobody"]).code);
    assert_eq!(2, t.run(&["explode", "Bob"]).code);
    assert_eq!(2, t.run(&["ban", "Bob"]).code);
    assert_eq!(2, t.run(&["ban", "Bob", "soon"]).code);
    assert_eq!(2, t.run(&["ban", "Bob", "5", "--color", "red"]).code);
}

/// A name only an Admin gives is made or given by a rename only with --admin-only.
/// A deliberate deviation (design §2, D-admin-only-names).
#[test]
fn tokens_are_minted_into_a_file_only_its_owner_reads() {
    let Some(t) = up() else { return };
    let pw = t.path("pw");
    assert_eq!(0, t.run(&["create", "Bot One", "--password-file", &pw]).code);
    assert_eq!(0, t.run(&["create", "Bot Two", "--password-file", &pw]).code);
    let names = t.path("names");
    std::fs::write(&names, "Bot One\n# a comment\n\nbot two\n").expect("written");
    let out = t.path("tokens.tsv");
    let minted = t.run(&["tokens", &names, "--out", &out, "--days", "7"]);
    assert_eq!(format!("minted 2 login tokens valid 7 days into {out}\n"), minted.out);
    assert_eq!(0o600, std::fs::metadata(&out).expect("the file").permissions().mode() & 0o777);
    let text = std::fs::read_to_string(&out).expect("the tokens");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(2, lines.len());
    assert!(lines[0].starts_with("Bot One\t") && lines[1].starts_with("bot two\t"), "{lines:?}");
    for line in &lines {
        let token = line.split('\t').nth(1).expect("a token");
        assert!(session_tokens::shaped(token), "a login token's shape");
        assert!(!minted.out.contains(token), "never printed");
    }
    assert_eq!(
        2,
        t.fresh.one(
            "SELECT count(*) FROM session_tokens WHERE realm IS NULL AND website_session IS NULL AND expires_ms - created_ms = 7 * 86400000"
        )
    );
    std::fs::write(t.dir.join("nobody"), "Nobody\n").expect("written");
    assert_eq!(1, t.run(&["tokens", &t.path("nobody"), "--out", &out]).code, "no account Nobody: refused");
    assert_eq!(2, t.fresh.one("SELECT count(*) FROM session_tokens"), "and nothing minted");
    assert_eq!(2, t.run(&["tokens", &names]).code, "--out is needed");
}

/// `UsersCli give --last` and `delete-user`: an account moved from a signed-in user to another, the user it left
/// deleted, each user named by handle, account or id.
#[test]
fn the_operator_moves_a_last_account_and_deletes_the_user_it_left() {
    let Some(t) = up() else { return };
    let pw = t.path("pw");
    assert_eq!(0, t.run(&["create", "Beep", "--password-file", &pw]).code);
    assert_eq!(0, t.run(&["create", "Mine", "--password-file", &pw]).code);
    let old = t.fresh.one("SELECT user_id FROM accounts WHERE username = 'Beep'");
    assert_eq!(0, t.users(&["link", "account:Beep", "discord", "1001"]).code);
    let mine = format!(
        "handle:{}",
        t.fresh
            .text("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Mine'")
            .expect("a handle")
    );
    assert_eq!(1, t.users(&["give", "Beep", &mine]).code, "a signed-in user keeps their last account");
    let old_ref = format!("#{old}");
    assert_eq!(1, t.users(&["delete-user", &old_ref]).code, "a user owning an account is refused");
    let gave = t.users(&["give", "Beep", &mine, "--last"]);
    assert_eq!(0, gave.code, "{}", gave.err);
    let deleted = t.users(&["delete-user", &old_ref]);
    assert_eq!(0, deleted.code, "{}", deleted.err);
    assert_eq!(0, t.fresh.one(&format!("SELECT count(*) FROM users WHERE id = {old}")));
    assert_eq!(0, t.fresh.one(&format!("SELECT count(*) FROM user_logins WHERE user_id = {old}")));
    assert_eq!(
        1,
        t.fresh.one(&format!(
            "SELECT count(*) FROM staff_actions WHERE action = 'user_deleted' AND issuer = 'operator' AND user_id = {old}"
        ))
    );
    assert_eq!(1, t.users(&["delete-user", &old_ref]).code, "no such user");
}

#[test]
fn a_name_only_an_admin_gives_takes_admin_only() {
    let Some(t) = up() else { return };
    let pw = t.path("pw");
    let why = " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)\n";
    let refused = t.run(&["create", "SHAR", "--password-file", &pw]);
    assert_eq!(1, refused.code);
    assert_eq!(format!("refused: SHAR{why}"), refused.err);
    assert_eq!(format!("Shar cannot be taken: Shar{why}"), t.run(&["name", "Shar"]).out);
    let made = t.run(&["create", "Shar", "--password-file", &pw, "--admin-only"]);
    assert_eq!(0, made.code, "{}", made.err);
    assert!(made.out.starts_with("made Shar (identity 1, user #1)"), "{}", made.out);

    assert_eq!(0, t.run(&["create", "Bob", "--password-file", &pw]).code);
    assert_eq!(0, t.run(&["rename", "Shar", "Old Shar"]).code);
    let rename = t.run(&["rename", "Bob", "shar"]);
    assert_eq!(1, rename.code);
    assert_eq!(format!("refused: shar{why}"), rename.err);
}
