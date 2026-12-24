//! The deployment a lockstep host drives, against the Java one: tests/vectors/EmbeddedRun.java starts the deployment
//! jar's `EmbeddedDeployment` on a spec and takes the bus's exchange a few times; the same spec here, on a database of
//! its own on the same Postgres, gives what each world posted at each exchange, byte for byte, and the deployment's
//! rows (`EmbeddedDeployment.rows`). Needs the test data root (`FASTRSC_DATA_ROOT`), Postgres's binaries and the Java
//! server's jar with the deployment jar beside it (`FASTRSC_DEPLOYMENT_JAR` names another).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../world/tests/common/mod.rs"]
mod world_common;

use common::Postgres;
use fastrsc_backbone::database::{self, Config};
use fastrsc_daemon::embedded_deployment::EmbeddedDeployment;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const STEPS: usize = 3;

fn deployment_jar(server: &Path) -> PathBuf {
    let path = std::env::var("FASTRSC_DEPLOYMENT_JAR")
        .map_or_else(|_| server.with_file_name("fastrsc-deployment.jar"), PathBuf::from);
    assert!(path.is_file(), "no deployment jar at {} (FASTRSC_DEPLOYMENT_JAR names another)", path.display());
    path
}

fn spec(pg: &Postgres, database: &str, bus: &str) -> BTreeMap<String, String> {
    let mut s: BTreeMap<String, String> = [
        ("database.url", format!("jdbc:postgresql://{}/{database}", pg.host())),
        ("database.user", "postgres".to_string()),
        ("database.pool", "6".to_string()),
        ("bus", bus.to_string()),
        ("realms", "radium, kimchi".to_string()),
        ("worlds", "2, 1".to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    for (n, name, realm) in [(1, "One", "radium"), (2, "Two", "radium")] {
        let at = format!("world.{n}.");
        s.insert(format!("{at}name"), name.to_string());
        s.insert(format!("{at}realm"), realm.to_string());
        s.insert(format!("{at}conf"), "uranium.conf".to_string());
        s.insert(format!("{at}store_lanes"), "2".to_string());
        s.insert(format!("{at}override.server_port"), "0".to_string());
    }
    s
}

fn scratch(pg: &Postgres, prefix: &str) -> String {
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc embedded"), prefix)
        .expect("a scratch database");
    made.database
}

fn java(jar: &Path, root: &Path, logs: &Path, spec: &BTreeMap<String, String>) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/EmbeddedRun.java");
    let out = Command::new(common::java())
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .arg(root)
        .arg(logs)
        .arg(STEPS.to_string())
        .args(spec.iter().map(|(k, v)| format!("{k}={v}")))
        .output()
        .expect("java runs");
    assert!(out.status.success(), "EmbeddedRun failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).expect("text").lines().filter(|l| !l.starts_with('[')).collect::<Vec<_>>().join("\n")
}

fn rust(root: &Path, logs: &Path, spec: &BTreeMap<String, String>) -> String {
    let mut d = EmbeddedDeployment::start(root, logs, spec).expect("the deployment starts");
    let mut out = vec![format!("worlds {}", d.worlds().iter().map(ToString::to_string).collect::<Vec<_>>().join(" "))];
    for s in 0..STEPS {
        out.push(format!("exchange {s}"));
        for posted in d.exchange().expect("the exchange") {
            out.push(posted.iter().map(|b| format!("{b:02x}")).collect());
        }
    }
    out.push(format!("rows {}", d.rows().expect("the rows")));
    d.close();
    out.join("\n")
}

fn compare(bus: &str) {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let Some(server) = common::server_jar() else { return };
    let jar = deployment_jar(&server);
    let pg = Postgres::start(&bin);
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("embedded-{bus}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&logs);
    let expected = java(&jar, &root, &logs.join("java"), &spec(&pg, &scratch(&pg, "ejava"), bus));
    let actual = rust(&root, &logs.join("rust"), &spec(&pg, &scratch(&pg, "erust"), bus));
    let (e, a): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), actual.lines().collect());
    for (i, (e, a)) in e.iter().zip(&a).enumerate() {
        assert_eq!(e, a, "line {i}");
    }
    assert_eq!(e.len(), a.len(), "lines:\n{expected}\n--\n{actual}");
}

#[test]
fn the_memory_bus_s_exchanges_and_rows_are_java_s() {
    compare("memory");
}

#[test]
fn the_postgres_bus_s_exchanges_and_rows_are_java_s() {
    compare("postgres");
}
