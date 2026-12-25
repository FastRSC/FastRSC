//! `fastrsc.server.NpcSpawnsTool`: writes each realm's NPC spawns as its worlds place them at boot
//! ([`GameWorld::populate`]), in index order, in `NpcLocs.json`'s format, for the map bake's `--npc-spawns`:
//!
//! ```text
//! npc-spawns-tool --data-root <dir> --out <dir> <key>=<conf>...
//! ```
//!
//! Each `<key>=<conf>` writes `<out>/<key>.json` for the realm conf `<conf>` (relative to the data root, or absolute),
//! read over the data root's `connections.conf` as a world boots. A spawn that keeps its index but never enters the
//! world is written with the id -1. Exits 0 when written, 1 when a world does not load, 2 on a usage error.

use fastrsc_server::host::live_check;
use fastrsc_server::model::game_world::GameWorld;
use fastrsc_server::rng::Streams;
use fastrsc_world::WorldImage;
use fastrsc_world::config::ConfigParser;
use fastrsc_world::spawn::NpcLoc;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The id of a spawn that keeps its index but never enters the world.
pub const NEVER_SPAWNS: i32 = -1;

/// The command's exit status: 0 written, 1 a world that does not load, 2 a usage error.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let usage = |err: &mut dyn Write| {
        let _ = writeln!(err, "usage: NpcSpawnsTool --data-root <dir> --out <dir> <key>=<conf>...");
        2
    };
    let (mut data_root, mut dir) = (None, None);
    let mut realms: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if (a == "--data-root" || a == "--out") && i + 1 < args.len() {
            i += 1;
            let p = PathBuf::from(&args[i]);
            if a == "--data-root" { data_root = Some(p) } else { dir = Some(p) }
        } else if let Some(eq) = a.find('=').filter(|&eq| !a.starts_with("--") && eq > 0 && eq < a.len() - 1) {
            // A LinkedHashMap's put: a key given again keeps its place and takes the later conf.
            let (key, conf) = (a[..eq].to_string(), a[eq + 1..].to_string());
            match realms.iter_mut().find(|(k, _)| *k == key) {
                Some(r) => r.1 = conf,
                None => realms.push((key, conf)),
            }
        } else {
            return usage(err);
        }
        i += 1;
    }
    let (Some(data_root), Some(dir)) = (data_root, dir) else { return usage(err) };
    if realms.is_empty() {
        return usage(err);
    }
    if let Err(e) = std::fs::create_dir_all(&dir) {
        let _ = writeln!(err, "npc-spawns: {}: {e}", dir.display());
        return 1;
    }
    for (key, conf) in &realms {
        let spawns = match spawns(&data_root, conf) {
            Ok(s) => s,
            Err(e) => {
                let _ = writeln!(err, "npc-spawns: {key} ({conf}) does not load: {e}");
                return 1;
            }
        };
        let file = dir.join(format!("{key}.json"));
        if let Err(e) = std::fs::write(&file, json(&spawns)) {
            let _ = writeln!(err, "npc-spawns: {}: {e}", file.display());
            return 1;
        }
        let _ = writeln!(out, "npc-spawns: {key}: {} spawns -> {}", spawns.len(), file.display());
    }
    0
}

/// The realm's spawns as its worlds place them, by index; one that never enters the world has the id -1. The world is
/// populated as a world's boot populates it, on a stream seeded 0 and its clock at 0 (NpcSpawnsTool.java's).
pub fn spawns(data_root: &Path, conf: &str) -> Result<Vec<NpcLoc>, String> {
    let raw = live_check::confs(data_root, conf, &BTreeMap::new()).map_err(|e| e.to_string())?;
    let config = ConfigParser::parse(&raw, data_root, conf).map_err(|e| e.to_string())?;
    let image = WorldImage::build(data_root, &config).map_err(|e| e.to_string())?;
    let tick = config.game.game_tick;
    let mut world = GameWorld::new(Arc::new(config), Arc::new(image), Streams::seeded(0), 0, tick);
    world.populate().map_err(|e| format!("{e:?}"))?;
    let mut out = Vec::with_capacity(world.npc_count);
    for i in 0..world.npc_count {
        let id = world.npcs[i].ok_or_else(|| format!("spawn {i} has no NPC"))?;
        let n = world.npc(id);
        // populate leaves a spawn that never enters the world dead and removed, its respawn never due.
        out.push(if n.mob.removed { NpcLoc { id: NEVER_SPAWNS, ..n.loc } } else { n.loc });
    }
    Ok(out)
}

/// `NpcLocs.json`'s format: `{"npclocs":[{"id":…,"start":{"X":…,"Y":…},"min":…,"max":…},…]}`.
pub fn json(spawns: &[NpcLoc]) -> String {
    let mut b = String::from("{\"npclocs\":[");
    for (i, s) in spawns.iter().enumerate() {
        if i > 0 {
            b.push(',');
        }
        let _ = write!(
            b,
            "{{\"id\":{},\"start\":{{\"X\":{},\"Y\":{}}},\"min\":{{\"X\":{},\"Y\":{}}},\"max\":{{\"X\":{},\"Y\":{}}}}}",
            s.id, s.start_x, s.start_y, s.min_x, s.min_y, s.max_x, s.max_y
        );
    }
    b.push_str("]}");
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawns_are_written_in_npclocs_format() {
        let s = [
            NpcLoc { id: 3, start_x: 10, start_y: 20, min_x: 8, max_x: 12, min_y: 18, max_y: 22 },
            NpcLoc { id: NEVER_SPAWNS, start_x: 1, start_y: 2, min_x: 1, max_x: 1, min_y: 2, max_y: 2 },
        ];
        assert_eq!(
            json(&s),
            "{\"npclocs\":[{\"id\":3,\"start\":{\"X\":10,\"Y\":20},\"min\":{\"X\":8,\"Y\":18},\"max\":{\"X\":12,\"Y\":22}},\
             {\"id\":-1,\"start\":{\"X\":1,\"Y\":2},\"min\":{\"X\":1,\"Y\":2},\"max\":{\"X\":1,\"Y\":2}}]}"
        );
        assert_eq!(json(&[]), "{\"npclocs\":[]}");
    }

    #[test]
    fn a_usage_error_exits_2() {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        for args in [&[][..], &["--data-root", "x", "--out", "y"][..], &["--data-root", "x", "--out", "y", "=c"][..]] {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            assert_eq!(run(&args, &mut out, &mut err), 2, "{args:?}");
        }
    }
}
