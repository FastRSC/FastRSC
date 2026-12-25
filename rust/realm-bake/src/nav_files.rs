//! `NavFiles`: the route planner the pages run, in a realm's bake under `api/nav/`, where the planner's worker fetches
//! its files from the realm's root (rsc-map-renderer viewer `navWorker.ts`): nav-web's module and its JS runtime, the
//! world's snapshot it plans over ([`nav_site_bakers::export_snapshot`]); and the walker file ([`WalkFile`]),
//! `<key>.walk`, which the Rust walker plans over and the page's walk reads its crossings from.

use std::io;
use std::path::{Path, PathBuf};

use fastrsc_game_data::server_data::ServerData;
use fastrsc_map_bake::files;
use fastrsc_map_bake::world_bake::{self, Inputs};
use fastrsc_world3d_bake::nav_site_bakers;

use crate::lab_nav::{temp_dir, write_walk};
use crate::{planner_files, rebake};

pub const WASM: &str = "api/nav/nav.wasm";
pub const RUNTIME: &str = "api/nav/wasm-gc-module-runtime.js";
pub const SNAPSHOT: &str = nav_site_bakers::SNAPSHOT;

/// Where the bake keeps the walker file of the realm `key`.
pub fn walk_file(key: &str) -> String {
    format!("api/nav/{key}.walk")
}

/// Adds the planner's files of `inputs`' world to the bake in `bake_dir` ([`rebake::add`]), with `nav_web`'s module;
/// `keep` is the bake a host may still be serving. With `walker_tools`, the folder of the walker's tools, the hosted
/// planner's files of the walker file written here too ([`planner_files`]), which the bot lab's bots route with; none
/// in a build without the walker, whose lab's bots then have no routes. With `planner_files`, a folder those tools made
/// them in beforehand, they are taken from there when they are of the same inputs ([`planner_files::given`]).
pub fn add(
    bake_dir: &Path,
    inputs: &Inputs,
    nav_web: &Path,
    walker_tools: Option<&Path>,
    planner_files: Option<&Path>,
    keep: Option<&str>,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let (data, overlay) = load(inputs, walker_tools.is_some())?;
    let sites = planner_files::sites(&data);
    let parent = std::path::absolute(bake_dir)?;
    let scratch = temp_dir(parent.parent().unwrap_or(&parent), ".nav-")?;
    let result = (|| {
        let walk = scratch.join("realm.walk");
        write_walk(&data, &walk)?;
        nav_site_bakers::export_snapshot(&inputs.conf, &data, &scratch)?;
        let mut files: Vec<(String, PathBuf)> = vec![
            (SNAPSHOT.to_string(), scratch.join(SNAPSHOT)),
            (walk_file(&inputs.key), walk.clone()),
            (WASM.to_string(), nav_web.join("nav.wasm")),
            (RUNTIME.to_string(), nav_web.join("wasm-gc-module-runtime.js")),
        ];
        if let (Some(tools), Some(overlay)) = (walker_tools, &overlay) {
            let given = match planner_files {
                Some(dir) => planner_files::given(dir, &inputs.key, &walk, overlay, &sites)?,
                None => None,
            };
            let hosted = match (given, planner_files) {
                (Some(hosted), Some(dir)) => {
                    log(&format!("planner files: {}'s, of the same walker file, overlay and sites", dir.display()));
                    hosted
                }
                (_, given_dir) => {
                    if let Some(dir) = given_dir {
                        log(&format!("planner files: {} holds none of these inputs: made here", dir.display()));
                    }
                    let hosted = scratch.join("hosted");
                    std::fs::create_dir(&hosted)?;
                    planner_files::make(tools, &walk, overlay, &sites, &hosted)?
                }
            };
            for (part, file) in hosted {
                put(&mut files, planner_files::path(&inputs.key, &part), file);
            }
        }
        for (_, f) in &files {
            if !f.is_file() {
                return Err(io::Error::other(format!("no file {}", f.display())));
            }
        }
        rebake::add(bake_dir, &files, keep, log).map(|_| ())
    })();
    files::delete_tree(&scratch)?;
    result
}

/// A realm's data as its bake loads it, its NPCs placed, and with `overlay` its ground's overlay too.
pub fn load(inputs: &Inputs, overlay: bool) -> io::Result<(ServerData, Option<Vec<u8>>)> {
    let world = inputs.world()?;
    let landscape = world_bake::open_landscape(inputs, &world)?;
    let data = world_bake::spawned(inputs, ServerData::load(&inputs.conf, &world, &landscape)?)?;
    let overlay = if overlay { Some(planner_files::overlay(&landscape)?) } else { None };
    Ok((data, overlay))
}

/// Java's `LinkedHashMap.put`: a key already there keeps its place and takes the new file.
fn put(files: &mut Vec<(String, PathBuf)>, key: String, file: PathBuf) {
    match files.iter_mut().find(|(k, _)| *k == key) {
        Some(e) => e.1 = file,
        None => files.push((key, file)),
    }
}
