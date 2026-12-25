//! `RealmBake`: a realm's bake as a deployment makes it: the map's bake ([`world_bake::bake_with`]), the route
//! planner's files ([`nav_files`]) and, given the lab's bundle and module, the bot lab's files under `api/lab/`.
//! Several realms' arguments, each set after the last separated by `--and`, bake all at once, each in a process of its
//! own ([`realms::each`]).

use std::io;
use std::path::{Path, PathBuf};

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::Feature;
use fastrsc_map_bake::baked_tree;
use fastrsc_map_bake::realms;
use fastrsc_map_bake::world_bake::{self, Inputs};

use crate::{nav_files, rebake, ruler_world};

const OPTIONS: [&str; 12] = [
    "--out",
    "--data-root",
    "--conf",
    "--client-cache",
    "--key",
    "--npc-spawns",
    "--nav-web",
    "--world-bundle",
    "--world-module",
    "--world3d",
    "--walker-tools",
    "--planner-files",
];

/// Where the bake keeps the realm's world bundle, which the bot lab fetches from the realm's root.
pub const WORLD_BUNDLE: &str = "api/lab/world.bundle";
/// What the lab boots of the bundle: `{"conf": <the realm's conf, by its path in the bundle>, "landscape": "authentic" |
/// "custom"}`, the landscape its client's collision is of.
pub const WORLD_JSON: &str = "api/lab/world.json";
/// The world's module and the runtime that loads it, which the lab runs the bundle in.
pub const WORLD_MODULE: &str = "api/lab/world.wasm";
pub const WORLD_RUNTIME: &str = "api/lab/world-runtime.js";
/// What stands in the realm as the lab's bots read it ([`ruler_world`]): the hosted engine's placement.
pub const WORLD_PLACEMENT: &str = "api/lab/placement.tsv";

/// The options a bake may go without: the client's cache, without which it has no 3D world.
const OPTIONAL: [&str; 6] =
    ["--client-cache", "--world-bundle", "--world-module", "--world3d", "--walker-tools", "--planner-files"];
/// The lab's options, given both or neither.
const LAB: [&str; 2] = ["--world-bundle", "--world-module"];

/// The process's exit code for `args`, as `RealmBake.main` exits.
pub fn main(args: &[String]) -> u8 {
    let realms = realms::realms(args);
    if realms.len() > 1 {
        return match realms::each(&realms) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("realm bake: the bakes failed");
                eprintln!("{e}");
                1
            }
        };
    }
    let o = match options(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("realm bake: {e}");
            eprintln!("usage: RealmBake {} <…>", OPTIONS.join(" <…> "));
            return 2;
        }
    };
    match bake(&o) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("realm bake: the bake failed");
            eprintln!("{e}");
            1
        }
    }
}

/// The options given, a later one in place of an earlier one of the same name.
struct Options(Vec<(&'static str, PathBuf)>);

impl Options {
    fn get(&self, k: &str) -> Option<&Path> {
        self.0.iter().find(|(o, _)| *o == k).map(|(_, v)| v.as_path())
    }

    fn req(&self, k: &str) -> &Path {
        self.get(k).expect("checked when parsed")
    }
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o: Vec<(&'static str, PathBuf)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let Some(&option) = OPTIONS.iter().find(|&&op| op == args[i]) else {
            return Err(format!("unknown argument {}", args[i]));
        };
        if i + 1 >= args.len() {
            return Err(format!("unknown argument {}", args[i]));
        }
        o.retain(|(k, _)| *k != option);
        o.push((option, PathBuf::from(&args[i + 1])));
        i += 2;
    }
    for option in OPTIONS {
        if !o.iter().any(|(k, _)| *k == option) && !OPTIONAL.contains(&option) {
            return Err(format!("no {option}"));
        }
    }
    if LAB.iter().filter(|l| o.iter().any(|(k, _)| k == *l)).count() == 1 {
        return Err(format!("the lab's [{}] given both or neither", LAB.join(", ")));
    }
    Ok(Options(o))
}

fn bake(o: &Options) -> io::Result<()> {
    let data_root = o.req("--data-root");
    let conf_arg = o.req("--conf");
    let realm_conf = data_root.join(conf_arg);
    let spawns = o.req("--npc-spawns");
    for file in [realm_conf.as_path(), spawns] {
        if !file.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("no file {}", file.display())));
        }
    }
    let inputs = Inputs {
        key: o.req("--key").display().to_string(),
        conf: ServerConf::at(&data_root.join("conf/server"))?,
        realm_conf: Some(realm_conf),
        client_cache: o.get("--client-cache").map(Path::to_path_buf),
        landscape_file: None,
        npc_spawns: Some(spawns.to_path_buf()),
    };
    let out = o.req("--out");
    let before = baked_tree::info(out);
    let log = &mut |line: &str| println!("{line}");
    world_bake::bake_with(&inputs, out, false, o.get("--world3d"), log)?;
    let keep = before.map(|b| b.hash);
    nav_files::add(
        out,
        &inputs,
        o.req("--nav-web"),
        o.get("--walker-tools"),
        o.get("--planner-files"),
        keep.as_deref(),
        log,
    )?;
    if let Some(bundle_dir) = o.get("--world-bundle") {
        let tmp = std::env::temp_dir();
        let world = crate::lab_nav::temp_file(&tmp, "world", ".json")?;
        let placement = crate::lab_nav::temp_file(&tmp, "placement", ".tsv")?;
        let result = (|| {
            let conf = conf_arg.display().to_string();
            ruler_world::write_file(data_root, &conf, &placement)?;
            let landscape = if inputs.world()?.has(Feature::CustomLandscape) { "custom" } else { "authentic" };
            std::fs::write(
                &world,
                format!("{{\"conf\":\"{}\",\"landscape\":\"{landscape}\"}}\n", conf.replace('\\', "/")),
            )?;
            let module = o.req("--world-module");
            // Java names these in a Map.of, whose order is the JVM's; only the log line reads it.
            let files = vec![
                (WORLD_BUNDLE.to_string(), world_bundle(bundle_dir)?),
                (WORLD_JSON.to_string(), world.clone()),
                (WORLD_MODULE.to_string(), module.join("world.wasm")),
                (WORLD_RUNTIME.to_string(), module.join("world-runtime.js")),
                (WORLD_PLACEMENT.to_string(), placement.clone()),
            ];
            rebake::add(out, &files, keep.as_deref(), log).map(|_| ())
        })();
        let _ = std::fs::remove_file(&world);
        let _ = std::fs::remove_file(&placement);
        result?;
    }
    Ok(())
}

/// The one `world-*.bundle` in `dir`.
pub fn world_bundle(dir: &Path) -> io::Result<PathBuf> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if is_bundle_name(&name) {
            found.push(p);
        }
    }
    if found.len() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} holds {} world bundles, not one", dir.display(), found.len()),
        ));
    }
    Ok(found.remove(0))
}

/// `world-[0-9a-f]+\.bundle`, matched whole.
fn is_bundle_name(name: &str) -> bool {
    name.strip_prefix("world-")
        .and_then(|r| r.strip_suffix(".bundle"))
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}
