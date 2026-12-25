//! `BakedWorld`: the world's map, baked by the map's bake tool (`map-bake`, `MapBakeMain`) into
//! [`WorldAssets::bakes`] and served from there ([`super::baked_assets_controller`]). A bake of the world's data already
//! there is opened at once; otherwise the tool bakes it in a process of its own, the bake there before it served
//! meanwhile when there is one, and the new bake once it is done. Thread-safe.
//!
//! The Java runs the tool on its own JVM and classpath with a 1 GiB heap; this runs the `map-bake` program, by default
//! the one beside this program ([`default_program`]). The landscape a `-Dopenrsc.landscape` would name reaches it as
//! the environment's `OPENRSC_LANDSCAPE`, which it inherits.

use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, LazyLock, Mutex};

use fastrsc_game_data::server_data::ServerData;
use fastrsc_map_bake::baked_tree::BakedTree;
use fastrsc_map_bake::world_bake::{self, Inputs};

use super::WorldAssets;
use crate::log::{self, Level, Logger};

static LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.livemap.assets.BakedWorld"));

fn info(msg: &str) {
    LOG(Level::Info, msg, None);
}

#[derive(Default)]
struct State {
    tree: Option<Arc<BakedTree>>,
    previous: Option<Arc<BakedTree>>,
    failure: Option<String>,
}

pub struct BakedWorld {
    assets: WorldAssets,
    inputs: Inputs,
    program: PathBuf,
    state: Mutex<State>,
    bake: Mutex<Option<Child>>,
}

/// The `map-bake` program beside this one: in its folder, or the folder above for a test binary in `deps/`.
pub fn default_program() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let mut dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    if dir.file_name().is_some_and(|n| n == "deps") {
        dir.pop();
    }
    dir.join("map-bake")
}

impl BakedWorld {
    /// The world `data` is of, baked by `program` ([`default_program`] for the usual one).
    pub fn new(assets: WorldAssets, data: &ServerData, program: PathBuf) -> io::Result<Arc<BakedWorld>> {
        let inputs = assets.inputs(data.world())?;
        Ok(Arc::new(BakedWorld {
            assets,
            inputs,
            program,
            state: Mutex::new(State::default()),
            bake: Mutex::new(None),
        }))
    }

    /// `@PostConstruct`: opens the bake there, and bakes on a thread of its own when it is not of these inputs.
    pub fn open_or_bake(self: &Arc<Self>) {
        let bakes = self.assets.bakes();
        let mut force = false;
        match world_bake::is_current(&bakes, &self.inputs).map_err(|e| e.to_string()) {
            Ok(true) => match BakedTree::open(&bakes) {
                Ok(tree) => {
                    info(&format!("world map: bake {} of {}", tree.hash(), bakes.display()));
                    self.state.lock().unwrap().tree = Some(Arc::new(tree));
                    return;
                }
                Err(e) => {
                    info(&format!("world map: rebaking {}: {e}", bakes.display()));
                    force = true;
                }
            },
            Ok(false) => {}
            Err(e) => {
                info(&format!("world map: rebaking {}: {e}", bakes.display()));
                force = true;
            }
        }
        if !force {
            match BakedTree::open(&bakes) {
                Ok(tree) => {
                    info(&format!(
                        "world map: serving bake {} of {} while it bakes again",
                        tree.hash(),
                        bakes.display()
                    ));
                    self.state.lock().unwrap().tree = Some(Arc::new(tree));
                }
                Err(e) => info(&format!("world map: no bake to serve while it bakes: {e}")),
            }
        }
        let me = Arc::clone(self);
        std::thread::Builder::new()
            .name("world map bake".into())
            .spawn(move || me.bake_and_open(force))
            .expect("a thread for the bake");
    }

    /// `@PreDestroy`: ends a bake under way.
    pub fn stop(&self) {
        if let Some(p) = self.bake.lock().unwrap().as_mut() {
            let _ = p.kill();
        }
    }

    fn bake_and_open(&self, force: bool) {
        let bakes = self.assets.bakes();
        let result = (|| -> Result<Arc<BakedTree>, String> {
            info(&format!("world map: baking into {}", bakes.display()));
            let (reader, writer) = io::pipe().map_err(|e| e.to_string())?;
            let mut command = Command::new(&self.program);
            command.args(self.command(force)).stdout(writer.try_clone().map_err(|e| e.to_string())?).stderr(writer);
            let child = command.spawn().map_err(|e| format!("Cannot run program \"{}\": {e}", self.program.display()));
            drop(command);
            *self.bake.lock().unwrap() = Some(child?);
            for line in BufReader::new(reader).lines() {
                let line = line.map_err(|e| e.to_string())?;
                info(&format!("world map bake: {line}"));
            }
            let status = self.bake.lock().unwrap().as_mut().expect("the bake").wait().map_err(|e| e.to_string())?;
            let exit = exit_value(status);
            if exit != 0 {
                return Err(format!("the bake exited {exit}"));
            }
            BakedTree::open(&bakes).map(Arc::new)
        })();
        *self.bake.lock().unwrap() = None;
        let mut s = self.state.lock().unwrap();
        match result {
            Ok(baked) => {
                s.previous = s.tree.replace(Arc::clone(&baked));
                s.failure = None;
                info(&format!("world map: baked {} into {}", baked.hash(), bakes.display()));
            }
            Err(e) => {
                LOG(
                    Level::Error,
                    &format!(
                        "world map: the bake failed: {e}; the map {}",
                        if s.tree.is_some() { "stays on the bake before it" } else { "is unavailable" }
                    ),
                    None,
                );
                s.failure = Some(e);
            }
        }
    }

    /// The bake tool's arguments, baking even a bake of the same inputs when `force`.
    pub fn command(&self, force: bool) -> Vec<String> {
        let abs = |p: &Path| fastrsc_game_data::server_conf::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        let mut c = vec![
            "--out".to_string(),
            self.assets.bakes().display().to_string(),
            "--server-conf".into(),
            abs(self.inputs.conf.root()).display().to_string(),
            "--key".into(),
            self.inputs.key.clone(),
            "--client-cache".into(),
            self.inputs.client_cache.as_deref().map_or("none".into(), |p| abs(p).display().to_string()),
        ];
        if let Some(r) = &self.inputs.realm_conf {
            c.extend(["--conf".into(), abs(r).display().to_string()]);
        }
        if force {
            c.push("--force".into());
        }
        if let Some(l) = &self.inputs.landscape_file {
            c.extend(["--landscape".into(), abs(l).display().to_string()]);
        }
        c
    }

    /// The bake being served; none while the first bakes, or when it failed.
    pub fn tree(&self) -> Option<Arc<BakedTree>> {
        self.state.lock().unwrap().tree.clone()
    }

    /// Why the last bake failed; none while it bakes, or once one is served.
    pub fn failure(&self) -> Option<String> {
        self.state.lock().unwrap().failure.clone()
    }

    /// The bake served under the root `hash`: the one served now, or the one it replaced, which a page opened before
    /// may still ask for; none for any other.
    pub fn tree_of(&self, hash: &str) -> Option<Arc<BakedTree>> {
        let s = self.state.lock().unwrap();
        [&s.tree, &s.previous].into_iter().flatten().find(|t| t.hash() == hash).cloned()
    }

    /// The root the bake is served under, `/c/<key>/<hash>`; none while there is none.
    pub fn root(&self) -> Option<String> {
        self.tree().map(|t| format!("/c/{}/{}", self.inputs.key, t.hash()))
    }

    pub fn key(&self) -> &str {
        &self.inputs.key
    }
}

/// `Process.exitValue()`: the exit code, or 128 plus the signal that ended it.
fn exit_value(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}
