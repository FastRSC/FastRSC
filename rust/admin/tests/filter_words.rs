//! `FilterWordsTest`: the admin module's reads and writes of the deployment's chat filter lists
//! (D-filter-words-shared): a staff member's session whose group holds `manage_filter`, Moderator and up unless the
//! deployment's rules move it, others forbidden; each read a staff read's row, each change a staff row by the staff
//! member's account and an order every world applies.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use common::Postgres;
use fastrsc_admin::accounts::{self, Accounts, RealmRules, Refusal};
use fastrsc_admin::filter_words::{FilterWords, Lists};
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::staff_rule_rows;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::{Bus, Delivery, Endpoint, Mode};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_server::fault::Fault;
use fastrsc_server::player::word_filter::Kind;
use fastrsc_server::social::staff_order::{FilterWordsChanged, StaffOrder};
use fastrsc_server::staff::staff_rules::{self, Capability};

static ALONE: Mutex<()> = Mutex::new(());

struct Fixture {
    pg: Postgres,
    config: Config,
    deployment: Deployment,
    reader: Arc<dyn Endpoint>,
    words: FilterWords,
    actors: HashMap<String, StaffActor>,
    _scratch: std::path::PathBuf,
}

impl Fixture {
    fn up(bin: &std::path::Path) -> Fixture {
        let pg = Postgres::start(bin);
        let server = Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc test");
        let config = database::scratch(&server, "rfilter").expect("a scratch database");
        let db = Database::open_with(
            Config { application_name: "filter words test".to_string(), ..config.clone() },
            &fastrsc_backbone::migrations::all(),
            &mut |_| {},
        )
        .expect("the database opens");
        let bus = Arc::new(MemoryBus::new(Mode::Live));
        let reader = bus.join(2, 1).expect("a world's endpoint");
        let deployment = Deployment::new(db, bus, Duration::from_secs(30), Duration::from_secs(600));
        deployment.define_realm("radium").expect("radium");
        deployment.define_realm("kimchi").expect("kimchi");
        let scratch = std::env::temp_dir().join(format!("filter-words-test-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).expect("the scratch folder");
        let accounts = Accounts::new(
            deployment.clone(),
            vec![("radium".to_string(), RealmRules::DEFAULT), ("kimchi".to_string(), RealmRules::DEFAULT)],
            Box::new(|_| Err(accounts::Error::Thrown(Fault::illegal_state("no importer in this test")))),
            Arc::new(|_| None),
            scratch.clone(),
            Arc::new(|| {
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
            }),
        );
        let words = FilterWords::new(deployment.clone(), accounts.staff_reads());
        let mut f = Fixture { pg, config, deployment, reader, words, actors: HashMap::new(), _scratch: scratch };
        for (hash, (name, rank)) in (1..).zip([
            ("Mod", staff_rules::MOD),
            ("Pmod", staff_rules::PLAYER_MOD),
            ("Dev", staff_rules::DEV),
            ("Admin", staff_rules::ADMIN),
        ]) {
            f.exec(&format!(
                "WITH u AS (INSERT INTO users (label, rank, password, created_ms) VALUES ('{name}', {rank}, 'x', 0) RETURNING id) INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT '{name}', {hash}, id, 0, '127.0.0.1' FROM u"
            ));
            let user = f.one(&format!("SELECT user_id FROM accounts WHERE username = '{name}'"));
            f.actors.insert(name.to_lowercase(), test_actors::of(user, name, rank));
        }
        f
    }

    fn conn(&self) -> Conn {
        let mut c = Conn::connect(&self.pg.target(&self.config.database, "fastrsc test")).expect("the database");
        c.set_auto_commit(true).expect("auto-commit");
        c
    }

    fn exec(&self, sql: &str) {
        self.conn().update(sql, &[]).expect("the statement runs");
    }

    fn one(&self, sql: &str) -> i64 {
        let rows = self.conn().query(sql, &[]).expect("the query runs");
        get::long(&rows[0], 1).expect("a number")
    }

    fn by(&self, name: &str) -> &StaffActor {
        &self.actors[name]
    }

    fn sent(&self) -> Vec<StaffOrder> {
        let mut out = Vec::new();
        for d in self.reader.arrived() {
            if let Delivery::Received(m) = d
                && m.kind == wire::STAFF
            {
                out.push(wire::read_staff(&m.body).expect("a staff order").order);
            }
        }
        out
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.deployment.close();
        let _ = std::fs::remove_dir_all(&self._scratch);
    }
}

fn refusal<T: std::fmt::Debug>(r: Result<T, accounts::Error>) -> Refusal {
    match r {
        Err(accounts::Error::Refused(e)) => e.kind(),
        other => panic!("refused, not {other:?}"),
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

fn changed(kind: Kind, removed: &[&str], added: &[&str], version: i64) -> StaffOrder {
    StaffOrder::FilterWordsChanged(FilterWordsChanged {
        kind,
        removed: words(removed),
        added: words(added),
        version,
        world: 0,
    })
}

#[test]
fn a_moderator_reads_and_changes_the_lists_and_every_world_is_told() {
    let Some(bin) = common::pg_bin() else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let f = Fixture::up(&bin);
    let w = &f.words;
    assert_eq!(w.lists(f.by("mod")).unwrap(), Lists { bad: vec![], good: vec![], alert: vec![] });
    assert_eq!(w.add(f.by("mod"), Kind::Bad, " Foo Bar ").unwrap(), words(&["foo bar"]));
    assert_eq!(w.add(f.by("admin"), Kind::Bad, "qux").unwrap(), words(&["foo bar", "qux"]));
    assert_eq!(w.add(f.by("mod"), Kind::Good, "Hello").unwrap(), words(&["hello"]));
    assert_eq!(w.add(f.by("mod"), Kind::Alert, "\"exact\"").unwrap(), words(&["\"exact\""]));
    assert_eq!(w.remove(f.by("mod"), Kind::Bad, "FOO BAR").unwrap(), words(&["qux"]));
    assert_eq!(
        w.lists(f.by("mod")).unwrap(),
        Lists { bad: words(&["qux"]), good: words(&["hello"]), alert: words(&["\"exact\""]) }
    );
    assert_eq!(
        f.sent(),
        vec![
            changed(Kind::Bad, &[], &["foo bar"], 1),
            changed(Kind::Bad, &[], &["qux"], 2),
            changed(Kind::Good, &[], &["hello"], 1),
            changed(Kind::Alert, &[], &["\"exact\""], 1),
            changed(Kind::Bad, &["foo bar"], &[], 3),
        ]
    );
    // test_actors' sessions are "s-<name>", from 10.0.0.1.
    assert_eq!(
        f.one("SELECT count(*) FROM staff_actions WHERE action = 'filter_words' AND world = 0 AND detail ->> 'peer' = '10.0.0.1' AND detail ->> 'session' LIKE 's-%'"),
        5
    );
    assert_eq!(
        f.one("SELECT count(*) FROM staff_actions WHERE action = 'staff_read' AND detail ->> 'op' = 'filter_words'"),
        2,
        "each read a staff read's row"
    );
    assert_eq!(
        f.one("SELECT count(*) FROM staff_actions s JOIN accounts a ON a.user_id = s.issuer_user_id WHERE a.username = 'Admin' AND s.issuer = 'Admin' AND s.detail ->> 'list' = 'bad'"),
        1
    );
}

/// The word commands' refusals (Moderator.java:231-404), and the rules' groups.
#[test]
fn the_commands_refusals_and_the_staff_rules() {
    let Some(bin) = common::pg_bin() else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let f = Fixture::up(&bin);
    let w = &f.words;
    w.add(f.by("mod"), Kind::Bad, "foo").unwrap();
    w.add(f.by("mod"), Kind::Good, "bar").unwrap();
    f.sent();
    assert_eq!(refusal(w.add(f.by("mod"), Kind::Bad, "FOO")), Refusal::Rules);
    assert_eq!(refusal(w.add(f.by("mod"), Kind::Bad, "bar")), Refusal::Rules);
    assert_eq!(refusal(w.add(f.by("mod"), Kind::Good, "foo")), Refusal::Rules);
    assert_eq!(refusal(w.add(f.by("mod"), Kind::Alert, "foo")), Refusal::Rules);
    assert_eq!(w.add(f.by("mod"), Kind::Alert, "bar").unwrap(), words(&["bar"]), "an alert word may be a good word");
    assert_eq!(refusal(w.add(f.by("mod"), Kind::Bad, "ab")), Refusal::Rules);
    assert_eq!(refusal(w.add(f.by("mod"), Kind::Bad, "two\nlines")), Refusal::Rules);
    assert_eq!(refusal(w.remove(f.by("mod"), Kind::Bad, "nope")), Refusal::NotFound);
    for who in ["pmod", "dev"] {
        assert_eq!(refusal(w.lists(f.by(who))), Refusal::Forbidden, "{who}");
        assert_eq!(refusal(w.add(f.by(who), Kind::Bad, "zap")), Refusal::Forbidden, "{who}");
    }
    staff_rule_rows::set(f.deployment.db(), Capability::ManageFilter, staff_rules::PLAYER_MOD).unwrap();
    assert_eq!(
        w.add(f.by("pmod"), Kind::Bad, "zap").unwrap(),
        words(&["foo", "zap"]),
        "the deployment's rules move the least group"
    );
    staff_rule_rows::set(f.deployment.db(), Capability::ManageFilter, staff_rules::ADMIN).unwrap();
    assert_eq!(refusal(w.lists(f.by("mod"))), Refusal::Forbidden);
    assert_eq!(
        f.sent(),
        vec![changed(Kind::Alert, &[], &["bar"], 1), changed(Kind::Bad, &[], &["zap"], 2)],
        "a refusal tells no world"
    );
}
