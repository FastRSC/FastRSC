//! `PlannerFiles`: the hosted planner's files of a realm, which the walker's own tools make from its walker file (the
//! walker is closed source: this runs its `table` tool as a process and reads what it wrote), the landscape's overlay
//! and the sites a player can act on.

use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use fastrsc_game_data::defs::boundary_locs;
use fastrsc_game_data::landscape::{LandscapeSource, REGION_SIZE, RawSector};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_java::string;

use crate::ruler_world;

/// What the lab's bots load of a realm beside its walker file, by what follows `<key>.` in a bake.
pub const HOSTED: [&str; 6] = ["cut", "edges", "lbl", "paid", "sites", "sitelist"];

/// The map's tiles: a floor's rows, and the floors stacked (the walker's `World::width`, `height`).
const WIDTH: usize = 1008;
const FLOOR_ROWS: usize = 944;
const FLOORS: usize = 4;
/// A sector of the landscape no file holds: its tiles' overlay (the tools read it as no floor drawn).
const MISSING: u8 = 255;

/// Where the bake keeps `part` of the realm `key`'s files.
pub fn path(key: &str, part: &str) -> String {
    format!("api/nav/{key}.{part}")
}

/// Each tile's ground overlay as the server's loader stores it, a byte a tile, row by row (`y * WIDTH + x`, the floors
/// stacked): what the client draws a floor on, which tells the void (walkable, nothing drawn) from the ground.
pub fn overlay(landscape: &LandscapeSource) -> io::Result<Vec<u8>> {
    overlay_from(|floor, x, y| landscape.sector(floor, x, y))
}

/// [`overlay`] of the landscape whose sectors `sector` reads.
pub fn overlay_from(sector: impl Fn(i32, i32, i32) -> io::Result<Option<Box<RawSector>>>) -> io::Result<Vec<u8>> {
    let n = REGION_SIZE;
    let mut out = vec![0u8; WIDTH * FLOOR_ROWS * FLOORS];
    for floor in 0..FLOORS {
        let mut sx = 0;
        while sx + n <= WIDTH {
            let mut sy = 0;
            while sy < FLOOR_ROWS {
                let s = sector(floor as i32, (sx / n + 48) as i32, (sy / n + 37) as i32)?;
                for xx in 0..n {
                    for yy in 0..n {
                        let y = sy + yy;
                        if y >= FLOOR_ROWS {
                            continue;
                        }
                        out[(floor * FLOOR_ROWS + y) * WIDTH + sx + xx] =
                            s.as_ref().map_or(MISSING, |s| s.ground_overlay[xx * n + yy]);
                    }
                }
                sy += n;
            }
            sx += n;
        }
    }
    Ok(out)
}

/// The sites a player can act on, a line each (the walker's `sites::parse_list`): each scenery, `scenery id x y dir`,
/// and each wall where the world keeps it ([`ruler_world::registered`]), `wall id x y dir`, whose def has a first action
/// other than walking there or a second other than examining it, the menu the client offers; and each wall def of that
/// menu, `walldef id`, which a wall the world puts in a placed one's place (a door opened or shut) may be.
pub fn sites(data: &ServerData) -> Vec<u8> {
    let mut out = String::new();
    for l in data.scenery_locs() {
        if let Some(d) = data.object(l.id)
            && acts(d.command1.as_deref(), d.command2.as_deref())
        {
            site(&mut out, "scenery", l.id, l.pos.x, l.pos.y, l.direction);
        }
    }
    let walls =
        ruler_world::registered(data.boundary_locs(), |l: &boundary_locs::Loc| vec![l.pos.x, l.pos.y, l.direction]);
    for l in walls {
        if let Some(d) = data.door_defs().get(l.id)
            && acts(d.command1.as_deref(), d.command2.as_deref())
        {
            site(&mut out, "wall", l.id, l.pos.x, l.pos.y, l.direction);
        }
    }
    for id in 0..data.door_defs().size() {
        if let Some(d) = data.door_defs().get(id)
            && acts(d.command1.as_deref(), d.command2.as_deref())
        {
            out.push_str(&format!("walldef {id}\n"));
        }
    }
    // Java encodes it US-ASCII, which writes `?` for anything past it; the lines are ASCII digits and words.
    out.into_bytes()
}

fn site(out: &mut String, kind: &str, id: i32, x: i32, y: i32, dir: i32) {
    out.push_str(&format!("{kind} {id} {x} {y} {dir}\n"));
}

/// Whether a def of these commands is acted on: its first other than WalkTo, or its second other than Examine.
pub fn acts(command1: Option<&str>, command2: Option<&str>) -> bool {
    other(command1, "WalkTo") || other(command2, "Examine")
}

fn other(command: Option<&str>, none: &str) -> bool {
    command.is_some_and(|c| !string::is_blank(c) && !string::equals_ignore_case(c, none))
}

/// Makes the realm's files of the walker file `walk`, the landscape's `overlay` and its `sites` ([`sites`]) with the
/// walker's `tools` (the folder of its `table`), in `scratch`. The hosted files, by [`HOSTED`]'s names.
pub fn make(
    tools: &Path,
    walk: &Path,
    overlay: &[u8],
    sites: &[u8],
    scratch: &Path,
) -> io::Result<Vec<(String, PathBuf)>> {
    let ground = scratch.join("overlay.bin");
    std::fs::write(&ground, overlay)?;
    let list = scratch.join("sites.txt");
    std::fs::write(&list, sites)?;
    let out = scratch.join("hosted");
    run(
        scratch,
        &tools.join("table"),
        &["labfiles".as_ref(), walk.as_os_str(), ground.as_os_str(), list.as_os_str(), out.as_os_str()],
    )?;
    let files: Vec<(String, PathBuf)> =
        HOSTED.iter().map(|part| (part.to_string(), scratch.join(format!("hosted.{part}")))).collect();
    for (_, f) in &files {
        if !f.is_file() {
            return Err(io::Error::other(format!(
                "the walker's tools wrote no {}",
                f.file_name().unwrap_or_default().to_string_lossy()
            )));
        }
    }
    Ok(files)
}

/// What a folder of planner files made beforehand holds beside the realm `<key>`'s files (`<key>.cut` and the rest of
/// [`HOSTED`]), by what follows `<key>.`: the walker file, the overlay and the sites they were made of
/// ([`crate::planner_inputs`] writes them).
pub const INPUTS: [&str; 3] = ["in-walk", "in-overlay", "in-sites"];

/// The hosted files of the realm `key` in `dir`, a folder of them made beforehand by the walker's tools the bake is given
/// (web's plannerFiles), when they were made of this walker file `walk`, `overlay` and `sites`; else none.
pub fn given(
    dir: &Path,
    key: &str,
    walk: &Path,
    overlay: &[u8],
    sites: &[u8],
) -> io::Result<Option<Vec<(String, PathBuf)>>> {
    let file = |part: &str| dir.join(format!("{key}.{part}"));
    if HOSTED.iter().chain(INPUTS.iter()).any(|part| !file(part).is_file()) {
        return Ok(None);
    }
    let same = std::fs::read(file("in-walk"))? == std::fs::read(walk)?
        && std::fs::read(file("in-overlay"))? == overlay
        && std::fs::read(file("in-sites"))? == sites;
    Ok(same.then(|| HOSTED.iter().map(|part| (part.to_string(), file(part))).collect()))
}

/// Runs a tool to its end in `dir`, what it prints kept in a log beside its files; fails with its last lines.
fn run(dir: &Path, tool: &Path, args: &[&std::ffi::OsStr]) -> io::Result<()> {
    if !is_executable(tool) {
        return Err(io::Error::other(format!("no walker tool {}: :bot-lang-rs:walkerTools builds it", tool.display())));
    }
    let name = tool.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let log = dir.join(format!("{name}.log"));
    let file = std::fs::File::create(&log)?;
    let status = Command::new(tool)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(file)
        .status()?;
    if !status.success() {
        let said = read_all_lines(&std::fs::read(&log)?);
        // Java's Process reports a tool killed by a signal as 128 plus the signal.
        let code = status.code().or_else(|| status.signal().map(|s| 128 + s)).unwrap_or(-1);
        return Err(io::Error::other(format!(
            "{name} {} failed ({code}): {}",
            args[0].to_string_lossy(),
            said[said.len().saturating_sub(8)..].join(" | ")
        )));
    }
    Ok(())
}

/// `Files.readAllLines(f, ISO_8859_1)`: lines ended by `\n`, `\r` or `\r\n`, a last unended one kept.
fn read_all_lines(b: &[u8]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\n' => lines.push(std::mem::take(&mut line)),
            b'\r' => {
                lines.push(std::mem::take(&mut line));
                if b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            }
            c => line.push(c as char),
        }
        i += 1;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn is_executable(f: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(f).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
