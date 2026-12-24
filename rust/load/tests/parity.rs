//! The Rust load tool against the Java one (`fastrsc.load` on the load tool's jar): a realm's atlas, its players' plans
//! and seeded rows, and the bytes of the login and of each action's frame (tests/java/LoadDump.java); the `atlas`
//! command's output; and the `report` of one bench's output directory, byte for byte.

#[path = "../../backbone/tests/common/mod.rs"]
mod backbone_common;
#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_java::decimal::double_to_string;
use fastrsc_load::atlas::{Atlas, Site};
use fastrsc_load::jformat;
use fastrsc_load::kit::Kit;
use fastrsc_load::mix::{self, Mix};
use fastrsc_load::{bench, grid, wire};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::persist::character_row::{CharacterRow, Slot, cache_text};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const MIXES: [&str; 2] = [mix::DEFAULT, "fight=3,talk=2,wander=2,idle=1,mine=1,fish=1,chop=1,stall=1,pickpocket=1"];
const SEEDS: [i64; 4] = [1, 2, 31 + 7, -5];
const CONF: &str = "uranium.conf";

/// The load tool's jar: `FASTRSC_LOAD_JAR`, else `:load:fatJar`'s in this checkout.
fn load_jar() -> Option<PathBuf> {
    let path = std::env::var("FASTRSC_LOAD_JAR").map_or_else(
        |_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../load/build/libs/fastrsc-load.jar")),
        PathBuf::from,
    );
    if path.is_file() {
        return Some(path);
    }
    let what = format!("no load jar at {} (:load:fatJar builds it, FASTRSC_LOAD_JAR names another)", path.display());
    if common::public_mode() {
        eprintln!("skipped: {what}");
        return None;
    }
    panic!("{what}; FASTRSC_PUBLIC=true skips the tests that need it");
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("fastrsc-load-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(cmd: &mut Command) -> String {
    let out = cmd.output().expect("the command starts");
    assert!(
        out.status.success(),
        "{cmd:?} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("UTF-8 output")
}

/// `LoadDump` compiled against the jar, in package `fastrsc.load` to reach its package-private classes.
fn java_dump(jar: &Path, root: &Path) -> String {
    let classes = Scratch::new("dump-classes");
    let java = backbone_common::java();
    let javac = java.with_file_name("javac");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/java/LoadDump.java");
    run(Command::new(&javac).arg("-d").arg(&classes.0).arg("-cp").arg(jar).arg(source));
    let cp = format!("{}:{}", classes.0.display(), jar.display());
    run(Command::new(&java).arg("-cp").arg(cp).arg("fastrsc.load.LoadDump").arg(root).arg(CONF))
}

fn list<T: std::fmt::Display>(v: &[T]) -> String {
    jformat::list(v)
}

fn array(v: &Option<Vec<i32>>) -> String {
    v.as_ref().map_or("null".into(), |v| list(v))
}

fn site(b: &mut String, s: &Site) {
    writeln!(
        b,
        "  {} {} {} {} {} {} {}",
        s.kind.name(),
        s.name,
        s.start,
        s.bank_tile,
        s.rank,
        array(&s.to_bank),
        array(&s.from_bank)
    )
    .unwrap();
    for t in &s.targets {
        writeln!(b, "    {} {} {} {}", t.tile, t.id, t.command, t.level).unwrap();
    }
}

fn slots(l: &[Slot]) -> String {
    let mut b = String::new();
    for s in l {
        write!(
            b,
            " {}:{}x{}{}{}",
            s.slot,
            s.id,
            s.amount,
            if s.noted { "n" } else { "" },
            if s.wielded { "w" } else { "" }
        )
        .unwrap();
    }
    b
}

fn row(b: &mut String, r: &CharacterRow) {
    writeln!(
        b,
        "  {} {} {} {},{} {} {} {} {} {} {}",
        r.username,
        r.password,
        r.group_id,
        r.x,
        r.y,
        r.created_at,
        r.last_login,
        r.last_ip,
        r.fatigue,
        r.combat_style,
        r.quest_points
    )
    .unwrap();
    writeln!(b, "  level {} max {} xp {}", list(&r.level), list(&r.max_level), list(&r.xp)).unwrap();
    writeln!(b, "  inventory {}", slots(&r.inventory)).unwrap();
    writeln!(b, "  equipment {}", slots(&r.equipment)).unwrap();
    writeln!(b, "  bank {}", slots(&r.bank)).unwrap();
    b.push_str("  cache");
    for (k, v) in &r.cache {
        write!(b, " {}={}", k.0, cache_text(v)).unwrap();
    }
    writeln!(
        b,
        "\n  quests {} kills {}",
        jformat::map(r.quests.iter().map(|(k, v)| (k, v))),
        jformat::map(r.kills.iter().map(|(k, v)| (k, v)))
    )
    .unwrap();
    let ap = &r.appearance;
    writeln!(
        b,
        "  appearance {} {} {} {} {} {} {}",
        ap.hair_colour, ap.top_colour, ap.trouser_colour, ap.skin_colour, ap.head_sprite, ap.body_sprite, ap.male
    )
    .unwrap();
    let (c, s) = (&r.counts, &r.settings);
    writeln!(
        b,
        "  counts {} {} {} settings {} {} {} {} {} {} {}",
        c.pk_kills,
        c.pk_deaths,
        c.npc_kills,
        s.block_chat,
        s.block_private,
        s.block_trade,
        s.block_duel,
        s.camera_auto,
        s.one_mouse,
        s.sound_off
    )
    .unwrap();
    let im = r.iron_man.map_or("null".to_string(), |im| format!("{} {} {}", im.mode, im.restriction, im.hc_death));
    writeln!(
        b,
        "  ironman {im} friends {} ignores {} presets {} caps {}",
        r.friends.len(),
        r.ignores.len(),
        r.presets.as_ref().map_or("null".to_string(), |p| p.len().to_string()),
        r.exp_caps.as_ref().map_or("null".to_string(), |c| list(c))
    )
    .unwrap();
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

fn rust_dump(root: &Path) -> String {
    let config = bench::config(root, CONF).expect("the conf");
    let image = Arc::new(fastrsc_world::WorldImage::build(root, &config).expect("the world image"));
    let a = Arc::new(Atlas::new(image.clone()));
    let mut b = String::new();
    b.push_str("summary\n");
    b.push_str(&a.summary());
    for (k, sites) in &a.sites {
        writeln!(b, "{} {}", k.name(), sites.len()).unwrap();
        for s in sites {
            site(&mut b, s);
        }
    }
    b.push_str("towns\n");
    for s in &a.towns {
        site(&mut b, s);
    }
    let mut bankers: Vec<i32> = a.bankers.iter().copied().collect();
    bankers.sort_unstable();
    writeln!(b, "bankers {}", list(&bankers)).unwrap();
    writeln!(b, "homes {}", list(&a.homes)).unwrap();
    for (i, routes) in a.routes.iter().enumerate() {
        write!(b, "routes {i}").unwrap();
        for (k, v) in routes.iter() {
            write!(b, " {k}={}", list(v)).unwrap();
        }
        b.push('\n');
    }
    let skills = SkillTable::of(&config);
    let kit = Kit::new(
        &image.definitions,
        SkillTable::of(&config),
        config.custom.want_equipment_tab,
        config.game.want_fatigue,
    );
    for spec in MIXES {
        for crowding in [1.0, 1.3] {
            let m = Mix::new(spec, crowding, a.clone());
            for seed in SEEDS {
                let plans = m.plans(60, seed);
                writeln!(b, "plans {spec} {} {seed}", double_to_string(crowding)).unwrap();
                b.push_str(&mix::summary(&plans));
                for (i, p) in plans.iter().enumerate() {
                    writeln!(b, "{i} {} {} {} {}", p.activity.name(), p.kind.name(), p.site.name, p.partner).unwrap();
                    row(&mut b, &kit.row(&format!("w{seed}p{i}"), "hash", p, seed.wrapping_mul(1_000_003) + i as i64));
                }
            }
        }
    }
    let limits = wire::limitations(&image.definitions, skills.count());
    writeln!(b, "limits {}", hex(&limits)).unwrap();
    let keys = fastrsc_prelogin::rsa::RsaKeys::load(root).expect("the login pair");
    writeln!(b, "login {}", hex(&wire::login("w1p0", "password1", 10010, &keys.exponent, &keys.modulus, &limits)))
        .unwrap();
    writeln!(
        b,
        "login {}",
        hex(&wire::login("Some Body", "a longer pass", 10010, &keys.exponent, &keys.modulus, &limits))
    )
    .unwrap();
    let path =
        [grid::pack(120, 648), grid::pack(121, 648), grid::pack(122, 649), grid::pack(125, 652), grid::pack(124, 660)];
    writeln!(b, "walk {} {}", hex(&wire::walk(&path, 0, 5)), hex(&wire::walk(&path, 2, 4))).unwrap();
    writeln!(b, "walkTo {}", hex(&wire::walk_to(122, 3005))).unwrap();
    writeln!(b, "short {}", hex(&wire::short_payload(4321))).unwrap();
    writeln!(b, "tile {}", hex(&wire::tile(300, 400))).unwrap();
    writeln!(b, "take {}", hex(&wire::take(300, 400, 10))).unwrap();
    writeln!(b, "item {}", hex(&wire::item_command(3, 1))).unwrap();
    writeln!(b, "drop {} {}", hex(&wire::drop(4, 7, true)), hex(&wire::drop(4, 7, false))).unwrap();
    writeln!(b, "deposit {} {}", hex(&wire::deposit(10, 1000, true)), hex(&wire::deposit(10, 1000, false))).unwrap();
    writeln!(b, "offer {}", hex(&wire::offer(&[10, 20, 30], &[1, 2, 3], 2))).unwrap();
    writeln!(b, "frame {}", hex(&wire::frame(wire::CHAT, &[1, 2, 3]))).unwrap();
    b
}

/// The first line that differs, with its number, for a readable failure.
fn assert_same(what: &str, java: &str, rust: &str) {
    if java == rust {
        return;
    }
    let (j, r): (Vec<&str>, Vec<&str>) = (java.lines().collect(), rust.lines().collect());
    let at = j.iter().zip(&r).position(|(a, b)| a != b).unwrap_or(j.len().min(r.len()));
    panic!(
        "{what} differs at line {} of {} (Java) and {} (Rust):\nJava: {:?}\nRust: {:?}",
        at + 1,
        j.len(),
        r.len(),
        j.get(at),
        r.get(at)
    );
}

#[test]
fn atlas_plans_rows_and_frames_match_java() {
    let (Some(jar), Some(root)) = (load_jar(), common::data_root()) else {
        return;
    };
    let java = java_dump(&jar, &root);
    let rust = rust_dump(&root);
    assert_same("the dump", &java, &rust);
    let plans = rust.lines().filter(|l| l.starts_with("plans ")).count();
    assert_eq!(plans, MIXES.len() * 2 * SEEDS.len());
    assert!(rust.lines().filter(|l| l.starts_with("  level ")).count() == plans * 60);
}

#[test]
fn atlas_command_matches_java() {
    let (Some(jar), Some(root)) = (load_jar(), common::data_root()) else {
        return;
    };
    let java = run(Command::new(backbone_common::java())
        .arg("-cp")
        .arg(&jar)
        .arg("fastrsc.load.Main")
        .arg("atlas")
        .arg(&root)
        .arg(CONF));
    let rust = run(Command::new(env!("CARGO_BIN_EXE_fastrsc-load")).arg("atlas").arg(&root).arg(CONF));
    // The first line is the time the atlas took.
    let tail = |s: &str| s.split_once('\n').map(|(first, rest)| (first.starts_with("built in "), rest.to_string()));
    let (Some((true, j)), Some((true, r))) = (tail(&java), tail(&rust)) else {
        panic!("no build time first:\n{java}\n{rust}");
    };
    assert_same("atlas", &j, &r);
    assert!(r.lines().count() > 20, "{r}");
}

/// A bench's output directory as the probes write it, with the cases the report treats apart: a reference-style JVM
/// with one world, a deployment JVM with two, windows without logins, a world's log with ticks cut short (inside and
/// outside the window, digits to fold, a cause past 90 characters), messages without text, and no recording.
fn bench_dir(dir: &Path) {
    let w = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    w(
        "run.txt",
        "args {players=3, out=x}\ncpus 6-9,16-17\nstart load 1.00 2.00 3.00\tmemory.current 100 MB\nend load 0.5 0.6 0.7\tmemory.current 90 MB\n",
    );
    w(
        "windows.tsv",
        "idle\tUranium1\tradium\t1767225600000\t1767225620000\t0\t0\t640\t0\n\
         idle\tColeslaw2\tkimchi\t1767225600000\t1767225620000\t0\t0\t640\t0\n\
         idle\tColeslaw3\tkimchi\t1767225600000\t1767225620000\t0\t0\t640\n\
         w0\tUranium1\tradium\t1767225700000\t1767225820000\t3\t123456789\t640\t17\n\
         w0\tColeslaw2\tkimchi\t1767225700000\t1767225820000\t2\t98765\t600\t0\n\
         w0\tColeslaw3\tkimchi\t1767225700000\t1767225820000\t0\t5\t640\t3\n\
         \n",
    );
    w(
        "processes.tsv",
        "idle\tradium\t0.123\t512\nidle\tkimchi\t1.500\t2048\nidle\tpostgres\t0.010\t300\nidle\tgenerator\t0.200\t150\n\
         w0\tradium\t0.987\t530\nw0\tkimchi\t2.250\t2100\nw0\tpostgres\t0.333\t310\nw0\tgenerator\t0.400\t160\nw0\tkimchi\t2.375\t2101\n",
    );
    w(
        "postgres.tsv",
        "idle\t20.000\t1048576\t0\t0\t3\t0\t0\nw0\t120.001\t99999999\t12345678\t1024\t777\t123456\t65432\n",
    );
    w("box.tsv", "idle\tload 1.00 2.00 3.00\tmemory.current 100 MB\tload 1.10 2.10 3.10\tmemory.current 101 MB\n");
    w("inview.tsv", "idle\tUranium1\t0\t0\t0\nw0\tUranium1\t5\t10\t0\t3\t1\nw0\tColeslaw2\t100\t0\t0\t0\t0\t0\t0\t2\n");
    w(
        "actions.tsv",
        "idle\tUranium1\tmine\t0\nw0\tUranium1\tmine\t12\nw0\tColeslaw2\tmine\t3\nw0\tUranium1\tfight\t40\nw0\tColeslaw2\tWander\t1\n",
    );
    w(
        "messages.tsv",
        "w0\tUranium1\t12\tmine: You manage to obtain some tin|ore\nw0\tUranium1\t3\t\nidle\tUranium1\t1\tnot this one\n",
    );
    w("schedstat.tsv", "w0\tradium\t1234\t100\t50\n");
    let logs = dir.join("logs-Coleslaw2");
    std::fs::create_dir_all(&logs).unwrap();
    let long = "x".repeat(120);
    std::fs::write(
        logs.join("server.log"),
        format!(
            "2026-01-01T00:01:41.500Z exception in server tick: java.lang.IllegalStateException: slot 12 of 30\n\
             2026-01-01T00:01:42Z exception in server tick: java.lang.IllegalStateException: slot 7 of 30\n\
             2026-01-01T00:03:42Z exception in server tick: {long}\n\
             2026-01-01T00:01:45.123456789Z exception in server tick: a|b 99 {long}\n\
             2026-01-01T00:00:01Z exception in server tick: before the window\n\
             not a time exception in server tick: never counted\n\
             2026-01-01T00:01:50Z an ordinary line\n"
        ),
    )
    .unwrap();
}

#[test]
fn report_matches_java() {
    let Some(jar) = load_jar() else {
        return;
    };
    let (java_dir, rust_dir) = (Scratch::new("report-java"), Scratch::new("report-rust"));
    bench_dir(&java_dir.0);
    bench_dir(&rust_dir.0);
    let java = run(Command::new(backbone_common::java())
        .arg("-cp")
        .arg(&jar)
        .arg("fastrsc.load.Main")
        .arg("report")
        .arg(&java_dir.0));
    let rust = run(Command::new(env!("CARGO_BIN_EXE_fastrsc-load")).arg("report").arg(&rust_dir.0));
    assert_same("the report", &java, &rust);
    let read = |d: &Path| std::fs::read_to_string(d.join("report.md")).unwrap();
    assert_same("report.md", &read(&java_dir.0), &read(&rust_dir.0));
    assert!(rust.contains("## What the clients did in w0"), "{rust}");
    assert!(rust.contains("| w0 | Coleslaw2 | 0 (0.00/s) | 3 |"), "{rust}");
}
