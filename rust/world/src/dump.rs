//! The whole world image of a realm as text, one value a line: every setting, every definition's fields in order,
//! each hash-ordered collection in its iteration order, every region's tiles as a hash and a sample of regions in
//! full, the spawns, the quests, the drop tables and the spawn tables' answers for each NPC spawn. The Java module's
//! `ImageDump` writes the same text from its own image, and `tests/golden.rs` compares the bytes.

use std::path::Path;

use crate::WorldImage;
use crate::config::{ConfSettings, ConfigParser, ServerConfig};
use crate::drops::{NpcDrops, NpcDropsFormat};
use crate::map::{Landscape, TileDirections, world_area};
use crate::shape::{Dump, Record, quote};
use crate::spawn::{MoveRestrict, NpcLoc, SpawnChanges, SpawnTiles, StillSpawns, Wander2001};

/// Each dump's name, which of the two directories it boots from, and the conf it boots.
pub const REALMS: [[&str; 3]; 8] = [
    ["root-uranium", "root", "uranium.conf"],
    ["root-rsccabbage", "root", "rsccabbage.conf"],
    ["root-rsccoleslaw", "root", "rsccoleslaw.conf"],
    ["root-default", "root", "default.conf"],
    ["root-authentic-live", "root", "authentic-live.conf"],
    ["upstream-preservation", "upstream", "preservation.conf"],
    ["upstream-openpk", "upstream", "openpk.conf"],
    ["upstream-2001scape", "upstream", "2001scape.conf"],
];

fn line(out: &mut String, path: &str, value: &str) {
    out.push_str(path);
    out.push('=');
    out.push_str(value);
    out.push('\n');
}

fn inline(v: &impl Dump) -> String {
    let mut s = String::new();
    v.dump(&mut s);
    s
}

fn quoted(s: &str) -> String {
    let mut out = String::new();
    quote(s, &mut out);
    out
}

/// [`dump`], or where the server does not boot, the exception that stops it, the directory's path out of it.
pub fn dump_or_error(name: &str, dir: &Path, conf: &str) -> String {
    dump(name, dir, conf).unwrap_or_else(|e| {
        let root = dir.to_str().expect("a directory named in UTF-8");
        format!("image={}\nerror={}\n", quoted(name), quoted(&e.replace(root, "<root>")))
    })
}

/// The dump of the image a server started from `dir` with `conf` boots; `Err` is the `toString` of the exception that
/// stops the Java module's.
pub fn dump(name: &str, dir: &Path, conf: &str) -> Result<String, String> {
    let mut out = String::with_capacity(1 << 24);
    // Throwable.toString of the Java module's ConfigException.
    let stopped = |e: crate::config::ConfigException| format!("fastrsc.world.config.ConfigException: {e}");
    let loaded = ConfSettings::for_server(dir, conf).map_err(stopped)?;
    let config: ServerConfig = ConfigParser::parse(&loaded.settings, dir, &loaded.config_file).map_err(stopped)?;
    let image = WorldImage::build(dir, &config).map_err(|e| e.to_string())?;
    line(&mut out, "image", &quoted(name));
    let mut settings: Vec<(&String, &String)> = loaded.settings.values().iter().collect();
    settings.sort_by(|a, b| fastrsc_java::string::compare_to(a.0, b.0).cmp(&0));
    for (k, v) in settings {
        line(&mut out, &format!("settings{{{}}}", quoted(k)), &quoted(v));
    }
    line(&mut out, "config.configFile", &quoted(&config.config_file));
    config.database.dump_fields("config.database", &mut out);
    config.game.dump_fields("config.game", &mut out);
    config.client.dump_fields("config.client", &mut out);
    config.retro.dump_fields("config.retro", &mut out);
    config.custom.dump_fields("config.custom", &mut out);
    config.party.dump_fields("config.party", &mut out);
    config.discord.dump_fields("config.discord", &mut out);
    config.bank.dump_fields("config.bank", &mut out);
    config.kills.dump_fields("config.kills", &mut out);
    config.checks.dump_fields("config.checks", &mut out);
    config.events.dump_fields("config.events", &mut out);
    image.key.dump_fields("key", &mut out);
    image.definitions.dump_fields("definitions", &mut out);
    landscape(&mut out, &image.landscape);
    let d =
        TileDirections::load(dir, config.game.based_map_data, config.game.member_world).map_err(|e| e.to_string())?;
    directions(&mut out, &d);
    image.spawns.dump_fields("spawns", &mut out);
    image.quests.quests().dump_lines("quests", &mut out);
    drops(&mut out, &config, image.drops);
    spawn_tables(&mut out, &image.spawns.npcs);
    let root = dir.display().to_string();
    let problems: Vec<String> = image.problems.iter().map(|p| p.replace(&root, "<root>")).collect();
    problems.dump_lines("problems", &mut out);
    Ok(out)
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x100_0000_01b3;

/// Whether a region's tiles are written in full: every 37th, and every fifth of the row the fourth plane's spill
/// ends in.
pub fn sampled(region: i32) -> bool {
    region % 37 == 0 || (world_area::region_y(region) == 78 && world_area::region_x(region) % 5 == 0)
}

/// Each region: whether it exists and is shared, and the FNV-1a hash of its 2,304 tiles' eight values as the
/// accessors answer them, tile `(x % 48) * 48 + y % 48` after tile; a sampled region's bytes too.
fn landscape(out: &mut String, l: &Landscape) {
    line(out, "landscape.cells", &l.cells().to_string());
    let mut tile = vec![0u8; 8 * world_area::TILES_PER_REGION as usize];
    for r in 0..world_area::REGIONS {
        let x0 = world_area::region_x(r) * world_area::REGION_SIZE;
        let y0 = world_area::region_y(r) * world_area::REGION_SIZE;
        let mut at = 0;
        for i in 0..world_area::TILES_PER_REGION {
            let x = x0 + i / world_area::REGION_SIZE;
            let y = y0 + i % world_area::REGION_SIZE;
            let diagonal = l.diagonal_wall(x, y);
            let values = [
                l.traversal_mask(x, y) as u8,
                l.projectile_allowed(x, y) as u8 | (l.original_projectile_allowed(x, y) as u8) << 1,
                l.overlay(x, y) as u8,
                l.elevation(x, y) as u8,
                l.horizontal_wall(x, y) as u8,
                l.vertical_wall(x, y) as u8,
                (diagonal >> 8) as u8,
                diagonal as u8,
            ];
            tile[at..at + 8].copy_from_slice(&values);
            at += 8;
        }
        let mut h = FNV_OFFSET;
        for &b in &tile {
            h = (h ^ b as u64).wrapping_mul(FNV_PRIME);
        }
        let state = if !l.exists(r) {
            "absent"
        } else if l.shared(r) {
            "shared"
        } else {
            "own"
        };
        line(out, &format!("landscape.region[{r}]"), &format!("{state} {h:016x}"));
        if sampled(r) {
            let mut hex = String::with_capacity(tile.len() * 2);
            for &b in &tile {
                hex.push_str(&format!("{b:02x}"));
            }
            line(out, &format!("landscape.tiles[{r}]"), &hex);
        }
    }
}

fn directions(out: &mut String, d: &TileDirections) {
    line(out, "directions.size", &d.tiles.len().to_string());
    for i in 0..d.tiles.len() {
        line(out, &format!("directions[{i}]"), &format!("{}:{}", d.tiles[i], d.directions[i]));
    }
}

/// The tables as [`NpcDropsFormat`] writes them, then the iteration orders its sorting hides.
fn drops(out: &mut String, config: &ServerConfig, drops: &NpcDrops) {
    let text = NpcDropsFormat::write(config.custom.want_openpk_points, config.custom.want_custom_quests, drops);
    for (i, l) in fastrsc_java::string::split(&text, '\n').into_iter().enumerate() {
        line(out, &format!("drops[{i}]"), &quoted(l));
    }
    let keys: Vec<i32> = drops.tables.keys().copied().collect();
    keys.dump_lines("drops.tables.keys", out);
    drops.boneless.dump_lines("drops.boneless", out);
    drops.bat_boned.dump_lines("drops.batBoned", out);
    drops.big_boned.dump_lines("drops.bigBoned", out);
    drops.dragons.dump_lines("drops.dragons", out);
    drops.ashes.dump_lines("drops.ashes", out);
    match &drops.bad_luck {
        None => line(out, "drops.badLuck", "null"),
        Some(bad_luck) => {
            let keys: Vec<String> = bad_luck.modifiers.keys().cloned().collect();
            keys.dump_lines("drops.badLuck.keys", out);
        }
    }
}

/// What the spawn tables answer for each NPC spawn of the image, and the tables that do not depend on it.
fn spawn_tables(out: &mut String, npcs: &[NpcLoc]) {
    let mut restrict = String::new();
    for id in -1..1200 {
        restrict.push_str(&MoveRestrict::of(id).to_string());
    }
    line(out, "moveRestrict", &restrict);
    SpawnChanges::added().dump_lines("spawnChanges.added", out);
    for (i, n) in npcs.iter().enumerate() {
        line(
            out,
            &format!("spawnTables[{i}]"),
            &format!(
                "none={},retype={},moved={},move={},still={},pin={},radius={},typeRadius={},fitRadius={},squareRadius={},box={}",
                SpawnChanges::none(n),
                inline(&SpawnChanges::retype(n)),
                SpawnTiles::moved(n),
                inline(&SpawnTiles::r#move(n)),
                StillSpawns::still(n),
                inline(&StillSpawns::pin(n)),
                Wander2001::radius(n),
                Wander2001::type_radius(n),
                Wander2001::fit_radius(n),
                Wander2001::square_radius(n),
                inline(&Wander2001::r#box(n)),
            ),
        );
    }
}
