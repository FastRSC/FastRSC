//! `LabNav`: the bot lab's tests' routing file for a realm, as its bake has it under `api/nav/` ([`crate::nav_files`]):
//! the walker file, of the realm's conf on a data root, its NPCs as the data places them.
//!
//! `lab-nav <data root> <realm conf> <out dir> [<walker tools>]` writes `walk` into the folder, `components` beside it
//! (per tile, row by row, its [`CollisionMap::component_id`] as a little-endian u16, which the walker's realm tests
//! hold its map components to), and with the walker's tools the hosted planner's files of it ([`planner_files::HOSTED`]:
//! `cut`, `edges`, `lbl`, `paid`, `sites`, `sitelist`), which the lab's bots route with.

use std::io::{self, Write};
use std::path::Path;

use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{CollisionMap, HEIGHT, WIDTH};
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map_bake::files;
use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::pathfinder::Pathfinder;
use fastrsc_nav::walkfile::walk_file::WalkFile;

use crate::planner_files;

pub const USAGE: &str = "LabNav <data root> <realm conf> <out dir> [<walker tools>]";

pub fn run(args: &[String]) -> io::Result<()> {
    if args.len() != 3 && args.len() != 4 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE));
    }
    let root = Path::new(&args[0]);
    let out = Path::new(&args[2]);
    let conf = ServerConf::at(&root.join("conf/server"))?;
    let world = WorldProfile::from_conf_file(&root.join(&args[1]), &[])?;
    let (data, overlay) = {
        let landscape = LandscapeSource::resolve(&conf, &world)?;
        let data = ServerData::load(&conf, &world, &landscape)?;
        (data, planner_files::overlay(&landscape)?)
    };
    std::fs::create_dir_all(out)?;
    let walk = out.join("walk");
    write_walk(&data, &walk)?;
    let map: &CollisionMap = data.collision_map();
    let mut components = Vec::with_capacity((WIDTH * HEIGHT * 2) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            components.extend_from_slice(&(map.component_id(x, y) as u16).to_le_bytes());
        }
    }
    std::fs::write(out.join("components"), components)?;
    if let Some(tools) = args.get(3) {
        let scratch = temp_dir(out, ".hosted-")?;
        let result = (|| {
            let made = planner_files::make(Path::new(tools), &walk, &overlay, &planner_files::sites(&data), &scratch)?;
            for part in planner_files::HOSTED {
                let (_, f) = made.iter().find(|(p, _)| p == part).expect("every hosted part");
                std::fs::rename(f, out.join(part))?;
            }
            // What the lab's tests check the bake's overlay against (the walker's own).
            std::fs::rename(scratch.join("overlay.bin"), out.join("overlay"))
        })();
        files::delete_tree(&scratch)?;
        result?;
    }
    Ok(())
}

/// The walker file of `data`'s world into `file`.
pub fn write_walk(data: &ServerData, file: &Path) -> io::Result<()> {
    let pf = Pathfinder::load(data, NavCaches::none()).map_err(io::Error::other)?;
    let walk = WalkFile::of(data, &pf).map_err(io::Error::other)?;
    let mut o = std::fs::File::create(file)?;
    walk.write(&mut o)?;
    o.flush()
}

/// `Files.createTempDirectory(dir, prefix)`: a new folder in `dir` whose name starts with `prefix`.
pub fn temp_dir(dir: &Path, prefix: &str) -> io::Result<std::path::PathBuf> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    for n in 0u64.. {
        let p = dir.join(format!("{prefix}{}{}", nanos as u64 ^ u64::from(std::process::id()), n));
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!("a free name")
}

/// `Files.createTempFile(dir, prefix, suffix)`: a new empty file in `dir`.
pub fn temp_file(dir: &Path, prefix: &str, suffix: &str) -> io::Result<std::path::PathBuf> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    for n in 0u64.. {
        let p = dir.join(format!("{prefix}{}{n}{suffix}", nanos as u64 ^ u64::from(std::process::id())));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!("a free name")
}
