//! HostedUpdatesTest: hosted bots kept on their scripts as they stand (`HostedUpdates`, `HostedMigrations`), on a real
//! Postgres and a compiler of the test's own (a shell script: a text with `BROKEN` does not compile, one with `OLDBUY`
//! is stuck at bot API 10, any other compiles to an IR of its request's digest): at the website's start an example's
//! bot of an earlier bot API whose stored copy is stuck comes up from the example as the build ships it, and one whose
//! example changed is given it; a bot of an earlier bot API comes up from its owner's file as it is now, and from its
//! own sources where the file is gone; an owner's write that compiles reaches a running bot as a new generation, one
//! that does not leaves it running its program, saying why, until a write after it compiles; a write between a bot's
//! read and its update, an assign's, wins.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../backbone/tests/fixtures/mod.rs"]
mod fixtures;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use fastrsc_admin::accounts::Error;
use fastrsc_admin::hosted_bots::{API, Compiled};
use fastrsc_admin::operator::Operator;
use fastrsc_web::backend::Backend;
use fastrsc_web::bot_compiler::BotCompiler;
use fastrsc_web::hosted_migrations::HostedMigrations;
use fastrsc_web::hosted_updates::{Examples, HostedUpdates};
use fastrsc_web::logger::Logger;
use fastrsc_web::site_settings::Hosted;
use fastrsc_web::timer::Timer;

/// The shipped fisher, which compiles.
const FISHER: &str = "import {buyOne, Shop} from \"@fastrsc/library\";\nexport function onTick(): Action { return buyOne(1, Shop.GERRANT); }\n";
/// The fisher as an earlier build shipped it, its buyOne of four arguments, which migration 11 cannot rewrite.
const OLD_FISHER: &str = "import {buyOne} from \"@fastrsc/library\";\nexport function onTick(): Action { return buyOne(1, 2, 3, 4); } // OLDBUY\n";

const COMPILER: &str = r#"#!/bin/sh
r=$(cat)
echo x >> "$(dirname "$0")/compiles"
entry=$(printf '%s' "$r" | sed -n 's/.*"entry": *"\([^"]*\)".*/\1/p')
case "$r" in
  *BROKEN*) printf '{"api": 12, "migrated": {}, "errors": [["%s", 0, 6, "BROKEN is not defined"]]}' "$entry"; exit 0;;
  *OLDBUY*) printf '{"api": 12, "migrated": {}, "stuck": [["%s", 10, 0, 6, "buyOne takes a shop: buyOne(items, Shop.GERRANT)"]]}' "$entry"; exit 0;;
esac
ir=$(printf '%s' "$r" | md5sum | cut -c1-32)
printf '{"api": 12, "migrated": {}, "files": ["%s"], "ir": "%s", "interests": 0}' "$entry" "$ir"
"#;

struct Test {
    fresh: fixtures::Fresh,
    dir: PathBuf,
    timer: Timer,
    backend: Arc<Backend>,
    updates: Arc<HostedUpdates>,
    migrations: Arc<HostedMigrations>,
    user: i64,
    _alone: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.updates.close();
        self.timer.shutdown_now();
        self.backend.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn quiet() -> Logger {
    Arc::new(|_, _| {})
}

/// A backend over a fresh database with radium's world 1, the user Wren with the characters Wren and Wren2 there, the
/// test's compiler and the examples `fisher.ts` ([`FISHER`]) and `miner.ts`.
fn up() -> Option<Test> {
    let alone = fixtures::alone();
    let pg = fixtures::server()?;
    let fresh = fixtures::fresh(&pg);
    fresh.open("hosted updates test").close();
    let dir =
        std::env::temp_dir().join(format!("fastrsc-hosted-updates-{}-{}", std::process::id(), fresh.config.database));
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
            "realms = radium",
            "world.1.name = Authentic 1",
            "world.1.realm = radium",
            "world.1.data_root = root",
            "world.1.conf = empty.conf",
            "",
        ]
        .join("\n"),
    )
    .expect("written");
    let scratch = dir.join("backend-scratch");
    std::fs::create_dir_all(&scratch).expect("the scratch");
    let backend = Arc::new(Backend::new(
        Box::new(move || Operator::open_waiting(&config, &scratch, Duration::from_secs(5))),
        Box::new(|_| {}),
        Box::new(|_| {}),
        Box::new(|_| {}),
        Arc::new(|| 0),
    ));
    let timer = Timer::new("hosted updates test timer");
    backend.start(&timer).expect("the deployment opens");
    let script = dir.join("compiler").join("compile.sh");
    std::fs::create_dir_all(script.parent().expect("its folder")).expect("the compiler's folder");
    std::fs::write(&script, COMPILER).expect("written");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("executable");
    let compiler = Arc::new(BotCompiler::new(Hosted { compiler: Some(script), at_once: 2, seconds: 10, mib: 512 }));
    let examples = dir.join("examples");
    std::fs::create_dir_all(&examples).expect("the examples");
    std::fs::write(examples.join("fisher.ts"), FISHER).expect("written");
    std::fs::write(examples.join("miner.ts"), "export function onTick(): Action { return idle(); } // miner 2\n")
        .expect("written");
    let updates = Arc::new(HostedUpdates::new(backend.clone(), compiler.clone(), Examples::new(examples), quiet()));
    let migrations = Arc::new(HostedMigrations::new(backend.clone(), compiler, updates.clone(), quiet()));
    fresh.exec(
        "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'World 1', 1, false, now(), now() FROM realms WHERE name = 'radium' ON CONFLICT DO NOTHING",
    );
    let user = backend
        .call(|op| {
            let a = op.accounts().create("Wren", "hunter22", "10.0.0.1")?;
            op.accounts().create_for(a.user_id, "Wren2", "10.0.0.1", false)?;
            Ok::<_, Error>(a.user_id)
        })
        .expect("the user");
    for name in ["Wren", "Wren2"] {
        fresh.exec(&format!(
            "INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y) SELECT a.id, r.id, 0, '0.0.0.0', 2, 8, 14, 0, 1, 2, true, 0, 0, 0, 0, false, false, false, '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', array_fill(1, ARRAY[18]), array_fill(1, ARRAY[18]), array_fill(0::bigint, ARRAY[18]), 0, 0, 0, 0, 0, 0, 122, 648 FROM accounts a, realms r WHERE a.username = '{name}' AND r.name = 'radium'"
        ));
    }
    Some(Test { fresh, dir, timer, backend, updates, migrations, user, _alone: alone })
}

fn sha(of: &str) -> Vec<u8> {
    use sha2::Digest;
    sha2::Sha256::digest(of.as_bytes()).to_vec()
}

impl Test {
    /// The user's file `path` written as `text`, of the current bot API: its version.
    fn write(&self, path: &str, text: &str) -> i64 {
        let base = self.version(path);
        self.backend
            .call(|op| op.accounts().scripts().write(self.user, Some(path), Some(text), base, API))
            .expect("written")
            .version
    }

    fn version(&self, path: &str) -> i64 {
        self.backend.call(|op| op.accounts().scripts().read(self.user, Some(path))).map_or(0, |t| t.version)
    }

    /// Character `name` assigned a program compiled from `entry`'s `text` at `version` on world 1, wanted running.
    fn assign(&self, name: &str, entry: &str, version: i64, text: &str) {
        let ir = format!("ir of {text}");
        let c = Compiled::new(
            ir.clone(),
            sha(&ir),
            0,
            vec![(entry.to_string(), version)],
            vec![(entry.to_string(), text.to_string())],
        )
        .expect("compiled");
        self.backend
            .call(|op| op.accounts().hosted().assign(self.user, "radium", name, 1, entry, &c, "10.0.0.1"))
            .expect("assigned");
        self.backend.call(|op| op.accounts().hosted().start(self.user, "radium", name, "10.0.0.1")).expect("started");
    }

    /// Character `name`'s bot's `column`.
    fn bot(&self, name: &str, column: &str) -> String {
        self.fresh
            .text(&format!(
                "SELECT ({column})::text FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id WHERE a.username = '{name}'"
            ))
            .unwrap_or_default()
    }

    fn compiles(&self) -> usize {
        std::fs::read_to_string(self.dir.join("compiler").join("compiles")).map_or(0, |s| s.lines().count())
    }

    fn settle(&self) {
        assert!(self.updates.settled(Duration::from_secs(30)), "the updates settle");
    }
}

#[test]
fn at_the_start_an_examples_bot_comes_up_from_the_example_as_the_build_ships_it() {
    let Some(t) = up() else { return };
    t.assign("Wren", "examples/fisher.ts", 0, OLD_FISHER);
    t.fresh.exec("UPDATE hosted_bots SET api = 10 WHERE entry = 'examples/fisher.ts'");
    t.assign("Wren2", "examples/miner.ts", 0, "export function onTick(): Action { return idle(); } // miner 1\n");
    let before = t.bot("Wren", "generation");

    let done = t.migrations.run().expect("the start's run");
    assert_eq!((done.bots, done.bots_stuck, done.bots_kept), (2, 0, 0), "{done:?}");
    assert_eq!(API.to_string(), t.bot("Wren", "api"), "of this build's bot API");
    assert_eq!(
        FISHER,
        t.bot("Wren", "sources->>'examples/fisher.ts'"),
        "compiled from the example as shipped, not its stored copy"
    );
    assert_eq!("running", t.bot("Wren", "desired"), "it runs on");
    assert_ne!("faulted", t.bot("Wren", "state"));
    assert_eq!("", t.bot("Wren", "update_error"));
    assert_eq!((before.parse::<i64>().unwrap() + 1).to_string(), t.bot("Wren", "generation"), "a new generation");
    assert_eq!(
        "export function onTick(): Action { return idle(); } // miner 2\n",
        t.bot("Wren2", "sources->>'examples/miner.ts'"),
        "an example changed since its assign: the bot given it"
    );

    let rows = t.fresh.text(
        "SELECT string_agg(character_id || ' ' || generation || ' ' || encode(ir_sha256, 'hex'), ',') FROM hosted_bots",
    );
    let n = t.compiles();
    let again = t.migrations.run().expect("a second run");
    assert_eq!((again.bots, again.bots_stuck, again.bots_kept), (0, 0, 0), "{again:?}");
    assert_eq!(n, t.compiles(), "nothing compiled again");
    assert_eq!(rows, t.fresh.text("SELECT string_agg(character_id || ' ' || generation || ' ' || encode(ir_sha256, 'hex'), ',') FROM hosted_bots"));
}

#[test]
fn at_the_start_a_bot_of_an_earlier_api_comes_up_from_its_owners_file_as_it_is_now() {
    let Some(t) = up() else { return };
    let v1 = t.write("main.ts", "export function onTick(): Action { return idle(); } // OLDBUY 1\n");
    t.assign("Wren", "main.ts", v1, "export function onTick(): Action { return idle(); } // OLDBUY 1\n");
    let v2 = t.write("main.ts", "export function onTick(): Action { return idle(); } // 2\n");
    t.assign("Wren2", "gone.ts", 7, "export function onTick(): Action { return idle(); } // own\n");
    t.fresh.exec("UPDATE hosted_bots SET api = 10");

    let done = t.migrations.run().expect("the start's run");
    assert_eq!((done.bots, done.bots_stuck), (2, 0), "{done:?}");
    assert_eq!(
        "export function onTick(): Action { return idle(); } // 2\n",
        t.bot("Wren", "sources->>'main.ts'"),
        "compiled from the file as it is now, not its stuck stored copy"
    );
    assert_eq!(v2.to_string(), t.bot("Wren", "files->>'main.ts'"));
    assert_eq!((API.to_string(), "running".to_string()), (t.bot("Wren", "api"), t.bot("Wren", "desired")));
    assert_eq!(
        "export function onTick(): Action { return idle(); } // own\n",
        t.bot("Wren2", "sources->>'gone.ts'"),
        "its file gone: its own sources migrated"
    );
    assert_eq!((API.to_string(), "running".to_string()), (t.bot("Wren2", "api"), t.bot("Wren2", "desired")));

    t.write("main.ts", "export function onTick(): Action { return idle(); } // OLDBUY 3\n");
    t.fresh.exec(
        "UPDATE hosted_bots SET api = 10, sources = jsonb_build_object('main.ts', 'OLDBUY 1') WHERE entry = 'main.ts'",
    );
    let stuck = t.migrations.run().expect("a run");
    assert_eq!(stuck.bots_stuck, 1, "neither its file nor its own sources compile: {stuck:?}");
    assert_eq!(("stopped".to_string(), "faulted".to_string()), (t.bot("Wren", "desired"), t.bot("Wren", "state")));
    assert!(t.bot("Wren", "reason").contains("buyOne takes a shop"), "{}", t.bot("Wren", "reason"));
}

#[test]
fn a_saved_edit_that_compiles_reaches_a_running_bot_as_a_new_generation() {
    let Some(t) = up() else { return };
    let v1 = t.write("main.ts", "export function onTick(): Action { return idle(); } // 1\n");
    t.assign("Wren", "main.ts", v1, "export function onTick(): Action { return idle(); } // 1\n");
    t.updates.start();
    t.migrations.start(true);
    t.settle();
    let (generation, program) = (t.bot("Wren", "generation"), t.bot("Wren", "encode(ir_sha256, 'hex')"));

    let v2 = t.write("main.ts", "export function onTick(): Action { return idle(); } // 2\n");
    t.updates.saved(t.user);
    t.settle();
    assert_eq!((generation.parse::<i64>().unwrap() + 1).to_string(), t.bot("Wren", "generation"), "a new generation");
    assert_ne!(program, t.bot("Wren", "encode(ir_sha256, 'hex')"), "its new program");
    assert_eq!(v2.to_string(), t.bot("Wren", "files->>'main.ts'"));
    assert_eq!("export function onTick(): Action { return idle(); } // 2\n", t.bot("Wren", "sources->>'main.ts'"));
    assert_eq!("running", t.bot("Wren", "desired"));
}

#[test]
fn a_saved_edit_that_does_not_compile_leaves_the_bot_running_its_program_with_why() {
    let Some(t) = up() else { return };
    let v1 = t.write("main.ts", "export function onTick(): Action { return idle(); } // 1\n");
    t.assign("Wren", "main.ts", v1, "export function onTick(): Action { return idle(); } // 1\n");
    t.updates.start();
    t.updates.open();
    let (generation, program) = (t.bot("Wren", "generation"), t.bot("Wren", "encode(ir_sha256, 'hex')"));

    t.write("main.ts", "export function onTick(): Action { return BROKEN; }\n");
    t.updates.saved(t.user);
    t.settle();
    assert_eq!(
        (generation.clone(), program.clone()),
        (t.bot("Wren", "generation"), t.bot("Wren", "encode(ir_sha256, 'hex')")),
        "it runs the program it has"
    );
    assert_eq!("running", t.bot("Wren", "desired"));
    assert_eq!(
        "Your latest version of main.ts does not compile, so it runs the one before: main.ts: BROKEN is not defined",
        t.bot("Wren", "update_error")
    );
    let n = t.compiles();
    t.updates.saved(t.user);
    t.settle();
    assert_eq!(n, t.compiles(), "not compiled again without a write since");

    t.write("main.ts", "export function onTick(): Action { return idle(); } // 3\n");
    t.updates.saved(t.user);
    t.settle();
    assert_eq!("", t.bot("Wren", "update_error"), "the next good write applies");
    assert_eq!((generation.parse::<i64>().unwrap() + 1).to_string(), t.bot("Wren", "generation"));
}

#[test]
fn an_assign_between_a_bots_read_and_its_update_wins() {
    let Some(t) = up() else { return };
    let v1 = t.write("main.ts", "export function onTick(): Action { return idle(); } // 1\n");
    t.assign("Wren", "main.ts", v1, "export function onTick(): Action { return idle(); } // 1\n");
    let read = t.backend.call(|op| op.accounts().hosted().assigned(t.user)).expect("read").remove(0);
    let v2 = t.write("other.ts", "export function onTick(): Action { return idle(); } // theirs\n");
    t.assign("Wren", "other.ts", v2, "export function onTick(): Action { return idle(); } // theirs\n");
    let assigned = (t.bot("Wren", "entry"), t.bot("Wren", "generation"), t.bot("Wren", "encode(ir_sha256, 'hex')"));

    let ir = "ir of an update".to_string();
    let c = Compiled::new(
        ir.clone(),
        sha(&ir),
        0,
        vec![("main.ts".to_string(), v1)],
        vec![("main.ts".to_string(), "x".to_string())],
    )
    .expect("compiled");
    t.backend.call(|op| op.accounts().hosted().updated(&read, &c)).expect("an update");
    t.backend.call(|op| op.accounts().hosted().not_updated(&read, "why", 99)).expect("an update");
    assert_eq!(
        assigned,
        (t.bot("Wren", "entry"), t.bot("Wren", "generation"), t.bot("Wren", "encode(ir_sha256, 'hex')")),
        "the assign's program stands"
    );
    assert_eq!("", t.bot("Wren", "update_error"));
}
