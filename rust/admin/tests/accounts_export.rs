//! AccountsTest's website export: an export imported once, under the deployment's import rules, through the accounts
//! on the importer's test exports (`Exports`, the importer's test support).

#[path = "../../importer/tests/support/mod.rs"]
mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use fastrsc_admin::accounts::{Accounts, Error, RealmRules, Refusal, Trusted};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_importer::import_policy;
use fastrsc_importer::importer::Importer;
use pgp::composed::{KeyType, SecretKeyParamsBuilder, SignedSecretKey};
use support::upstream::{self, UpstreamDb};
use support::{TempDir, exports, importer_test, pg};

/// `AccountsTest.NOW`.
const NOW: i64 = 1_794_618_000_000;

/// `AccountsTest.accounts`: both realms under upstream's rules, an export's Cabbage and Uranium imported into the
/// Kimchi and Radium realms, trusting `key` alone.
fn accounts(d: &Deployment, key: &'static SignedSecretKey, scratch: &Path) -> Arc<Accounts> {
    let mut sources = BTreeMap::new();
    sources.insert("cabbage".to_string(), pg::KIMCHI.to_string());
    sources.insert("uranium".to_string(), pg::RADIUM.to_string());
    let policy = import_policy::builder().realms(&sources).build();
    let trusted: Trusted = Arc::new(exports::trusting_only(key));
    Accounts::new(
        d.clone(),
        vec![(pg::RADIUM.to_string(), RealmRules::DEFAULT), (pg::KIMCHI.to_string(), RealmRules::DEFAULT)],
        Box::new(move |d| Ok(Importer::new(d, policy.clone(), importer_test::realms()))),
        trusted,
        scratch.to_path_buf(),
        Arc::new(|| NOW),
    )
}

/// `Exports.export`: an export's outer zip: the seeded player's database, metadata.txt naming `server`, all signed by
/// `key`.
fn export(dir: &TempDir, key: &SignedSecretKey, server: &str, seed: impl FnOnce(&dyn UpstreamDb)) -> Option<Vec<u8>> {
    let db = dir.resolve("playerdata.db");
    let _ = std::fs::remove_file(&db);
    seed(&upstream::create(&db, true)?);
    let metadata = format!("Server: {server}\nTimestamp: 1731500000000\nMuted: 0\nBanned: 0\nOffences: 0\n");
    let inner = vec![
        ("playerdata.db", std::fs::read(&db).expect("the database")),
        ("playerdata.sql", b"INSERT INTO players ...".to_vec()),
        ("metadata.txt", metadata.into_bytes()),
    ];
    std::fs::remove_file(&db).expect("removed");
    let signed = exports::sign(key, &exports::zip(&inner));
    let mut outer = inner;
    outer.push(("data.zip.gpg", signed));
    Some(exports::zip(&outer))
}

/// Another signing key, as `Exports.key()` makes one each call: RSA, 2,048 bits.
fn fresh_key() -> SignedSecretKey {
    SecretKeyParamsBuilder::default()
        .key_type(KeyType::Rsa(2048))
        .can_certify(true)
        .can_sign(true)
        .primary_user_id("Other Test <other@test.invalid>".into())
        .build()
        .expect("the key's parameters")
        .generate(&mut rand::rng())
        .expect("a key")
}

fn refusal<T: std::fmt::Debug>(r: Result<T, Error>) -> (Refusal, String) {
    match r {
        Err(Error::Refused(r)) => (r.kind(), r.message().to_string()),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn an_export_imports_once_under_the_rules() {
    let Some(server) = pg::server() else { return };
    let config = pg::fresh(&server);
    let deployment = pg::deployment(&config, "accounts test", Mode::Stepped);
    let dir = TempDir::new();
    let key = exports::key();
    let accounts = accounts(&deployment, key, dir.path());

    let Some(zezima) = export(&dir, key, "Cabbage", |db| importer_test::zezima(db, 77)) else { return };
    let in_ = accounts.import_export(&zezima, None).expect("imported");
    assert_eq!("Zezima", in_.username);
    assert_eq!(Some(pg::KIMCHI), in_.entry.realm.as_deref());
    let (kind, message) = refusal(accounts.import_export(&zezima, Some("Zezima Two")));
    assert_eq!(Refusal::Repeat, kind);
    assert!(message.starts_with("refused at repeat: imported before"), "{message}");

    let mod_ = export(&dir, key, "Uranium", |db| upstream::account(db, 5, "Mod Steve", ", group_id", ", 3", &[]))
        .expect("the schema");
    let (kind, message) = refusal(accounts.import_export(&mod_, None));
    assert_eq!(Refusal::Rules, kind);
    assert_eq!("refused at name: Mod Steve is not allowed, and no other name was chosen", message);
    assert_eq!(Refusal::Taken, refusal(accounts.import_export(&mod_, Some("zezima"))).0);
    let steve = accounts.import_export(&mod_, Some("Steve")).expect("imported");
    assert_eq!("Steve", steve.username);
    assert!(
        steve.entry.warnings.iter().any(|w| w == "source group 3 (Moderator) imported as 10"),
        "{:?}",
        steve.entry.warnings
    );
    assert_eq!(
        vec!["Steve 10 Mod Steve"],
        pg::query(
            deployment.db(),
            "SELECT a.username, u.rank, a.former_name FROM accounts a JOIN users u ON u.id = a.user_id JOIN characters c ON c.account_id = a.id WHERE a.username = 'Steve'"
        )
    );

    let other_key: &'static SignedSecretKey = Box::leak(Box::new(fresh_key()));
    let other = self::accounts(&deployment, other_key, dir.path());
    let someone =
        export(&dir, key, "Cabbage", |db| upstream::account(db, 9, "Someone", "", "", &[])).expect("the schema");
    assert_eq!(Refusal::BadExport, refusal(other.import_export(&someone, None)).0);
    assert_eq!(Refusal::BadExport, refusal(accounts.import_export(b"not a zip", None)).0);
    assert!(!accounts.lookup("Zezima").expect("found").imports.is_empty());
    deployment.close();
}
