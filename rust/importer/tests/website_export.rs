//! The website's export (design §9): only a signed inner zip is read, and its player imports with its metadata.
//! `WebsiteExportTest`'s cases (backbone/src/test/java/fastrsc/backbone/importer/WebsiteExportTest.java), each with
//! its expectations.

mod support;

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_importer::website_export::{self, Contents, ExportError};
use fastrsc_importer::{
    Candidate, ImportPolicy, Importer, MarketDecision, Outcome, Sanctions, import_policy, name_chooser,
};
use fastrsc_server::persist::CharacterStore;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use support::TempDir;
use support::exports::{key, key_id, rewrite, sign, trusting_only, zip};
use support::importer_test::*;
use support::pg::{self, KIMCHI};
use support::upstream::{self, account, sql};

fn old_names() -> impl FnMut(&Candidate, Option<&str>) -> Option<String> {
    name_chooser::old_name
}

/// An export as PlayerExportService writes one: the player's row with its sanctions reset, metadata beside it.
fn inner(dir: &TempDir, muted: &str) -> Option<Vec<(&'static str, Vec<u8>)>> {
    let db = dir.resolve("playerdata.db");
    let _ = std::fs::remove_file(&db);
    zezima(&upstream::create(&db, true)?, 77);
    let metadata = format!(
        "Server: cabbage\nTimestamp: 1731500000000\nMuted: {muted}\nBanned: 0\nOffences: 2\n\
         GPG Link: https://rsc.vet/openrsc-gpg-public-key-2023-02-16.key\n"
    );
    Some(vec![
        ("playerdata.db", std::fs::read(&db).expect("the database")),
        ("playerdata.sql", b"INSERT INTO players ...".to_vec()),
        ("metadata.txt", metadata.into_bytes()),
    ])
}

/// The outer zip: `inner`'s files, those of `overrides` in their place, and `gpg` as data.zip.gpg.
fn export(
    dir: &TempDir,
    inner: &[(&'static str, Vec<u8>)],
    gpg: Vec<u8>,
    overrides: &[(&'static str, Vec<u8>)],
) -> PathBuf {
    let mut outer: Vec<(&str, Vec<u8>)> = inner.to_vec();
    for (name, bytes) in overrides {
        match outer.iter_mut().find(|(n, _)| n == name) {
            Some(e) => e.1 = bytes.clone(),
            None => outer.push((name, bytes.clone())),
        }
    }
    outer.push(("data.zip.gpg", gpg));
    let p = dir.resolve("cabbage-zezima-2024-11-13_12-00-00.zip");
    std::fs::write(&p, zip(&outer)).expect("the export");
    p
}

fn refused(r: Result<Contents, ExportError>) -> String {
    match r {
        Err(ExportError::Refused(m)) => m,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn reads_only_the_signed_inner_zip() {
    let dir = TempDir::new();
    let Some(inner) = inner(&dir, "0") else { return };
    let key = key();
    let p = export(
        &dir,
        &inner,
        sign(key, &zip(&inner)),
        &[("metadata.txt", b"Server: preservation\nTimestamp: 1\n".to_vec())],
    );
    let c = website_export::read(&p, &trusting_only(key)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!("cabbage", c.server());
    assert_eq!(Ok(1_731_500_000_000), c.timestamp());
    assert_eq!(Ok(Sanctions::new("0", "0", 2)), c.sanctions());
    assert_eq!(inner[0].1, c.playerdata_db);
    assert_eq!(key_id(key), c.signer);
}

#[test]
fn a_tampered_or_untrusted_export_is_refused() {
    let dir = TempDir::new();
    let Some(inner) = inner(&dir, "0") else { return };
    let key = key();
    let signed = sign(key, &zip(&inner));
    let trusted = trusting_only(key);
    let untrusted = export(&dir, &inner, signed.clone(), &[]);
    let e = refused(website_export::read(&untrusted, &|_| None));
    assert!(e.contains("not trusted"), "{e}");
    // The same message rewritten uncompressed still checks; with one bit of its data flipped it does not.
    let p = export(&dir, &inner, rewrite(&signed, false), &[]);
    assert_eq!("cabbage", website_export::read(&p, &trusted).unwrap_or_else(|e| panic!("{e}")).server());
    let tampered = export(&dir, &inner, rewrite(&signed, true), &[]);
    let e = refused(website_export::read(&tampered, &trusted));
    assert!(e.contains("does not check"), "{e}");
}

/// An export's zips hold at most 32 entries, and their entries together at most a hundred times the zip's bytes past
/// 1 MiB, and 64 MiB at most: a zip past either is refused before its signature is read.
/// A deliberate deviation (design §2, D-export-bounds).
#[test]
fn a_zip_of_too_many_entries_or_inflating_too_far_is_refused() {
    let names: Vec<String> = (0..33).map(|i| format!("e{i}")).collect();
    let many: Vec<(&str, Vec<u8>)> = names.iter().map(|n| (n.as_str(), Vec::new())).collect();
    let none = |_| None;
    assert_eq!("the zip holds more than 32 entries", refused(website_export::from_bytes(&zip(&many), &none)));
    assert_eq!("no data.zip.gpg in the export", refused(website_export::from_bytes(&zip(&many[..32]), &none)));

    let bomb = zip(&[("zeros", vec![0; 8 << 20])]);
    let in_all = "the zip's entries hold more than 1048576 bytes in all";
    assert_eq!(in_all, refused(website_export::from_bytes(&bomb, &none)));
    let spread = zip(&[("a", vec![0; 600 << 10]), ("b", vec![0; 600 << 10])]);
    assert_eq!(in_all, refused(website_export::from_bytes(&spread, &none)));
    let fits = zip(&[("a", vec![0; 1 << 20])]);
    assert_eq!("no data.zip.gpg in the export", refused(website_export::from_bytes(&fits, &none)));

    assert_eq!(1 << 20, website_export::in_all(10_000));
    assert_eq!(100 * 400_000, website_export::in_all(400_000));
    assert_eq!(64 << 20, website_export::in_all(16 << 20));
}

/// The key the website signs with parses from the copy shipped beside the importer.
#[test]
fn the_websites_key_is_shipped() {
    let keys = website_export::website_keys().unwrap_or_else(|e| panic!("{e}"));
    assert!(keys.public_key(0x2E32_25A8_8AD9_2DF1).is_some());
    assert!(website_export::trusting(keys)(0x2E32_25A8_8AD9_2DF1).is_some());
}

fn gpg(home: &Path, args: &[&str]) {
    let ran = std::process::Command::new("gpg")
        .arg("--homedir")
        .arg(home)
        .arg("--quiet")
        .args(args)
        .output()
        .expect("gpg runs");
    assert!(
        ran.status.success(),
        "gpg {} failed: {}{}",
        args.join(" "),
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// `gpgconf --kill all` for `home`'s agent when the test ends, as the Java test's `finally` does.
struct Agent(PathBuf);

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = std::process::Command::new("gpgconf").arg("--homedir").arg(&self.0).args(["--kill", "all"]).output();
    }
}

/// An export signed by gpg itself, as the website's gpg.php does: verified and imported, its metadata recorded.
#[test]
fn a_gpg_signed_export_imports() {
    let has_gpg = Path::new("/usr/bin/gpg").is_file() || Path::new("/bin/gpg").is_file();
    if !has_gpg {
        if support::common::public_mode() {
            eprintln!("skipped: no /usr/bin/gpg or /bin/gpg");
            return;
        }
        panic!("no /usr/bin/gpg or /bin/gpg: install GnuPG");
    }
    let dir = TempDir::new();
    let Some(inner) = inner(&dir, "-1") else { return };
    let Some(server) = pg::server() else { return };
    let home = dir.resolve("gnupg");
    std::fs::create_dir_all(&home).expect("gpg's home");
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).expect("gpg's home private");
    }
    let _agent = Agent(home.clone());
    gpg(
        &home,
        &[
            "--batch",
            "--passphrase",
            "",
            "--quick-gen-key",
            "Export Test <export@test.invalid>",
            "rsa2048",
            "sign",
            "never",
        ],
    );
    let data = dir.resolve("data.zip");
    std::fs::write(&data, zip(&inner)).expect("data.zip");
    let signed = dir.resolve("data.zip.gpg");
    gpg(
        &home,
        &[
            "--batch",
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            "",
            "--output",
            signed.to_str().expect("a path"),
            "--sign",
            data.to_str().expect("a path"),
        ],
    );
    let public = dir.resolve("pub.gpg");
    gpg(&home, &["--batch", "--output", public.to_str().expect("a path"), "--export"]);
    let keys = website_export::keys(std::fs::File::open(&public).expect("the key")).unwrap_or_else(|e| panic!("{e}"));
    let p = export(&dir, &inner, std::fs::read(&signed).expect("the signed zip"), &[]);
    let c = website_export::read(&p, &website_export::trusting(keys)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Ok(Sanctions::new("0", "-1", 2)), c.sanctions());

    let d = Closing(pg::deployment(&pg::fresh(&server), "export import", Mode::Stepped));
    let policy = mapping(&[("cabbage", KIMCHI)]);
    let importer = Importer::new(&d.0, policy, realms());
    let mut named = |_: &Candidate, refused: Option<&str>| -> Option<String> {
        refused.is_none().then(|| "Zezima Two".to_string())
    };
    let r = website_export::import_into(&importer, &c, dir.path(), &mut named).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(1, r.imported().len(), "{r}");
    assert_eq!(
        strings(&["website-export cabbage 77 Zezima 1731500000000 true kimchi 0 -1 2"]),
        pg::query(
            d.0.db(),
            "SELECT i.source_kind, i.source_server, i.source_account, i.source_username, i.exported_ms, i.signed, r.name, \
             i.source_banned, i.source_muted, i.source_offences FROM imports i JOIN realms r ON r.id = i.realm"
        )
    );
    // The export's mute and offences are recorded and ignored, its name the one chosen.
    assert_eq!(strings(&["0"]), pg::query(d.0.db(), SANCTIONED));
    assert_eq!(strings(&["Zezima Two Zezima"]), pg::query(d.0.db(), "SELECT username, former_name FROM accounts"));
    let again =
        website_export::import_into(&importer, &c, dir.path(), &mut old_names()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Some("repeat"), again.entries[0].hook.as_deref(), "{again}");
    // Skill 19, the realm's twentieth.
    assert_eq!(
        strings(&["9 9 1200"]),
        pg::query(d.0.db(), "SELECT skill_cur[20], skill_max[20], skill_xp[20] FROM characters")
    );
}

/// The deployment, closed when the test ends (try-with-resources).
struct Closing(Deployment);

impl Drop for Closing {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// A preset's bytes as upstream writes them: 99 coins to load, a dagger to wear.
fn preset() -> Vec<String> {
    preset_hex(&[[0, 10, 99, 0]], &[[4, 62, 1, 0]]).split('/').map(str::to_string).collect()
}

/// An export shaped as the website's are: every item with the durability upstream makes it with, a listing its
/// seller cancelled, and in the metadata a ban that ran out before the export. Only a durability upstream never
/// makes is kept aside; the cancelled listing has nothing left to sell, so it is kept aside, not carried, as the
/// report says; the ban is recorded and makes no sanction.
#[test]
fn an_export_shaped_as_the_websites_imports_what_it_holds() {
    let dir = TempDir::new();
    let db = dir.resolve("playerdata.db");
    let Some(fixture) = upstream::create(&db, true) else { return };
    let Some(server) = pg::server() else { return };
    let key = key();
    let preset = preset();
    account(
        &fixture,
        42,
        "Trader",
        ", email, login_date",
        ", 'trader@example.invalid', 1731400000",
        &[
            "INSERT INTO itemstatuses (itemID, catalogID, amount, noted, wielded, durability) VALUES (1, 10, 5000, 0, 0, 100), \
             (2, 546, 3, 0, 0, 100), (3, 20, 1, 0, 0, 37)"
                .to_string(),
            "INSERT INTO invitems (playerID, itemID, slot) VALUES (42, 1, 0)".to_string(),
            "INSERT INTO bank (playerID, itemID, slot) VALUES (42, 2, 0), (42, 3, 1)".to_string(),
            "INSERT INTO auctions (itemID, amount, amount_left, price, seller, seller_username, buyer_info, `sold-out`, time, was_cancel) \
             VALUES (546, 10, 10, 500, 42, 'Trader', '', 1, '1731400000', 1)"
                .to_string(),
            "INSERT INTO capped_experience (playerID, attack, mining) VALUES (42, 1731000000, 1731000001)".to_string(),
            format!(
                "INSERT INTO bankpresets (playerID, slot, inventory, equipment) VALUES (42, 1, X'{}', X'{}')",
                preset[0], preset[1]
            ),
        ],
    );
    let metadata = "Server: coleslaw\nTimestamp: 1731500000000\nMuted: 0\nBanned: 1731400000000\nOffences: 0\n\
                    GPG Link: https://rsc.vet/openrsc-gpg-public-key-2023-02-16.key\nGPG Archive Link: https://rsc.vet/export.gpg\n";
    let inner: Vec<(&'static str, Vec<u8>)> = vec![
        ("playerdata.db", std::fs::read(&db).expect("the database")),
        ("playerdata.sql", b"INSERT INTO players ...".to_vec()),
        ("metadata.txt", metadata.as_bytes().to_vec()),
    ];
    let c = website_export::read(&export(&dir, &inner, sign(key, &zip(&inner)), &[]), &trusting_only(key))
        .unwrap_or_else(|e| panic!("{e}"));

    let d = Closing(pg::deployment(&pg::fresh(&server), "export shape", Mode::Stepped));
    let coleslaw: BTreeMap<String, String> = [("coleslaw".to_string(), KIMCHI.to_string())].into_iter().collect();
    let policy: Arc<dyn ImportPolicy> =
        import_policy::builder().realms(&coleslaw).market(MarketDecision::Carry).build();
    let importer = Importer::new(&d.0, policy, realms());
    let r = website_export::import_into(&importer, &c, dir.path(), &mut old_names()).unwrap_or_else(|e| panic!("{e}"));
    let e = r.imported()[0];
    assert_eq!(
        strings(&[
            "auction house: nothing on sale or uncollected; the source's 1 listings and 0 claims kept aside",
            "kept aside: [capped_experience, itemstatuses.durability, auctions]",
        ]),
        e.warnings
    );
    let q = |sql: &str| pg::query(d.0.db(), sql);
    assert_eq!(
        strings(&["itemstatuses.durability 20 37"]),
        q("SELECT source_table, row_data->>'catalogID', row_data->>'durability' FROM import_leftovers \
           WHERE source_table LIKE 'item%'")
    );
    assert_eq!(
        strings(&["0 10 5000", "2 546 3", "2 20 1"]),
        q(&format!("SELECT container, item_id, amount FROM {ITEMS} t ORDER BY container, slot"))
    );
    assert_eq!(
        strings(&["1 0 0 10 99 false", "1 1 4 62 1 false"]),
        q(&format!(
            "SELECT preset, container, slot, item_id, amount, noted FROM {PRESETS} p ORDER BY preset, container, slot"
        ))
    );
    assert_eq!(Vec::<String>::new(), q("SELECT a.realm, a.id FROM auctions a"));
    assert_eq!(
        strings(&["546 1 1"]),
        q("SELECT row_data->>'itemid', row_data->>'sold-out', row_data->>'was_cancel' FROM import_leftovers \
           WHERE source_table = 'auctions'")
    );
    assert_eq!(strings(&["1731400000000 0 0"]), q("SELECT source_banned, source_muted, source_offences FROM imports"));
    assert_eq!(strings(&["0"]), q(SANCTIONED));
    let again =
        website_export::import_into(&importer, &c, dir.path(), &mut old_names()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Some("repeat"), again.entries[0].hook.as_deref());
}

/// An export whose metadata holds a ban still in force at the export, a mute for good and offences: the player
/// imports as any other, no sanction made and no ban at the login, the report naming what was ignored.
#[test]
fn an_export_banned_at_the_export_imports_with_no_sanction() {
    let dir = TempDir::new();
    let db = dir.resolve("playerdata.db");
    let Some(fixture) = upstream::create(&db, true) else { return };
    let Some(server) = pg::server() else { return };
    let key = key();
    account(&fixture, 43, "Still Banned", "", "", &sql(&[]));
    let metadata = "Server: coleslaw\nTimestamp: 1731500000000\nMuted: -1\nBanned: 1731600000000\nOffences: 1\n";
    let inner: Vec<(&'static str, Vec<u8>)> = vec![
        ("playerdata.db", std::fs::read(&db).expect("the database")),
        ("metadata.txt", metadata.as_bytes().to_vec()),
    ];
    let c = website_export::read(&export(&dir, &inner, sign(key, &zip(&inner)), &[]), &trusting_only(key))
        .unwrap_or_else(|e| panic!("{e}"));
    let d = Closing(pg::deployment(&pg::fresh(&server), "banned export", Mode::Stepped));
    let importer = Importer::new(&d.0, mapping(&[("coleslaw", KIMCHI)]), realms());
    let r = website_export::import_into(&importer, &c, dir.path(), &mut old_names()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(Outcome::Imported, r.entries[0].outcome, "{r}");
    assert_eq!(strings(&["ignored: banned 1731600000000, muted -1, offences 1"]), r.entries[0].warnings);
    assert_eq!(strings(&["0"]), pg::query(d.0.db(), SANCTIONED));
    assert_eq!(
        strings(&["1731600000000 -1 1"]),
        pg::query(d.0.db(), "SELECT source_banned, source_muted, source_offences FROM imports")
    );
    pg::with_store(&d.0, 6, "Six", KIMCHI, |store| {
        assert_eq!(0, store.login_data("still banned").join().expect("a read").expect("the account").banned);
    });
}
