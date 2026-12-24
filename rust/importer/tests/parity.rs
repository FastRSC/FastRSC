//! The Rust importer against the Java one (fastrsc.backbone.importer on the deployment's jar,
//! tests/parity/ImportParity.java): the same sources (upstream's SQLite, upstream's MySQL on MariaDB, a signed website
//! export) imported into two scratch databases of one Postgres, under the same config, give the same reports, send
//! Postgres the same statements with the same parameters in the same order, and leave the same rows; and the name
//! rules refuse the same names for the same reasons.

mod support;

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_backbone::rows;
use fastrsc_importer::upstream_schema::UpstreamSchema;
use fastrsc_importer::{
    Candidate, ImportReport, Importer, Source, import_cli, import_policy, importer, website_export,
};
use pgp::ser::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use support::TempDir;
use support::common::{self, Postgres};
use support::exports::{key, sign, zip};
use support::importer_test::*;
use support::mysql_importer_test::round_trip_accounts;
use support::upstream::{self, UpstreamMysql};
use support::{inputs, pg};

/// When the sources were read, the same for both importers.
const READ_AT: i64 = 1_731_000_000_000;

/// The deployment's jar: `FASTRSC_DEPLOYMENT_JAR`, else `:backbone:fatJar`'s in this checkout.
fn deployment_jar() -> Option<PathBuf> {
    let path = std::env::var("FASTRSC_DEPLOYMENT_JAR").map_or_else(
        |_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../backbone/build/libs/fastrsc-deployment.jar")),
        PathBuf::from,
    );
    if path.is_file() {
        return Some(path);
    }
    let what = format!(
        "no deployment jar at {} (:backbone:fatJar builds it, FASTRSC_DEPLOYMENT_JAR names another)",
        path.display()
    );
    if common::public_mode() {
        eprintln!("skipped: {what}");
        return None;
    }
    panic!("{what}; FASTRSC_PUBLIC=true skips the tests that need it");
}

/// Runs the Java side on the jar; its standard output.
fn import_parity(jar: &Path, args: &[&str]) -> String {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/ImportParity.java");
    let ran = Command::new(common::java())
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .args(args)
        .output()
        .expect("java starts");
    let out = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(ran.status.success(), "ImportParity {args:?} failed:\n{out}\n{}", String::from_utf8_lossy(&ran.stderr));
    out
}

// ---- the name rules ----

/// Names at each of the rules' edges: the characters, the lengths, the staff words, the reserved names and the names
/// only an Admin gives.
const NAMES: [&str; 40] = [
    "",
    " ",
    "a",
    "ab",
    "Zezima",
    "abcdefghijkl",
    "abcdefghijklm",
    " Zezima",
    "Zezima ",
    "Zez  ima",
    "Zez_ima",
    "Zez-ima",
    "a,b",
    "a, b",
    "a,\tb",
    "a\tb",
    "=x=",
    "Zoë",
    "mod",
    "Mod",
    "Mod Bob",
    "Bob mod",
    "Modbob",
    "m0d",
    "moderator",
    "global",
    "Global",
    "Global Bob",
    "admin",
    "Admin Bob",
    "administrator",
    "jagex",
    "Jagex Bob",
    "java",
    "owner",
    "invalid name",
    "i",
    "o",
    "fune",
    "Fune",
];

#[test]
fn the_name_rules_are_the_java_importers() {
    let Some(jar) = deployment_jar() else { return };
    let dir = TempDir::new();
    let file = dir.resolve("names.txt");
    std::fs::write(&file, NAMES.iter().map(|n| format!("{n}\n")).collect::<String>()).expect("the names");
    let java = import_parity(&jar, &["names", file.to_str().expect("a path")]);
    let mut rust = String::new();
    for name in NAMES {
        rust.push_str(name);
        for bits in 0..8 {
            let (m, global, admin) = (bits & 4 != 0, bits & 2 != 0, bits & 1 != 0);
            let code = importer::name_rule_code(name, m, global, admin).unwrap_or("null");
            let rule = importer::name_rule_given(name, m, global, admin).unwrap_or_else(|| "null".to_string());
            rust.push_str(&format!("\t{code}\t{rule}"));
        }
        rust.push('\n');
    }
    let (j, r): (Vec<&str>, Vec<&str>) = (java.lines().collect(), rust.lines().collect());
    assert_eq!(NAMES.len(), j.len(), "{java}");
    for (j, r) in j.iter().zip(&r) {
        assert_eq!(j, r);
    }
}

// ---- the imports ----

/// The deployment config both importers read: Uranium's shape for Radium, Cabbage's for Kimchi, three sources mapped,
/// Super Moderators (group 2) made Moderators, the market carried.
fn deployment_properties(pg: &Postgres, config: &Config, data_root: &Path) -> String {
    format!(
        "database.url = jdbc:postgresql://{}/{}\n\
         database.user = postgres\n\
         database.pool = 4\n\
         bus = postgres\n\
         expiry_seconds = 30\n\
         heartbeat_seconds = 5\n\
         bus_retention_minutes = 10\n\
         realms = radium, kimchi\n\
         world.1.name = Uranium\n\
         world.1.realm = radium\n\
         world.1.data_root = {root}\n\
         world.1.conf = uranium.conf\n\
         world.3.name = Cabbage\n\
         world.3.realm = kimchi\n\
         world.3.data_root = {root}\n\
         world.3.conf = rsccabbage.conf\n\
         import.uranium = radium\n\
         import.cabbage = kimchi\n\
         import.coleslaw = kimchi\n\
         import_group.2 = 3\n\
         import_market = carry\n",
        pg.host(),
        config.database,
        root = data_root.display()
    )
}

/// `ImportParity.run`: the config's deployment, the steps imported into it in their order, each report after its
/// number.
fn rust_run(file: &Path, read_at: i64, steps: &Path, scratch: &Path) -> String {
    let config = DeploymentConfig::read(file).unwrap_or_else(|e| panic!("{e}"));
    let policy = import_policy::configured(&config.imports, &import_cli::properties(file).expect("the properties"))
        .expect("the policy");
    let mut renamed = HashSet::new();
    let mut names = move |c: &Candidate, refused: Option<&str>| -> Option<String> {
        match refused {
            None => Some(c.username.clone()),
            Some(_) => renamed
                .insert(format!("{} {}", c.source_server, c.source_account))
                .then(|| format!("Re{}{}", &c.source_server[..2], c.source_account)),
        }
    };
    let db = Database::open(config.database.clone()).unwrap_or_else(|e| panic!("{e}"));
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_secs(1)));
    let d = Deployment::new(db, bus, config.expiry, config.bus_retention);
    let mut out = String::new();
    for realm in &config.realms {
        d.define_realm(realm).unwrap_or_else(|e| panic!("{e}"));
    }
    let importer = Importer::new(&d, policy, import_cli::realms(&config).expect("the realms"));
    let mut n = 0;
    for line in std::fs::read_to_string(steps).expect("the steps").lines() {
        if line.is_empty() {
            continue;
        }
        let a: Vec<&str> = line.split('\t').collect();
        n += 1;
        out.push_str(&format!("--- {n}\n"));
        let report: Result<ImportReport, String> = match a[0] {
            "sqlite" => UpstreamSchema::sqlite(Path::new(a[1])).map_err(|e| e.to_string()).and_then(|mut src| {
                let r = importer.import_all(&mut src, &Source::database(a[2], read_at), &mut names);
                let closed = src.close();
                let r = r.map_err(|e| e.to_string())?;
                closed.map_err(|e| e.to_string())?;
                Ok(r)
            }),
            "mysql" => UpstreamSchema::mysql(a[1], a[2], a[3], a[4]).map_err(|e| e.to_string()).and_then(|mut src| {
                let r = importer.import_all(&mut src, &Source::database(a[5], read_at), &mut names);
                let closed = src.close();
                let r = r.map_err(|e| e.to_string())?;
                closed.map_err(|e| e.to_string())?;
                Ok(r)
            }),
            "website" => std::fs::File::open(a[2])
                .map_err(|e| e.to_string())
                .and_then(|f| website_export::keys(f).map_err(|e| e.to_string()))
                .and_then(|keys| {
                    website_export::read(Path::new(a[1]), &website_export::trusting(keys)).map_err(|e| e.to_string())
                })
                .and_then(|contents| {
                    website_export::import_into(&importer, &contents, scratch, &mut names).map_err(|e| e.to_string())
                }),
            other => panic!("{other}"),
        };
        match report {
            Ok(r) => out.push_str(&r.to_string()),
            Err(_) => out.push_str("failed\n"),
        }
    }
    d.close();
    out
}

/// A statement the server logged: the connection's application name, the text, and its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Statement {
    application: String,
    text: String,
    parameters: Vec<String>,
}

/// A logged parameter's text as either driver's sending reads back: a boolean, a number and an array's elements each
/// in one form, whichever of the text and the binary format carried it.
fn canonical(value: &str) -> String {
    if value.starts_with('{') && value.ends_with('}') {
        return format!(
            "{{{}}}",
            elements(&value[1..value.len() - 1]).iter().map(|e| canonical(e)).collect::<Vec<_>>().join(",")
        );
    }
    match value {
        "TRUE" | "true" | "t" | "1" => return "t|1".to_string(),
        "FALSE" | "false" | "f" | "0" => return "f|0".to_string(),
        _ => {}
    }
    if value.contains('.')
        && let Ok(number) = value.parse::<f64>()
    {
        return format!("{number}");
    }
    value.to_string()
}

/// An array literal's elements, their quotes taken off: the JDBC driver quotes where the server's own text does not.
fn elements(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut element = String::new();
    let mut any = false;
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                any = true;
                while let Some(quoted) = chars.next() {
                    match quoted {
                        '\\' => element.extend(chars.next()),
                        '"' => break,
                        other => element.push(other),
                    }
                }
            }
            ',' => {
                out.push(std::mem::take(&mut element));
                any = false;
            }
            other => {
                any = true;
                element.push(other);
            }
        }
    }
    if any || !out.is_empty() {
        out.push(element);
    }
    out
}

/// `Parameters: $1 = 'a', $2 = NULL` as each parameter's canonical text.
fn parameters(detail: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = detail;
    while let Some(at) = rest.find(" = ") {
        rest = &rest[at + 3..];
        if let Some(quoted) = rest.strip_prefix('\'') {
            let mut value = String::new();
            let mut chars = quoted.char_indices();
            let mut end = quoted.len();
            while let Some((i, ch)) = chars.next() {
                if ch == '\'' {
                    if quoted[i + 1..].starts_with('\'') {
                        value.push('\'');
                        chars.next();
                    } else {
                        end = i + 1;
                        break;
                    }
                } else {
                    value.push(ch);
                }
            }
            out.push(canonical(&value));
            rest = &quoted[end..];
        } else {
            out.push("NULL".to_string());
        }
    }
    out
}

/// The statements the server logged on `database`, in order.
fn statements(log: &str, database: &str) -> Vec<Statement> {
    let mut records: Vec<(String, String, String)> = Vec::new();
    for line in log.lines() {
        let fields: Vec<&str> = line.splitn(5, '|').collect();
        if fields.len() == 5 && fields[0].is_empty() && fields[1].chars().all(|c| c.is_ascii_digit()) {
            records.push((fields[2].to_string(), fields[3].to_string(), fields[4].trim_start().to_string()));
        } else if let Some(last) = records.last_mut() {
            last.2.push('\n');
            last.2.push_str(line.trim_start_matches('\t'));
        }
    }
    let mut out: Vec<Statement> = Vec::new();
    for (db, application, message) in records {
        if db != database {
            continue;
        }
        if let Some(statement) = message.strip_prefix("LOG:  ") {
            let text = if let Some(simple) = statement.strip_prefix("statement: ") {
                simple
            } else if let Some(executed) = statement.strip_prefix("execute ") {
                executed.split_once(": ").map_or("", |named| named.1)
            } else {
                continue;
            };
            out.push(Statement { application, text: text.to_string(), parameters: Vec::new() });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    out
}

/// Every table's rows as text, a line for its columns first.
fn rows_of(config: &Config) -> Vec<String> {
    let db = Database::reader(Config { application_name: "fastrsc test".to_string(), ..config.clone() });
    let mut out = Vec::new();
    for table in rows::tables_text(&db, &[]).expect("the rows read") {
        out.push(format!("{} ({})", table.name, table.columns.join(",")));
        out.extend(table.lines.into_iter().map(|l| format!("{}\t{l}", table.name)));
    }
    db.close();
    out
}

/// The first line that differs between `java` and `rust`, as text for a failure.
fn first_difference<T: std::fmt::Debug + PartialEq>(what: &str, java: &[T], rust: &[T]) -> Option<String> {
    (0..java.len().max(rust.len())).find(|&i| java.get(i) != rust.get(i)).map(|i| {
        format!(
            "{what}: item {} of {} (java) and {} (rust) differs:\n  java: {:?}\n  rust: {:?}",
            i + 1,
            java.len(),
            rust.len(),
            java.get(i),
            rust.get(i)
        )
    })
}

#[test]
fn an_import_is_the_java_importers() {
    let Some(jar) = deployment_jar() else { return };
    let Some(data_root) = inputs::data_root() else { return };
    let dir = TempDir::new();
    let Some(lite) = upstream::create(&dir.resolve("upstream.db"), true) else { return };
    let Some(my) = UpstreamMysql::create() else { return };
    let Some(server) = pg::server() else { return };

    // The sources: ImporterTest's and MysqlImporterTest's accounts with presets, in SQLite and in MySQL; Zezima in a
    // website export signed by a key both importers are given.
    round_trip_accounts(&lite);
    presetter(&lite, 30, "Presetter", false);
    round_trip_accounts(&my);
    presetter(&my, 30, "Presetter", true);
    let Some(exported) = upstream::create(&dir.resolve("playerdata.db"), true) else { return };
    zezima(&exported, 77);
    let metadata = "Server: cabbage\nTimestamp: 1731500000000\nMuted: -1\nBanned: 0\nOffences: 2\n";
    let inner: Vec<(&str, Vec<u8>)> = vec![
        ("playerdata.db", std::fs::read(dir.resolve("playerdata.db")).expect("the database")),
        ("playerdata.sql", b"INSERT INTO players ...".to_vec()),
        ("metadata.txt", metadata.as_bytes().to_vec()),
    ];
    let mut outer = inner.clone();
    outer.push(("data.zip.gpg", sign(key(), &zip(&inner))));
    let export = dir.resolve("cabbage-zezima-2024-11-13_12-00-00.zip");
    std::fs::write(&export, zip(&outer)).expect("the export");
    let trusted = dir.resolve("trusted.gpg");
    std::fs::write(&trusted, key().to_public_key().to_bytes().expect("the public key")).expect("the key file");

    // Each source once, the SQLite one again under another server (its names then taken, each chosen again), the
    // export, the first again (each a repeat), and a source the config maps to no realm.
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let lite_file = path(&dir.resolve("upstream.db"));
    let steps = [
        format!("sqlite\t{lite_file}\turanium"),
        format!("sqlite\t{lite_file}\tcabbage"),
        format!("mysql\t{}\troot\t\t\tcoleslaw", my.url()),
        format!("website\t{}\t{}", path(&export), path(&trusted)),
        format!("sqlite\t{lite_file}\turanium"),
        format!("sqlite\t{lite_file}\tpreservation"),
    ];
    let steps_file = dir.resolve("steps.tsv");
    std::fs::write(&steps_file, steps.iter().map(|s| format!("{s}\n")).collect::<String>()).expect("the steps");

    let (java_config, rust_config) = (pg::fresh(&server), pg::fresh(&server));
    let (java_props, rust_props) = (dir.resolve("java.properties"), dir.resolve("rust.properties"));
    std::fs::write(&java_props, deployment_properties(&server, &java_config, &data_root)).expect("written");
    std::fs::write(&rust_props, deployment_properties(&server, &rust_config, &data_root)).expect("written");
    let (java_scratch, rust_scratch) = (dir.resolve("java-scratch"), dir.resolve("rust-scratch"));
    std::fs::create_dir_all(&java_scratch).expect("a scratch directory");
    std::fs::create_dir_all(&rust_scratch).expect("a scratch directory");

    let read_at = READ_AT.to_string();
    let java = import_parity(&jar, &["run", &path(&java_props), &read_at, &path(&steps_file), &path(&java_scratch)]);
    let rust = rust_run(&rust_props, READ_AT, &steps_file, &rust_scratch);
    let mut failures = Vec::new();
    let (jr, rr): (Vec<&str>, Vec<&str>) = (java.lines().collect(), rust.lines().collect());
    println!("reports: {} lines by the Java importer, {} by the Rust one", jr.len(), rr.len());
    failures.extend(first_difference("the reports", &jr, &rr));
    if !java.contains("imported") {
        failures.push(format!("the Java importer imported nothing:\n{java}"));
    }

    let (java_rows, rust_rows) = (rows_of(&java_config), rows_of(&rust_config));
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(first_difference("the tables' rows", &java_rows, &rust_rows));

    // Left out: the JDBC driver's and its pool's own at a connection's start and when one is lent (its settings, the
    // isolation level read, the empty query that tests it), and the test's own reads.
    let log = server.statements();
    let ours = |s: &Statement| {
        !s.text.is_empty()
            && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
            && !s.text.starts_with("SET extra_float_digits")
            && !s.text.starts_with("SET application_name")
            && s.application != "fastrsc test"
    };
    let java_statements: Vec<Statement> = statements(&log, &java_config.database).into_iter().filter(ours).collect();
    let rust_statements: Vec<Statement> = statements(&log, &rust_config.database).into_iter().filter(ours).collect();
    println!("statements: {} by the Java importer, {} by the Rust one", java_statements.len(), rust_statements.len());
    failures.extend(first_difference("the statements", &java_statements, &rust_statements));
    if std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok() {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}\n")).collect::<String>();
        let kept = std::env::temp_dir().join(format!("fastrsc-import-parity-{}", std::process::id()));
        std::fs::create_dir_all(&kept).expect("a directory");
        std::fs::write(kept.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(kept.join("rust.statements"), show(&rust_statements)).expect("written");
        std::fs::write(kept.join("java.report"), &java).expect("written");
        std::fs::write(kept.join("rust.report"), &rust).expect("written");
        std::fs::write(kept.join("java.rows"), java_rows.join("\n")).expect("written");
        std::fs::write(kept.join("rust.rows"), rust_rows.join("\n")).expect("written");
        println!("kept in {}", kept.display());
    }
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}
