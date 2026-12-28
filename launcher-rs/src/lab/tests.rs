use super::sync::{
    Account, AccountError, BYTES_MOST, COPY, FILES_MOST, FolderSync, PAST_CAPS, Record, Remote, RemoteText, copy_of,
    sha256,
};
use super::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

fn temp(name: &str) -> PathBuf {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let d = std::env::temp_dir().join(format!("fastrsc-lab-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn write(folder: &Path, path: &str, text: &str) {
    let p = folder.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// The lab's scripts folder in the tree, whose files the layout carries.
fn lab_scripts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/frontend/src/lab/bots/scripts")
}

#[test]
fn a_folder_is_made_once_with_the_whole_layout() {
    let dir = temp("make");
    let lab = dir.join("My Bots");
    assert_eq!(make(&lab), Ok(true));
    for (name, text) in STARTERS {
        assert_eq!(read(&lab.join(name)), *text);
    }
    assert_eq!(read(&lab.join("tsconfig.json")), TSCONFIG);
    assert_eq!(read(&lab.join(".gitignore")), "node_modules/\n.fastrsc/\n");
    assert!(read(&lab.join("README.md")).contains("name (account).ts"));
    let pkg = json::object(&read(&lab.join("package.json"))).unwrap();
    assert_eq!(pkg.string("name").unwrap(), "my-bots");
    assert_eq!(pkg.map("scripts").unwrap().string("start").unwrap(), "fastrsc run");
    assert_eq!(
        pkg.map("devDependencies").unwrap().0.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(),
        ["@fastrsc/bot", "@fastrsc/library"]
    );
    for (name, text) in TYPE_FILES {
        assert_eq!(read(&lab.join(".fastrsc/types").join(name)), *text, "{name}");
    }
    assert_eq!(make(&lab), Ok(false), "made once");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_is_written_only_where_none_is_but_the_engines_types() {
    let dir = temp("ensure");
    let lab = dir.join("lab");
    let mine = [
        ("package.json", "{\"name\": \"mine\"}\n"),
        ("tsconfig.json", "{}\n"),
        (".gitignore", "dist/\n"),
        ("README.md", "my notes\n"),
        ("woodcutter.ts", "// my woodcutter\n"),
    ];
    for (name, text) in mine {
        write(&lab, name, text);
    }
    write(&lab, ".fastrsc/types/bot.d.ts", "stale");
    write(&lab, ".fastrsc/types/defs/gone.d.ts", "gone");
    write(&lab, ".fastrsc/bots.json", "{\"bots\": []}");
    ensure(&lab).unwrap();
    for (name, text) in mine {
        assert_eq!(read(&lab.join(name)), text, "{name} is the user's, never written again");
    }
    assert!(!lab.join("miner.ts").exists(), "the starters only when the folder is made");
    for (name, text) in TYPE_FILES {
        assert_eq!(read(&lab.join(".fastrsc/types").join(name)), *text, "{name} written again");
    }
    assert!(!lab.join(".fastrsc/types/defs/gone.d.ts").exists(), "the engine's types alone");
    assert_eq!(read(&lab.join(".fastrsc/bots.json")), "{\"bots\": []}");

    std::fs::remove_file(lab.join("tsconfig.json")).unwrap();
    std::fs::remove_file(lab.join("README.md")).unwrap();
    ensure(&lab).unwrap();
    assert_eq!(read(&lab.join("tsconfig.json")), TSCONFIG, "written where none is");
    assert_eq!(read(&lab.join("README.md")), README);
    assert_eq!(read(&lab.join("package.json")), "{\"name\": \"mine\"}\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_layout_carries_every_type_file_and_example_of_the_lab() {
    let mut types = Vec::new();
    let mut examples = Vec::new();
    let mut todo = vec![(lab_scripts(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = format!("{prefix}{}", e.file_name().to_string_lossy());
            if e.file_type().unwrap().is_dir() {
                todo.push((e.path(), format!("{path}/")));
            } else if path.ends_with(".d.ts") || path == "library.ts" {
                types.push(path);
            } else if path.ends_with(".ts") {
                examples.push(path);
            }
        }
    }
    types.sort();
    examples.sort();
    let mut ours: Vec<String> = TYPE_FILES.iter().map(|(n, _)| n.to_string()).collect();
    ours.sort();
    assert_eq!(ours, types);
    assert_eq!(EXAMPLE_SCRIPTS.iter().map(|(n, _)| n.to_string()).collect::<Vec<_>>(), examples);
    for (name, _) in STARTERS {
        assert!(example(&format!("examples/{name}")).is_some(), "{name} is an example too");
    }
}

#[test]
fn the_folders_tsconfig_is_the_labs_with_the_types_in_the_engines_folder() {
    let lab: String = read(&lab_scripts().join("tsconfig.json"))
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let lab = json::object(&lab).unwrap();
    let ours = json::object(TSCONFIG).unwrap();
    let options = |o: &Map| {
        let mut m = o.map("compilerOptions").unwrap().clone();
        m.0.retain(|e| e.0 != "paths");
        m
    };
    assert_eq!(options(&ours), options(&lab));
    let paths = ours.map("compilerOptions").unwrap().map("paths").unwrap();
    assert_eq!(paths.strings("@fastrsc/library").unwrap(), ["./.fastrsc/types/library.ts"]);
    assert_eq!(ours.strings("files").unwrap(), ["./.fastrsc/types/bot.d.ts"]);
}

#[test]
fn an_example_is_copied_where_no_file_of_its_name_is() {
    let dir = temp("copy");
    assert_eq!(examples().first().map(String::as_str), Some("examples/fighter.ts"));
    assert_eq!(copy_example(&dir, "examples/fisher.ts"), Ok("fisher.ts".into()));
    assert_eq!(read(&dir.join("fisher.ts")), example("examples/fisher.ts").unwrap());
    write(&dir, "fisher.ts", "mine");
    assert!(copy_example(&dir, "examples/fisher.ts").is_err());
    assert_eq!(read(&dir.join("fisher.ts")), "mine");
    assert!(copy_example(&dir, "examples/nope.ts").is_err());
    assert!(copy_example(&dir, "fisher.ts").is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_scripts_api_is_noted_when_first_seen_and_kept() {
    let dir = temp("apis");
    let mut a = Apis::load(&dir);
    assert!(a.note(&["a.ts".to_string(), "b.ts".to_string()], 3));
    a.of.insert("b.ts".into(), 1);
    a.save(&dir).unwrap();
    let mut a = Apis::load(&dir);
    assert!(!a.note(&["a.ts".to_string(), "b.ts".to_string()], 4), "kept");
    assert_eq!(a.of, BTreeMap::from([("a.ts".into(), 3), ("b.ts".into(), 1)]));
    assert!(a.note(&["b.ts".to_string()], 4), "a gone file's dropped");
    assert_eq!(a.of, BTreeMap::from([("b.ts".into(), 1)]));
    std::fs::remove_dir_all(dir).unwrap();
}

/// An account in memory, as the website keeps one's script files: each write a new version from one sequence, a
/// change on a version it no longer has refused as stale, and its caps.
#[derive(Default)]
struct Fake {
    files: Mutex<BTreeMap<String, (i64, String, u32)>>,
    next: Mutex<i64>,
    /// Each write and delete the account took or refused, as `write <path> <base>` or `delete <path> <base>`.
    calls: Mutex<Vec<String>>,
}

impl Fake {
    fn put(&self, path: &str, text: &str) -> i64 {
        let mut n = self.next.lock().unwrap();
        *n += 1;
        self.files.lock().unwrap().insert(path.into(), (*n, text.into(), 2));
        *n
    }
    fn text(&self, path: &str) -> Option<String> {
        self.files.lock().unwrap().get(path).map(|f| f.1.clone())
    }
    fn version(&self, path: &str) -> i64 {
        self.files.lock().unwrap().get(path).map_or(0, |f| f.0)
    }
    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }
}

impl Account for Fake {
    async fn list(&self) -> Result<Vec<Remote>, AccountError> {
        Ok(self
            .files
            .lock()
            .unwrap()
            .iter()
            .map(|(p, f)| Remote { path: p.clone(), version: f.0, bytes: f.1.len() as u64, api: f.2 })
            .collect())
    }

    async fn read(&self, path: &str) -> Result<RemoteText, AccountError> {
        let f = self.files.lock().unwrap().get(path).cloned().ok_or(AccountError::Stale)?;
        Ok(RemoteText { version: f.0, text: f.1, api: f.2 })
    }

    async fn write(&self, path: &str, text: &str, base: i64, api: u32) -> Result<Remote, AccountError> {
        self.calls.lock().unwrap().push(format!("write {path} {base}"));
        if self.version(path) != base {
            return Err(AccountError::Stale);
        }
        let files = self.files.lock().unwrap().clone();
        let bytes: u64 = files.iter().filter(|f| f.0 != path).map(|f| f.1.1.len() as u64).sum();
        if (base == 0 && files.len() >= FILES_MOST) || bytes + text.len() as u64 > BYTES_MOST {
            return Err(AccountError::TooBig);
        }
        let v = self.put(path, text);
        self.files.lock().unwrap().get_mut(path).unwrap().2 = api;
        Ok(Remote { path: path.into(), version: v, bytes: text.len() as u64, api })
    }

    async fn delete(&self, path: &str, base: i64) -> Result<(), AccountError> {
        self.calls.lock().unwrap().push(format!("delete {path} {base}"));
        if self.version(path) != base {
            return Err(AccountError::Stale);
        }
        self.files.lock().unwrap().remove(path);
        Ok(())
    }
}

/// A folder and an account in sync, and the clock: each pass lists the account, `now` ms after the last.
struct Rig {
    dir: PathBuf,
    folder: PathBuf,
    account: Fake,
    sync: FolderSync,
    now: u64,
}

impl Rig {
    fn new(name: &str) -> Rig {
        let dir = temp(name);
        let folder = dir.join("lab");
        std::fs::create_dir_all(&folder).unwrap();
        let sync = FolderSync::new(&folder, 4, "wren");
        Rig { dir, folder, account: Fake::default(), sync, now: 1_000_000 }
    }

    /// A pass `after` ms after the last.
    fn pass_after(&mut self, after: u64) {
        self.now += after;
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        rt.block_on(self.sync.pass(&self.account, self.now, true)).unwrap();
    }

    fn pass(&mut self) {
        self.pass_after(2_000);
    }

    fn here(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.folder.join(path)).ok()
    }

    fn write(&self, path: &str, text: &str) {
        write(&self.folder, path, text);
    }

    fn remove(&self, path: &str) {
        std::fs::remove_file(self.folder.join(path)).unwrap();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_file_changed_here_goes_to_the_account_on_its_version() {
    let mut r = Rig::new("up");
    r.write("woodcutter.ts", "chop();\n");
    r.write("lib/walk.ts", "walk();\n");
    r.pass();
    assert_eq!(r.account.calls(), ["write lib/walk.ts 0", "write woodcutter.ts 0"]);
    assert_eq!(r.account.text("woodcutter.ts").as_deref(), Some("chop();\n"));
    assert_eq!(r.account.text("lib/walk.ts").as_deref(), Some("walk();\n"));
    let v = r.account.version("woodcutter.ts");
    assert_eq!(r.sync.record().files["woodcutter.ts"].version, v);
    assert_eq!(r.sync.record().files["woodcutter.ts"].hash, sha256(b"chop();\n"));
    assert_eq!(Record::load(&r.folder), *r.sync.record(), "kept in .fastrsc/sync.json");

    r.pass();
    assert!(r.account.calls().is_empty(), "in step: nothing written");
    r.write("woodcutter.ts", "chop(); bank();\n");
    r.pass();
    assert_eq!(r.account.calls(), [format!("write woodcutter.ts {v}")]);
    assert_eq!(r.account.text("woodcutter.ts").as_deref(), Some("chop(); bank();\n"));
    assert_eq!(r.here("woodcutter.ts").as_deref(), Some("chop(); bank();\n"));
}

#[test]
fn a_file_changed_on_the_account_comes_into_the_folder() {
    let mut r = Rig::new("down");
    r.account.put("miner.ts", "mine();\n");
    r.account.put("lib/bank.ts", "bank();\n");
    r.pass();
    assert_eq!(r.here("miner.ts").as_deref(), Some("mine();\n"));
    assert_eq!(r.here("lib/bank.ts").as_deref(), Some("bank();\n"));
    assert!(r.account.calls().is_empty(), "nothing written back");
    r.account.put("miner.ts", "mine(); bank();\n");
    r.pass();
    assert_eq!(r.here("miner.ts").as_deref(), Some("mine(); bank();\n"));
    assert_eq!(r.sync.record().files["miner.ts"].version, r.account.version("miner.ts"));
    assert!(r.account.calls().is_empty());
    assert_eq!(Apis::load(&r.folder).of.get("miner.ts"), Some(&2), "its bot API as the account has it");
}

#[test]
fn a_conflict_keeps_the_folders_text_and_the_accounts_beside_it_until_the_copy_is_deleted() {
    let mut r = Rig::new("conflict");
    r.write("woodcutter.ts", "chop();\n");
    r.pass();
    r.account.calls();
    r.write("woodcutter.ts", "chop(); mine();\n");
    let theirs = r.account.put("woodcutter.ts", "chop(); fish();\n");
    r.pass();
    let copy = "woodcutter (account).ts";
    assert_eq!(copy_of("woodcutter.ts"), copy);
    assert_eq!(r.here("woodcutter.ts").as_deref(), Some("chop(); mine();\n"), "the folder's stays the file");
    assert_eq!(r.here(copy).as_deref(), Some("chop(); fish();\n"), "the account's beside it");
    assert_eq!(r.account.text("woodcutter.ts").as_deref(), Some("chop(); fish();\n"));
    assert!(r.account.calls().is_empty());
    assert_eq!(r.sync.status().conflicts, [("woodcutter.ts".to_string(), copy.to_string())]);
    assert!(r.sync.take_news().iter().any(|n| n.contains(copy)), "said");

    r.write("woodcutter.ts", "chop(); mine(); smelt();\n");
    r.account.put("woodcutter.ts", "chop(); fish(); cook();\n");
    r.pass();
    r.pass();
    assert!(r.account.calls().is_empty(), "paused: nothing written either way");
    assert_eq!(r.here("woodcutter.ts").as_deref(), Some("chop(); mine(); smelt();\n"));
    assert_eq!(r.here(copy).as_deref(), Some("chop(); fish();\n"));
    assert!(r.account.text(copy).is_none(), "a copy never syncs");

    r.remove(copy);
    let now = r.account.version("woodcutter.ts");
    assert_ne!(now, theirs);
    r.pass();
    assert_eq!(r.here(copy).as_deref(), Some("chop(); fish(); cook();\n"), "changed there since: a conflict again");
    r.remove(copy);
    r.pass();
    assert_eq!(r.account.calls(), [format!("write woodcutter.ts {now}")], "the folder's on the account's version");
    assert_eq!(r.account.text("woodcutter.ts").as_deref(), Some("chop(); mine(); smelt();\n"));
    assert!(r.sync.status().conflicts.is_empty());
}

#[test]
fn the_same_text_on_both_sides_is_no_conflict() {
    let mut r = Rig::new("same");
    r.write("a.ts", "same();\n");
    r.account.put("a.ts", "same();\n");
    r.pass();
    assert!(r.account.calls().is_empty());
    assert!(!r.folder.join(copy_of("a.ts")).exists());
    assert_eq!(r.sync.record().files["a.ts"].version, r.account.version("a.ts"));
}

#[test]
fn a_file_deleted_here_is_deleted_on_the_account() {
    let mut r = Rig::new("delete-here");
    r.write("a.ts", "a();\n");
    r.write("b.ts", "b();\n");
    r.pass();
    r.account.calls();
    let a = r.account.version("a.ts");
    r.remove("a.ts");
    r.pass();
    assert_eq!(r.account.calls(), [format!("delete a.ts {a}")]);
    assert_eq!(r.account.text("a.ts"), None);
    assert!(!r.sync.record().files.contains_key("a.ts"));

    r.remove("b.ts");
    r.account.put("b.ts", "b(); changed();\n");
    r.pass();
    assert!(r.account.calls().is_empty(), "changed on the account: kept");
    assert_eq!(r.here("b.ts").as_deref(), Some("b(); changed();\n"), "and written back here");
}

#[test]
fn a_file_deleted_on_the_account_is_deleted_here() {
    let mut r = Rig::new("delete-there");
    r.account.put("a.ts", "a();\n");
    r.account.put("b.ts", "b();\n");
    r.pass();
    r.account.files.lock().unwrap().remove("a.ts");
    r.pass();
    assert_eq!(r.here("a.ts"), None);
    assert!(!r.sync.record().files.contains_key("a.ts"));

    r.account.files.lock().unwrap().remove("b.ts");
    r.write("b.ts", "b(); mine();\n");
    r.pass();
    assert_eq!(r.here("b.ts").as_deref(), Some("b(); mine();\n"), "changed here: kept");
    assert_eq!(r.account.calls(), ["write b.ts 0"], "and written back as a new file");
    assert_eq!(r.account.text("b.ts").as_deref(), Some("b(); mine();\n"));
}

#[test]
fn a_file_is_written_to_the_account_at_most_once_a_second() {
    let mut r = Rig::new("rate");
    r.write("a.ts", "1\n");
    r.pass();
    assert_eq!(r.account.calls().len(), 1);
    r.write("a.ts", "12\n");
    r.pass_after(400);
    assert!(r.account.calls().is_empty(), "0.4 s after the last write");
    r.write("a.ts", "123\n");
    r.pass_after(500);
    assert!(r.account.calls().is_empty(), "0.9 s after");
    r.write("b.ts", "b\n");
    r.pass_after(0);
    assert_eq!(r.account.calls(), ["write b.ts 0"], "another file is its own");
    r.pass_after(100);
    assert_eq!(r.account.calls().len(), 1, "1 s after: the latest text");
    assert_eq!(r.account.text("a.ts").as_deref(), Some("123\n"));
    r.write("a.ts", "1234\n");
    r.pass_after(999);
    assert!(r.account.calls().is_empty(), "0.999 s after");
    r.pass_after(1);
    assert_eq!(r.account.calls().len(), 1);
    assert_eq!(r.account.text("a.ts").as_deref(), Some("1234\n"));

    r.write("c.ts", "c\n");
    r.pass();
    assert_eq!(r.account.calls(), ["write c.ts 0"]);
    let c = r.account.version("c.ts");
    r.remove("c.ts");
    r.pass_after(500);
    assert!(r.account.calls().is_empty(), "a delete is a write: 0.5 s after the last");
    r.pass_after(500);
    assert_eq!(r.account.calls(), [format!("delete c.ts {c}")]);
}

#[test]
fn files_past_the_accounts_caps_and_others_stay_here_said_once() {
    let mut r = Rig::new("caps");
    for i in 0..FILES_MOST - 1 {
        r.account.put(&format!("f/{i}.ts"), "x");
    }
    r.pass();
    r.account.calls();
    r.write("a.ts", "a\n");
    r.write("b.ts", "b\n");
    r.write("big.ts", &"x".repeat(129 << 10));
    r.write("node_modules/p/i.ts", "n\n");
    r.write(".hidden/h.ts", "h\n");
    r.write("notes.md", "m\n");
    r.write("bad name!.ts", "?\n");
    r.pass();
    assert_eq!(r.account.calls(), ["write a.ts 0"], "the 256th file alone");
    let news = r.sync.take_news();
    assert!(news.iter().any(|n| n == &format!("b.ts stays on this machine only: {PAST_CAPS}")), "{news:?}");
    assert!(news.iter().any(|n| n.starts_with("big.ts stays") && n.contains("128 KiB")), "{news:?}");
    assert!(news.iter().any(|n| n.starts_with("bad name!.ts stays")), "{news:?}");
    assert_eq!(news.len(), 3, "{news:?}");
    r.pass();
    assert!(r.sync.take_news().is_empty(), "said once");
    assert_eq!(r.sync.status().local.len(), 3);
    assert!(r.account.calls().is_empty());

    r.account.files.lock().unwrap().remove("f/0.ts");
    r.pass();
    assert_eq!(r.account.calls(), ["write b.ts 0"], "taken once there is room");
    assert_eq!(r.sync.status().local.len(), 2);

    let mut r = Rig::new("bytes");
    for i in 0..20 {
        r.account.put(&format!("big{i}.ts"), &"x".repeat(100 << 10));
    }
    r.pass();
    assert!(BYTES_MOST - 20 * (100 << 10) < 60_000);
    r.write("c.ts", &"c".repeat(60_000));
    r.pass();
    assert!(r.account.calls().is_empty(), "past 2 MiB");
    assert_eq!(r.sync.status().local, [("c.ts".to_string(), PAST_CAPS.to_string())]);
}

#[test]
fn signed_in_as_another_the_folder_and_account_are_merged_with_nothing_deleted() {
    let mut r = Rig::new("user");
    r.write("a.ts", "a\n");
    r.pass();
    let sync = FolderSync::new(&r.folder, 4, "kestrel");
    r.sync = sync;
    r.account = Fake::default();
    r.account.put("k.ts", "k\n");
    r.pass();
    assert_eq!(r.here("a.ts").as_deref(), Some("a\n"));
    assert_eq!(r.here("k.ts").as_deref(), Some("k\n"));
    assert_eq!(r.account.text("a.ts").as_deref(), Some("a\n"));
    assert_eq!(r.sync.record().user, "kestrel");
}

#[test]
fn a_write_on_a_stale_version_lists_the_account_again() {
    let mut r = Rig::new("stale");
    r.write("a.ts", "a\n");
    r.pass();
    r.account.calls();
    r.write("a.ts", "a2\n");
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    r.now += 2_000;
    rt.block_on(r.sync.pass(&r.account, r.now, true)).unwrap();
    r.account.calls();
    r.account.put("a.ts", "theirs\n");
    r.write("a.ts", "a3\n");
    r.now += 2_000;
    rt.block_on(r.sync.pass(&r.account, r.now, false)).unwrap();
    assert_eq!(r.account.calls().len(), 1, "written on the version it knew, refused");
    r.now += 2_000;
    rt.block_on(r.sync.pass(&r.account, r.now, false)).unwrap();
    assert_eq!(r.here(&copy_of("a.ts")).as_deref(), Some("theirs\n"), "listed again: a conflict");
    assert!(COPY.ends_with(".ts"));
}
