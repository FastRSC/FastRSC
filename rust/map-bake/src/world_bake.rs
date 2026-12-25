//! `WorldBake`: a world's map baked into a [`BakedTree`](crate::baked_tree): the 2D floors of both audiences, the
//! world data and items the pages read, and, given a client cache, the 3D world and the scenery atlas. A bake of the
//! same [`Inputs`] into a directory holding one already is skipped. The 3D world can be baked on its own ([`bake3d`])
//! and copied into any bake of the same [`Inputs::hash3d`].
//!
//! A static site ([`bake_site`]) is a bake's files without the gzipped copies, with the route planner's layers beside
//! them.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use fastrsc_game_data::data_views;
use fastrsc_game_data::defs::{npc_locs, scenery_locs};
use fastrsc_game_data::geometry::hidden_area;
use fastrsc_game_data::landscape::{self, LandscapeSource};
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map::json::Value;
use fastrsc_map::json::{Node, quote};
use fastrsc_map2d::{geojson, map_preview, terrain, walls, wilderness_blank};
use fastrsc_world3d_bake::{nav_site_bakers, object_previews, scenery_atlas, world_mesh};
use sha2::{Digest, Sha256};

use crate::baked_tree::{self, Info, PUBLIC_SET};
use crate::{drops, files, floor_tiles, item_views, public_transports};

/// What a bake is made from: its key in a host's URLs, the server's conf tree, the world's conf file (none for the
/// authentic world), the client's cache (none for a bake without the 3D world), an `.orsc` landscape in place of the
/// world's own, and the world's NPC spawns in `NpcLocs.json`'s format in place of its `NpcLocs`.
#[derive(Clone, Debug)]
pub struct Inputs {
    pub key: String,
    pub conf: ServerConf,
    pub realm_conf: Option<PathBuf>,
    pub client_cache: Option<PathBuf>,
    pub landscape_file: Option<PathBuf>,
    pub npc_spawns: Option<PathBuf>,
}

const _: () = assert!(
    baked_tree::MESH_FORMAT == world_mesh::FORMAT_VERSION && baked_tree::SCENERY_ATLAS_FORMAT == scenery_atlas::VERSION
);

/// The smallest file worth a gzipped copy, in bytes.
const GZIP_MIN: u64 = 1024;

impl Inputs {
    pub fn world(&self) -> io::Result<WorldProfile> {
        match &self.realm_conf {
            None => Ok(WorldProfile::authentic().clone()),
            Some(f) => WorldProfile::from_conf_file(f, &[]),
        }
    }

    /// A hash of every file the bake reads, and of what it is asked for.
    pub fn hash(&self, site: bool) -> io::Result<String> {
        let mut d = Sha256::new();
        text(&mut d, baked_tree::FORMAT);
        text(&mut d, &self.key);
        text(&mut d, self.world()?.name());
        text(&mut d, if site { "site" } else { "tree" });
        file(&mut d, self.realm_conf.as_deref())?;
        tree(&mut d, self.conf.root())?;
        file(&mut d, self.landscape_file.as_deref())?;
        file(&mut d, self.npc_spawns.as_deref())?;
        // A landscape named in place of the world's own, when no file is.
        let named = if self.landscape_file.is_some() {
            String::new()
        } else {
            landscape::setting(landscape::LANDSCAPE_ENV).unwrap_or_default()
        };
        text(&mut d, &named);
        // Java's -Dopenrsc.mapRev, which has no counterpart here.
        text(&mut d, "");
        match &self.client_cache {
            Some(cache) => {
                tree(&mut d, cache)?;
                d.update(object_previews::table_json().as_bytes());
            }
            None => text(&mut d, "no client cache"),
        }
        Ok(baked_tree::hex(d))
    }

    /// A hash of every file the 3D world of a bake reads, and of its format: what [`bake3d`] bakes. The key and the
    /// NPC spawns are not among them. An error when there is no client cache, so no 3D world.
    pub fn hash3d(&self) -> io::Result<String> {
        let Some(cache) = &self.client_cache else {
            return Err(io::Error::other(format!("{} has no client cache, so no 3D world", self.key)));
        };
        let mut d = Sha256::new();
        text(&mut d, &world3d_format());
        text(&mut d, self.world()?.name());
        file(&mut d, self.realm_conf.as_deref())?;
        tree(&mut d, self.conf.root())?;
        file(&mut d, self.landscape_file.as_deref())?;
        // The 3D world's manifest names the landscape file by its absolute path.
        text(&mut d, &world_mesh::stamp(self.landscape_file.as_deref()).unwrap_or_default());
        let named = if self.landscape_file.is_some() {
            String::new()
        } else {
            landscape::setting(landscape::LANDSCAPE_ENV).unwrap_or_default()
        };
        text(&mut d, &named);
        text(&mut d, &landscape::setting(landscape::MAP_REV_ENV).unwrap_or_default());
        tree(&mut d, cache)?;
        d.update(object_previews::table_json().as_bytes());
        Ok(baked_tree::hex(d))
    }
}

/// The format of a [`bake3d`] directory: its own layout's number, then the 3D world's and the scenery atlas's formats.
pub fn world3d_format() -> String {
    format!("1.{}.{}", baked_tree::MESH_FORMAT, baked_tree::SCENERY_ATLAS_FORMAT)
}

/// The file in a [`bake3d`] directory saying what it holds: its format, its inputs' [`Inputs::hash3d`], its world's
/// name.
pub const WORLD3D_INFO: &str = "world3d.json";

struct World3d {
    format: String,
    hash3d: String,
    world: String,
}

impl World3d {
    fn to_pretty_json(&self) -> String {
        format!(
            "{{\n  \"format\" : {},\n  \"hash3d\" : {},\n  \"world\" : {}\n}}",
            quote(&self.format),
            quote(&self.hash3d),
            quote(&self.world)
        )
    }
}

fn text(d: &mut Sha256, s: &str) {
    d.update(s.as_bytes());
    d.update([0]);
}

fn file(d: &mut Sha256, f: Option<&Path>) -> io::Result<()> {
    match f {
        None => text(d, "none"),
        Some(f) => {
            d.update(std::fs::read(f)?);
            d.update([0]);
        }
    }
    Ok(())
}

fn tree(d: &mut Sha256, dir: &Path) -> io::Result<()> {
    let mut list = files::regular_files(dir)?;
    list.sort_by(|a, b| files::compare_path_bytes(&a.0, &b.0));
    for (rel, path) in list {
        text(d, &rel);
        file(d, Some(&path))?;
    }
    Ok(())
}

/// Whether `bake_dir` holds a bake of `in_` of this code's format already.
pub fn is_current(bake_dir: &Path, inputs: &Inputs) -> io::Result<bool> {
    let Some(info) = baked_tree::info(bake_dir) else { return Ok(false) };
    Ok(info.format == baked_tree::FORMAT && info.inputs == inputs.hash(false)? && bake_dir.join(&info.hash).is_dir())
}

/// Bakes `inputs` into `bake_dir`, unless it holds a bake of them already and `force` is false: the files into a
/// directory of their hash, then `bake.json` naming it. Every older bake there but the one it replaces is deleted.
pub fn bake(inputs: &Inputs, bake_dir: &Path, force: bool, log: &mut dyn FnMut(&str)) -> io::Result<Info> {
    bake_with(inputs, bake_dir, force, None, log)
}

/// [`bake`], its 3D world copied from `world3d`, a [`bake3d`] directory, in place of exported: the same files as a bake
/// that exported them itself. None exports it. An error when `world3d` holds no 3D world of `inputs`
/// ([`is_current3d`]), or is given and `inputs` has no client cache.
pub fn bake_with(
    inputs: &Inputs,
    bake_dir: &Path,
    force: bool,
    world3d: Option<&Path>,
    log: &mut dyn FnMut(&str),
) -> io::Result<Info> {
    let input_hash = inputs.hash(false)?;
    let was = baked_tree::info(bake_dir);
    if !force
        && is_current(bake_dir, inputs)?
        && let Some(was) = was.clone()
    {
        log(&format!("already baked: {} holds {} of these inputs ({input_hash})", bake_dir.display(), was.hash));
        return Ok(was);
    }
    std::fs::create_dir_all(bake_dir)?;
    let staging = bake_dir.join(format!(".baking-{}-{}", std::process::id(), nanos()));
    let result = (|| {
        let has3d = bake_files(inputs, world3d, &staging, false, log)?;
        gzip_copies(&staging.join("api"))?;
        let hash = baked_tree::hash(&staging)?;
        let files_dir = bake_dir.join(&hash);
        if files_dir.is_dir() {
            files::delete_tree(&staging)?;
        } else {
            std::fs::rename(&staging, &files_dir)?;
        }
        let info = Info {
            format: baked_tree::FORMAT.to_string(),
            hash: hash.clone(),
            key: inputs.key.clone(),
            world: inputs.world()?.name().to_string(),
            conf: inputs.realm_conf.as_ref().and_then(|c| c.file_name()).map(|n| n.to_string_lossy().into_owned()),
            inputs: input_hash.clone(),
            has3d,
            baked: instant_now(),
        };
        let tmp = bake_dir.join(format!(".bake.json-{}", std::process::id()));
        std::fs::write(&tmp, info.to_pretty_json())?;
        std::fs::rename(&tmp, bake_dir.join(baked_tree::INFO))?;
        prune(bake_dir, &hash, was.as_ref().map(|w| w.hash.as_str()), log)?;
        log(&format!("baked {}/{hash}{}", bake_dir.display(), if has3d { "" } else { " (2D only: no client cache)" }));
        Ok(info)
    })();
    if staging.exists() {
        files::delete_tree(&staging)?;
    }
    result
}

/// Bakes `inputs` into a static site's `<site>/api/`, as a static host serves it to the 3D viewer: the files of a
/// [`bake`] without the gzipped copies, and the route planner's data beside them (`api/nav/`, the danger, components
/// and transports layers of each floor). Each part of `api/` the bake writes is replaced whole. Its 3D world is copied
/// from `world3d`, a [`bake3d`] directory, in place of exported; none exports it.
pub fn bake_site(inputs: &Inputs, site: &Path, world3d: Option<&Path>, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    std::fs::create_dir_all(site)?;
    let staging = site.join(format!(".baking-{}", std::process::id()));
    let result = (|| {
        bake_files(inputs, world3d, &staging, true, log)?;
        let api = site.join("api");
        std::fs::create_dir_all(&api)?;
        for part in std::fs::read_dir(staging.join("api"))? {
            let part = part?.path();
            let into = api.join(part.file_name().expect("a name"));
            if into.is_dir() {
                files::delete_tree(&into)?;
            } else if into.exists() {
                std::fs::remove_file(&into)?;
            }
            std::fs::rename(&part, &into)?;
        }
        log(&format!("static site tree ready: {}", api.display()));
        Ok(())
    })();
    if staging.exists() {
        files::delete_tree(&staging)?;
    }
    result
}

/// Bakes the 3D world of `inputs` into `out`, replacing whatever it held: under `out/api/` the files a bake's 3D world
/// is (`world3d/`, `map/scenery-atlas.*`), as a bake writes them before it arranges them for a host, and
/// `out/`[`WORLD3D_INFO`]. An error when `inputs` has no client cache.
pub fn bake3d(inputs: &Inputs, out: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let hash3d = inputs.hash3d()?;
    check_client_cache(inputs)?;
    let world = inputs.world()?;
    log(&format!(
        "baking the 3D world of {}: world {}, client cache {} ({hash3d})",
        inputs.key,
        world.name(),
        inputs.client_cache.as_deref().map_or(String::new(), |c| c.display().to_string())
    ));
    let parent = std::path::absolute(out)?.parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&parent)?;
    for entry in std::fs::read_dir(&parent)? {
        let p = entry?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with(".baking3d-") && !alive(pid(&name)) {
            files::delete_tree(&p)?;
            log(&format!("deleted {}", p.display()));
        }
    }
    let staging = parent.join(format!(".baking3d-{}-{}", std::process::id(), nanos()));
    let result = (|| {
        let landscape = Rc::new(open_landscape(inputs, &world)?);
        let scenery = ServerData::load(&inputs.conf, &world, &landscape)?.scenery_locs().to_vec();
        export3d(inputs, &world, landscape, &scenery, &staging.join("api"), log)?;
        let info = World3d { format: world3d_format(), hash3d: hash3d.clone(), world: world.name().to_string() };
        std::fs::write(staging.join(WORLD3D_INFO), info.to_pretty_json())?;
        if std::fs::symlink_metadata(out).is_ok() {
            files::delete_tree(out)?;
        }
        std::fs::rename(&staging, out)?;
        log(&format!("baked the 3D world into {}", out.display()));
        Ok(())
    })();
    if staging.exists() {
        files::delete_tree(&staging)?;
    }
    result
}

/// Whether `dir` holds a [`bake3d`] of `inputs`, of this code's format. An error when `inputs` has no client cache.
pub fn is_current3d(dir: &Path, inputs: &Inputs) -> io::Result<bool> {
    let Some(info) = world3d(dir) else {
        return Ok(false);
    };
    Ok(info.format == world3d_format() && inputs.hash3d()? == info.hash3d && dir.join("api").is_dir())
}

fn world3d(dir: &Path) -> Option<World3d> {
    let bytes = std::fs::read(dir.join(WORLD3D_INFO)).ok()?;
    let node = Node::parse_bytes(&bytes).ok()?;
    if !node.is_object() {
        return None;
    }
    let field = |name: &str| {
        let n = node.path(name);
        if n.is_missing() || n.is_null() { None } else { n.as_string().ok() }
    };
    Some(World3d {
        format: field("format").unwrap_or_else(|| "null".to_string()),
        hash3d: field("hash3d").unwrap_or_else(|| "null".to_string()),
        world: field("world").unwrap_or_else(|| "null".to_string()),
    })
}

fn check_world3d(inputs: &Inputs, dir: &Path) -> io::Result<()> {
    if !is_current3d(dir, inputs)? {
        let holds = match world3d(dir) {
            None => format!("no 3D world (no readable {WORLD3D_INFO})"),
            Some(info) => format!(
                "a 3D world of format {} and inputs {}{}",
                info.format,
                info.hash3d,
                if dir.join("api").is_dir() { "" } else { " without its api/" }
            ),
        };
        return Err(io::Error::other(format!(
            "{} holds {holds}, and {}'s is of format {} and inputs {}",
            dir.display(),
            inputs.key,
            world3d_format(),
            inputs.hash3d()?
        )));
    }
    Ok(())
}

fn check_client_cache(inputs: &Inputs) -> io::Result<()> {
    if let Some(cache) = &inputs.client_cache
        && !cache.join("video/library.orsc").is_file()
    {
        return Err(io::Error::other(format!("{} is not a client cache (no video/library.orsc)", cache.display())));
    }
    Ok(())
}

/// Bakes every file under `root/api`; whether the 3D world is among them.
fn bake_files(
    inputs: &Inputs,
    world3d: Option<&Path>,
    root: &Path,
    site: bool,
    log: &mut dyn FnMut(&str),
) -> io::Result<bool> {
    let world = inputs.world()?;
    let conf = &inputs.conf;
    let api = root.join("api");
    log(&format!(
        "baking {}: world {}, server data {}{}{}{}",
        inputs.key,
        world.name(),
        conf.root().display(),
        inputs.landscape_file.as_ref().map_or(String::new(), |l| format!(", landscape {}", l.display())),
        inputs
            .client_cache
            .as_ref()
            .map_or(", no client cache".to_string(), |c| format!(", client cache {}", c.display())),
        world3d.map_or(String::new(), |w| format!(", 3D world {}", w.display()))
    ));
    let has3d = inputs.client_cache.is_some();
    check_client_cache(inputs)?;
    if let Some(w) = world3d {
        check_world3d(inputs, w)?;
    }
    let landscape = Rc::new(open_landscape(inputs, &world)?);
    let data = spawned(inputs, ServerData::load(conf, &world, &landscape)?)?;
    floors(&data, &api, log)?;
    world_data(conf, &world, &data, &api, log)?;
    transports(&data, &api, log)?;
    if let Some(w) = world3d {
        copy_tree(&w.join("api"), &api)?;
        // Checked again: a bake3d may have replaced it during the 2D bake.
        check_world3d(inputs, w)?;
        log(&format!("3D world copied from {}", w.display()));
    } else if has3d {
        export3d(inputs, &world, landscape.clone(), data.scenery_locs(), &api, log)?;
    }
    if has3d {
        arrange_mesh(&api.join("world3d"), site)?;
    }
    if site {
        nav_site_bakers::export_snapshot(conf, &data, root)?;
        nav_site_bakers::export_danger(&data, root)?;
        nav_site_bakers::export_components(&data, root)?;
        nav_site_bakers::export_transports(&data, root)?;
    }
    Ok(has3d)
}

/// Arranges the mesh bake for the pages: a static site loses the TrueType face, which the 3D viewer never loads.
fn arrange_mesh(mesh: &Path, site: bool) -> io::Result<()> {
    if site {
        match std::fs::remove_file(mesh.join("font-h12b.ttf")) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// The 3D world's files under `api`: the mesh, the scenery atlas, the object previews.
fn export3d(
    inputs: &Inputs,
    world: &WorldProfile,
    landscape: Rc<LandscapeSource>,
    scenery: &[scenery_locs::Loc],
    api: &Path,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let mesh = api.join("world3d");
    let cache_dir = inputs.client_cache.as_deref().expect("a 3D bake's client cache");
    let cache = cache_dir.display().to_string();
    world_mesh::export(&cache, &mesh, log, &inputs.conf, world, landscape, inputs.landscape_file.as_deref())?;
    scenery_atlas_into(&cache, scenery, &api.join("map"), log)?;
    object_previews::export(&cache, &mesh, log)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    for (rel, f) in files::regular_files(from)? {
        let into = to.join(&rel);
        if let Some(parent) = into.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if std::fs::symlink_metadata(&into).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, into.display().to_string()));
        }
        std::fs::copy(&f, &into)?;
    }
    Ok(())
}

fn scenery_atlas_into(
    cache: &str,
    scenery: &[scenery_locs::Loc],
    map: &Path,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let work = map.join(".scenery-atlas");
    scenery_atlas::bake(cache, scenery, &work)?;
    if !scenery_atlas::is_baked(&work) {
        return Err(io::Error::other("the scenery atlas was not baked"));
    }
    std::fs::rename(scenery_atlas::atlas_png(&work), map.join("scenery-atlas.png"))?;
    std::fs::rename(scenery_atlas::atlas_json(&work), map.join("scenery-atlas.json"))?;
    files::delete_tree(&work)?;
    log("scenery atlas ok");
    Ok(())
}

/// The world `inputs` names, as the bake reads it: on its landscape, with its NPC spawns.
pub fn server_data(inputs: &Inputs) -> io::Result<ServerData> {
    let world = inputs.world()?;
    let landscape = open_landscape(inputs, &world)?;
    spawned(inputs, ServerData::load(&inputs.conf, &world, &landscape)?)
}

/// `data` with `inputs`' NPC spawns, when it names a file of them; else `data` as it is.
pub fn spawned(inputs: &Inputs, data: ServerData) -> io::Result<ServerData> {
    match &inputs.npc_spawns {
        None => Ok(data),
        Some(f) => Ok(data.with_npc_locs(npc_locs::load(f)?)),
    }
}

/// The landscape `inputs` names: its `.orsc` file, else the world's own.
pub fn open_landscape(inputs: &Inputs, world: &WorldProfile) -> io::Result<LandscapeSource> {
    match &inputs.landscape_file {
        Some(f) => LandscapeSource::from_orsc(f),
        None => LandscapeSource::resolve(&inputs.conf, world),
    }
}

/// `map/floors` and each floor's layers in both image sets.
fn floors(data: &ServerData, api: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    std::fs::create_dir_all(api.join("map/floor"))?;
    let scale = [("terrain", terrain::SCALE), ("walls-fill", walls::SCALE), ("walls-lines", walls::LINES_SCALE)];
    let int = |v: i64| Value::Int(v);
    let hidden = hidden_area::DRAWN;
    let floors_json = Value::object(vec![
        ("floors", Value::Array((0..FLOOR_COUNT).map(|f| int(i64::from(f))).collect())),
        ("width", int(i64::from(WIDTH))),
        ("floorHeight", int(i64::from(FLOOR_HEIGHT))),
        ("imageSets", Value::Array(vec![Value::str(PUBLIC_SET)])),
        (
            "hidden",
            Value::object(vec![
                ("x0", int(i64::from(hidden.x0))),
                ("x1", int(i64::from(hidden.x1))),
                ("z0", int(i64::from(hidden.z0))),
                ("z1", int(i64::from(hidden.z1))),
            ]),
        ),
        (
            "tiles",
            Value::object(vec![
                ("px", int(floor_tiles::PX as i64)),
                ("pxPerTile", Value::object(scale.iter().map(|&(p, s)| (p, int(s as i64))).collect())),
                (
                    "levels",
                    Value::object(
                        scale
                            .iter()
                            .map(|&(p, s)| {
                                (p, int(i64::from(floor_tiles::levels(WIDTH as usize * s, FLOOR_HEIGHT as usize * s))))
                            })
                            .collect(),
                    ),
                ),
            ]),
        ),
    ]);
    write(&api.join("map/floors"), &floors_json)?;
    let root = api.parent().expect("api has a parent");
    let cm = data.collision_map();
    let floor_file = |f: i32, part: &str, set: Option<&str>| root.join(baked_tree::floor_file(f, part, set));
    let tiles_of =
        |f: i32, part: &str, set: Option<&str>| root.join(floor_tiles::dir(&baked_tree::floor_file(f, part, set)));
    for f in 0..FLOOR_COUNT {
        let terrain_img = terrain::render(f, cm, data.tile_defs(), false, 1);
        // The terrain is the same for both: the page draws the hidden rectangle over it, cleared where a viewer's
        // own characters see.
        let terrain_png = map_preview::png(&terrain_img);
        std::fs::write(floor_file(f, ".png", None), &terrain_png)?;
        std::fs::write(floor_file(f, ".png", Some(PUBLIC_SET)), &terrain_png)?;
        drop(terrain_png);
        floor_tiles::write(&terrain_img, &[&tiles_of(f, ".png", None), &tiles_of(f, ".png", Some(PUBLIC_SET))])?;
        drop(terrain_img);
        for (part, name) in [(walls::Part::Fill, ".walls-fill.png"), (walls::Part::Lines, ".walls-lines.png")] {
            let img = walls::render(f, cm, part, 1);
            let png = map_preview::png(&img);
            std::fs::write(floor_file(f, name, None), &png)?;
            std::fs::write(floor_file(f, name, Some(PUBLIC_SET)), &png)?;
            drop(png);
            floor_tiles::write(&img, &[&tiles_of(f, name, None), &tiles_of(f, name, Some(PUBLIC_SET))])?;
        }
        let geo = geojson::build_floor(
            f,
            data.boundary_locs(),
            data.door_defs(),
            data.scenery_locs(),
            data.object_defs(),
            Some(&[]),
            data.npc_locs(),
            Some(data.npc_defs()),
            Some(data),
        );
        write(&floor_file(f, ".geojson", None), &geo)?;
        write(&floor_file(f, ".geojson", Some(PUBLIC_SET)), &wilderness_blank::features(&geo))?;
    }
    log(&format!("2D floors: {FLOOR_COUNT} floors, the staff's set and the public's"));
    Ok(())
}

/// `world/`'s scenery, boundaries, NPC spawns, NPC defs and drops, and wearables, and `items/`.
fn world_data(
    conf: &ServerConf,
    world: &WorldProfile,
    data: &ServerData,
    api: &Path,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let w = api.join("world");
    std::fs::create_dir_all(&w)?;
    write(&w.join("scenery.json"), &Value::Array(data_views::scenery(data.scenery_locs())))?;
    write(&w.join("boundaries.json"), &data_views::boundaries(data.boundary_locs()))?;
    write(&w.join("npc-spawns.json"), &Value::Array(data_views::spawns(data.npc_locs(), Some(data.npc_defs()))))?;
    let scale = data_views::npc_respawn_scale(conf, world)?;
    write(&w.join("npc-defs.json"), &Value::Array(data_views::npc_defs(data.npc_defs(), scale)))?;
    write(&w.join("wearables.json"), &data_views::wearables(Some(data.item_defs())))?;
    drops::write_drops(world, data.item_defs(), &w, log)?;
    let items = api.join("items");
    std::fs::create_dir_all(&items)?;
    write(&items.join("defs"), &item_views::names(data.item_defs()))?;
    write(&items.join("defs-full"), &item_views::full(data.item_defs(), |t| data.affected_types(t).to_vec()))?;
    log(&format!(
        "world data: {} scenery, {} NPC spawns, {} items",
        data.scenery_locs().len(),
        data.npc_locs().len(),
        data.item_defs().size()
    ));
    Ok(())
}

/// `map/transports.json`, the transports anyone is shown ([`public_transports`]).
fn transports(data: &ServerData, api: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let file = public_transports::of(data);
    write(&api.join("map/transports.json"), &file.to_value())?;
    log(&format!("transports: {} places", file.places.len()));
    Ok(())
}

/// A `<name>.gz` beside each text file of [`GZIP_MIN`] bytes or more: `GZIPOutputStream`'s bytes.
fn gzip_copies(dir: &Path) -> io::Result<()> {
    for (_, f) in files::regular_files(dir)? {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !baked_tree::compressible(&name) || std::fs::metadata(&f)?.len() < GZIP_MIN {
            continue;
        }
        let bytes = std::fs::read(&f)?;
        std::fs::write(f.with_file_name(format!("{name}.gz")), gzip(&bytes))?;
    }
    Ok(())
}

/// `GZIPOutputStream`: its fixed header, the raw deflate at the default level, then the CRC-32 and length.
pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let zlib = fastrsc_java::zip::deflate(6, bytes);
    let raw = &zlib[2..zlib.len() - 4];
    let mut out = Vec::with_capacity(raw.len() + 18);
    out.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff]).expect("a Vec takes the bytes");
    out.extend_from_slice(raw);
    out.extend_from_slice(&fastrsc_java::zip::crc32(0, bytes).to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out
}

/// Deletes every bake under `bake_dir` but `keep` and `previous`, and any unfinished one whose process is gone.
fn prune(bake_dir: &Path, keep: &str, previous: Option<&str>, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    for entry in std::fs::read_dir(bake_dir)? {
        let p = entry?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let is_hash =
            name.len() == baked_tree::HASH_CHARS && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let old = is_hash && name != keep && Some(name.as_str()) != previous;
        let unfinished = name.starts_with(".baking-") && !alive(pid(&name));
        if p.is_dir() && (old || unfinished) {
            files::delete_tree(&p)?;
            log(&format!("deleted {}", p.display()));
        }
    }
    Ok(())
}

fn pid(staging: &str) -> i64 {
    staging.split('-').nth(1).and_then(|p| fastrsc_java::number::parse_long(p, 10).ok()).unwrap_or(-1)
}

/// `ProcessHandle.of(pid).isPresent()`.
fn alive(pid: i64) -> bool {
    pid > 0 && Path::new(&format!("/proc/{pid}")).exists()
}

fn write(file: &Path, value: &Value) -> io::Result<()> {
    std::fs::write(file, value.to_json())
}

fn nanos() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// `Instant.now().toString()`: ISO-8601 in UTC, its fraction in groups of three digits as it needs them.
pub fn instant_now() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    instant_string(d.as_secs() as i64, d.subsec_nanos())
}

pub fn instant_string(secs: i64, nanos: u32) -> String {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let mut out = format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60);
    if nanos > 0 {
        if nanos.is_multiple_of(1_000_000) {
            out.push_str(&format!(".{:03}", nanos / 1_000_000));
        } else if nanos.is_multiple_of(1000) {
            out.push_str(&format!(".{:06}", nanos / 1000));
        } else {
            out.push_str(&format!(".{nanos:09}"));
        }
    }
    out.push('Z');
    out
}

/// Howard Hinnant's days-to-civil.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instants_as_java_writes_them() {
        assert_eq!(instant_string(1_798_113_599, 183_309_936), "2026-12-24T11:59:59.183309936Z");
        assert_eq!(instant_string(0, 0), "1970-01-01T00:00:00Z");
        assert_eq!(instant_string(951_782_400, 5_000_000), "2000-02-29T00:00:00.005Z");
        assert_eq!(instant_string(951_782_400, 5_000), "2000-02-29T00:00:00.000005Z");
    }
}
