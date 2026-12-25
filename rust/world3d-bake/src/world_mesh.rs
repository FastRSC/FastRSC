//! `WorldMeshExporter`: the 3D world for the browser's viewer: each 48-tile cell's terrain, walls and roofs, by plane,
//! packed into bundles (`bundle/f<plane>_<n>.bin`), and beside them the libraries and atlases the viewer draws
//! scenery, doors, npcs, items, players and text with, the texture array and the occluder field, listed by
//! `manifest.json`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_client_render::three::mesh_exporter::{Group, MeshExporter};
use fastrsc_client_render::three::region_exporter;
use fastrsc_game_data::defs::{boundary_locs, scenery_locs};
use fastrsc_game_data::geometry::hidden_area;
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::{Feature, WorldProfile};
use fastrsc_java::number::round_float;
use fastrsc_map::json::{Node, Value};

use crate::bake_json::{self, int};
use crate::landscape_sector_provider::{LandscapeSectorProvider, Shared};
use crate::mesh_bundles::{self, Entry};
use crate::object_lib::clamp_i16;
use crate::occluder_field::{self, OccluderField};
use crate::{door_lib, font_atlas, item_atlas, npc_atlas, object_lib, player_layers, texture_pack};

pub const FORMAT_VERSION: i32 = 31;

/// Kind 3 is never written: the viewer places scenery from the model library. Kinds 4 to 7 are the walls and roofs of
/// floors 1 and 2 as the ground floor's load builds them, at their height.
const KIND_NAMES: [&str; 8] = ["terrain", "walls", "roofs", "scenery", "walls1", "roofs1", "walls2", "roofs2"];

/// The sector range the bake covers, inclusive.
const SEC_X_MIN: i32 = 48;
const SEC_X_MAX: i32 = 68;
const SEC_Y_MIN: i32 = 37;
const SEC_Y_MAX: i32 = 57;

/// `bakeIsCurrent`: whether `out_dir` holds a bake of this format of `world` on `landscape_file`.
pub fn bake_is_current(out_dir: &Path, world: &WorldProfile, landscape_file: Option<&Path>) -> bool {
    let Ok(bytes) = std::fs::read(out_dir.join("manifest.json")) else {
        return false;
    };
    let Ok(manifest) = Node::parse_bytes(&bytes) else {
        return false;
    };
    if manifest.path("version").as_int_or(-1) != FORMAT_VERSION {
        return false;
    }
    let baked_world = string(manifest.path("world"));
    baked_world.as_deref().unwrap_or(WorldProfile::authentic().name()) == world.name()
        && string(manifest.path("landscapeFile")) == stamp(landscape_file)
}

/// `bakedWorld`: the world `out_dir`'s bake is of; none without a manifest.
pub fn baked_world(out_dir: &Path) -> io::Result<Option<String>> {
    let mf = out_dir.join("manifest.json");
    if !mf.is_file() {
        return Ok(None);
    }
    let manifest = Node::parse_bytes(&std::fs::read(mf)?).map_err(|e| io::Error::other(format!("{e:?}")))?;
    Ok(Some(string(manifest.path("world")).unwrap_or_else(|| WorldProfile::authentic().name().to_string())))
}

fn string(node: &Node) -> Option<String> {
    if node.is_null() || node.is_missing() { None } else { Some(node.as_string_or("")) }
}

/// `stamp`: the landscape file's absolute, normalised path (`toAbsolutePath().normalize()`).
pub fn stamp(landscape_file: Option<&Path>) -> Option<String> {
    landscape_file.map(|f| normalize(&std::path::absolute(f).unwrap_or_else(|_| f.to_path_buf())).display().to_string())
}

/// `Path.normalize`: `.` dropped, and each name followed by `..` dropped with it.
fn normalize(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir) => {}
                _ => out.push(c),
            },
            _ => out.push(c),
        }
    }
    out.iter().collect()
}

/// `export(cacheDir, outDir, log, conf, world, landscape, landscapeFile)`.
pub fn export(
    cache_dir: &str,
    out_dir: &Path,
    log: &mut dyn FnMut(&str),
    conf: &ServerConf,
    world: &WorldProfile,
    landscape: Rc<LandscapeSource>,
    landscape_file: Option<&Path>,
) -> io::Result<()> {
    std::fs::create_dir_all(out_dir)?;
    remove_if_exists(&out_dir.join("manifest.json"))?;
    // Loose cell files another format left here: nothing reads them, and they are most of a bake's size.
    delete_matching(out_dir, |n| n.starts_with("c_p") && n.ends_with(".bin"))?;
    log(&format!("world: {}", world.name()));
    let mut scenery = Vec::new();
    for p in world.scenery_locs(conf) {
        scenery.extend(scenery_locs::load(&p)?);
    }
    let mut boundaries = Vec::new();
    for p in world.boundary_locs(conf) {
        boundaries.extend(boundary_locs::load(&p)?);
    }
    log(&format!("terrain source: {}", landscape.describe()));
    export_with(cache_dir, out_dir, log, world, stamp(landscape_file), landscape, &scenery, &boundaries)
}

fn export_with(
    cache_dir: &str,
    out_dir: &Path,
    log: &mut dyn FnMut(&str),
    world: &WorldProfile,
    landscape_file: Option<String>,
    landscape: Rc<LandscapeSource>,
    scenery: &[scenery_locs::Loc],
    boundaries: &[boundary_locs::Loc],
) -> io::Result<()> {
    let mut r = WorldRenderer::new(cache_dir, 512, 512);
    let provider = Rc::new(RefCell::new(LandscapeSectorProvider::new(landscape.clone())));
    provider.borrow_mut().strip_boundaries(boundaries);
    r.set_sector_provider(Box::new(Shared(provider.clone())));
    object_lib::register_anim_models(r.defs());
    r.load_models();
    // The Java writes the textures as `tex/t<i>.png`, reads them back for the occluders and the pack, and deletes
    // them: the pixels are the dump's.
    let texture_images = r.dump_textures();
    let textures = texture_images.len() as i32;
    let texture_side = texture_pack::pack(&texture_images, &out_dir.join("tex.png"))?;
    log(&format!("textures: {textures} layers of {texture_side}px in tex.png"));

    r.load_region(51 * 48 + 23, 50 * 48 + 23, 0);
    object_lib::export(&mut r, out_dir, log)?;
    let defs = r.defs().clone();
    door_lib::export(&defs, boundaries, out_dir, log)?;
    npc_atlas::export(&defs, out_dir, log)?;
    item_atlas::export(&defs, out_dir, log)?;
    font_atlas::export(cache_dir, out_dir, log)?;
    player_layers::export(&defs, &out_dir.join("player-layers"), log)?;

    let mut manifest_cells = Vec::new();
    let mut bundles = Vec::new();
    let bundle_dir = out_dir.join("bundle");
    std::fs::create_dir_all(&bundle_dir)?;
    delete_matching(&bundle_dir, |n| {
        n.len() >= 6 && n.starts_with('f') && n.ends_with(".bin") && n[1..n.len() - 4].contains('_')
    })?;
    let mut total_bytes: i64 = 0;
    let mut cells = 0;

    const WIN_MIN: i32 = 24;
    const WIN_MAX: i32 = 72;
    for plane in 0..=3 {
        let mut plane_entries = Vec::new();
        for a in SEC_X_MIN..=SEC_X_MAX + 1 {
            for b in SEC_Y_MIN..=SEC_Y_MAX + 1 {
                if plane != 0 && !occluder_field::has_sectors(&landscape, plane, a, b) {
                    continue;
                }
                // Terrain from a load with every boundary in place; see set_stripping.
                provider.borrow_mut().set_stripping(false);
                r.load_region(a * 48 + 23, b * 48 + 23, plane);

                let load_bot_x0 = (a - 49) * 48;
                let load_bot_z0 = (b - 38) * 48;
                let bot_x0 = load_bot_x0 + WIN_MIN;
                let bot_z0 = load_bot_z0 + WIN_MIN;

                // Placed before the terrain is exported, since placing an object shades the terrain round its
                // footprint, objects just outside the window included.
                for loc in scenery {
                    let y = loc.pos.y;
                    if y / 944 != plane {
                        continue;
                    }
                    let lx = loc.pos.x - load_bot_x0;
                    let lz = (y % 944) - load_bot_z0;
                    if !(0..96).contains(&lx) || !(0..96).contains(&lz) {
                        continue;
                    }
                    r.world().register_object_dir(lx, lz, loc.direction);
                    r.world().add_game_object_update_collision_map(lx, lz, loc.id, false);
                }

                let mut by_kind: Vec<MeshExporter> = (0..KIND_NAMES.len()).map(|_| MeshExporter::new()).collect();
                for (k, ex) in by_kind.iter_mut().enumerate() {
                    if k == 3 {
                        ex.set_origin(WIN_MIN * 128, WIN_MIN * 128);
                    } else {
                        ex.set_window(WIN_MIN * 128, WIN_MIN * 128, WIN_MAX * 128, WIN_MAX * 128);
                    }
                }
                by_kind[0].set_drop_void_fills(true);
                region_exporter::export_terrain(r.world(), &mut by_kind[0]);

                const GRID: i32 = WIN_MAX - WIN_MIN + 1;
                let mut elev_grid = vec![0u8; (GRID * GRID) as usize];
                for i in 0..GRID {
                    for j in 0..GRID {
                        elev_grid[(i * GRID + j) as usize] =
                            (r.elevation((WIN_MIN + i) * 128, (WIN_MIN + j) * 128) / 3) as u8;
                    }
                }

                provider.borrow_mut().set_stripping(true);
                r.load_region(a * 48 + 23, b * 48 + 23, plane);
                region_exporter::export_walls(r.world(), &mut by_kind[1], plane);
                region_exporter::export_roofs(r.world(), &mut by_kind[2], plane);
                if plane == 0 {
                    region_exporter::export_walls(r.world(), &mut by_kind[4], 1);
                    region_exporter::export_roofs(r.world(), &mut by_kind[5], 1);
                    region_exporter::export_walls(r.world(), &mut by_kind[6], 2);
                    region_exporter::export_roofs(r.world(), &mut by_kind[7], 2);
                }

                let mut kinds = Vec::new();
                for (kind, ex) in by_kind.iter().enumerate() {
                    let Some(bin) = encode_cell(
                        ex,
                        plane,
                        kind as i32,
                        (a - 1) * 48 + WIN_MIN,
                        (b - 1) * 48 + WIN_MIN,
                        if kind == 0 { Some(&elev_grid) } else { None },
                        GRID,
                    ) else {
                        continue;
                    };
                    total_bytes += bin.len() as i64;
                    plane_entries.push(Entry { a, b, kind: kind as i32, bytes: bin });
                    kinds.push(Value::str(KIND_NAMES[kind]));
                }
                if !kinds.is_empty() {
                    manifest_cells.push(Value::object(vec![
                        ("a", int(a)),
                        ("b", int(b)),
                        ("plane", int(plane)),
                        ("botX0", int(bot_x0)),
                        ("botZ0", int(bot_z0)),
                        ("kinds", Value::Array(kinds)),
                    ]));
                    cells += 1;
                }
            }
        }
        let parts = mesh_bundles::pack(&plane_entries);
        for (i, part) in parts.iter().enumerate() {
            let file = format!("f{plane}_{i}.bin");
            std::fs::write(bundle_dir.join(&file), &part.gzipped)?;
            bundles.push(Value::object(vec![
                ("plane", int(plane)),
                ("file", Value::str(file)),
                ("bMin", int(part.b_min)),
                ("bMax", int(part.b_max)),
                ("cells", int(part.entries)),
                ("bytes", int(part.gzipped.len() as i32)),
                ("rawBytes", int(part.raw_bytes)),
            ]));
        }
        log(&format!(
            "plane {} done ({} cells so far, {} MB, {} bundles)",
            plane,
            cells,
            total_bytes / 1024 / 1024,
            parts.len()
        ));
    }

    let mut occluders = OccluderField::new(&hidden_area::DRAWN);
    occluders.bake(&mut r, &provider, &landscape, scenery, &texture_images, log);
    occluders.write(out_dir)?;

    bake_json::write(
        &out_dir.join("manifest.json"),
        &Value::object(vec![
            ("version", int(FORMAT_VERSION)),
            ("world", Value::str(world.name())),
            ("landscapeFile", bake_json::text(landscape_file.as_deref())),
            ("wilderness", Value::Bool(!world.has(Feature::PkMode))),
            ("baked", Value::Int(bake_json::now_millis())),
            ("cellTiles", int(48)),
            ("unitsPerTile", int(128)),
            ("textures", int(textures)),
            ("botXTiles", int((SEC_X_MAX - SEC_X_MIN + 1) * 48)),
            ("botZTiles", int((SEC_Y_MAX - SEC_Y_MIN + 1) * 48)),
            ("cells", Value::Array(manifest_cells)),
            ("bundles", Value::Array(bundles)),
        ]),
    )?;
    log(&format!(
        "world mesh export complete: {} cells, {} MB, {} textures -> {}",
        cells,
        total_bytes / 1024 / 1024,
        textures,
        out_dir.display()
    ));
    Ok(())
}

fn remove_if_exists(p: &Path) -> io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

fn delete_matching(dir: &Path, matches: impl Fn(&str) -> bool) -> io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        if e.file_name().to_str().is_some_and(&matches) {
            std::fs::remove_file(e.path())?;
        }
    }
    Ok(())
}

/// `encodeCell`: one kind of a cell's geometry, big-endian; none where it has no triangles and no elevation grid.
fn encode_cell(
    ex: &MeshExporter,
    plane: i32,
    kind: i32,
    origin_tile_x: i32,
    origin_tile_z: i32,
    elev_grid: Option<&Vec<u8>>,
    grid_dim: i32,
) -> Option<Vec<u8>> {
    let groups: Vec<&Group> = ex.groups().filter(|g| !g.positions.is_empty()).collect();
    if groups.is_empty() && elev_grid.is_none() {
        return None;
    }
    let mut out = Vec::with_capacity(1 << 20);
    out.extend_from_slice(&0x52534333u32.to_be_bytes());
    out.extend_from_slice(&4u16.to_be_bytes());
    out.push(plane as u8);
    out.push(kind as u8);
    out.extend_from_slice(&origin_tile_x.to_be_bytes());
    out.extend_from_slice(&origin_tile_z.to_be_bytes());
    out.extend_from_slice(&(groups.len() as u16).to_be_bytes());
    for g in groups {
        write_indexed_group(&mut out, g);
    }
    if kind == 0
        && let Some(grid) = elev_grid
    {
        out.extend_from_slice(&(grid_dim as u16).to_be_bytes());
        out.extend_from_slice(grid);
    }
    Some(out)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Vertex {
    x: i32,
    y: i32,
    z: i32,
    shade: i32,
    r: i32,
    g: i32,
    b: i32,
    u: i32,
    v: i32,
}

/// `writeIndexedGroup`: a group's distinct vertices, in first-seen order, as delta-coded columns, then its indices.
fn write_indexed_group(out: &mut Vec<u8>, g: &Group) {
    let textured = g.texture >= 0;
    let mut index: HashMap<Vertex, i32> = HashMap::new();
    let mut unique: Vec<Vertex> = Vec::new();
    let count = g.positions.len();
    let mut indices = vec![0i32; count];
    for i in 0..count {
        let p = g.positions[i];
        let c = g.bases[i];
        let uv = if textured { Some(g.uvs[i]) } else { None };
        let v = Vertex {
            x: clamp_i16(round_float(p[0])),
            y: clamp_i16(round_float(p[1])),
            z: clamp_i16(round_float(p[2])),
            shade: g.shades[i] & 0xff,
            r: round_float(c[0] * 255f32),
            g: round_float(c[1] * 255f32),
            b: round_float(c[2] * 255f32),
            u: uv.map_or(0, |uv| clamp_i16(round_float(uv[0] * 512f32))),
            v: uv.map_or(0, |uv| clamp_i16(round_float(uv[1] * 512f32))),
        };
        indices[i] = *index.entry(v).or_insert_with(|| {
            unique.push(v);
            unique.len() as i32 - 1
        });
    }
    let n = unique.len();
    assert!(n <= 65536, "a group of {n} vertices is past what 16-bit indices reach");
    out.extend_from_slice(&(g.texture as u16).to_be_bytes());
    out.extend_from_slice(&(n as i32).to_be_bytes());
    out.extend_from_slice(&(count as i32).to_be_bytes());
    write_column(out, &unique.iter().map(|v| v.x).collect::<Vec<_>>());
    write_column(out, &unique.iter().map(|v| v.y).collect::<Vec<_>>());
    write_column(out, &unique.iter().map(|v| v.z).collect::<Vec<_>>());
    for v in &unique {
        out.push(v.shade as u8);
    }
    for v in &unique {
        out.push(v.r as u8);
        out.push(v.g as u8);
        out.push(v.b as u8);
    }
    if textured {
        write_column(out, &unique.iter().map(|v| v.u).collect::<Vec<_>>());
        write_column(out, &unique.iter().map(|v| v.v).collect::<Vec<_>>());
    }
    write_column(out, &indices);
}

/// `writeColumn`: each value's 16-bit difference from the one before, zigzagged, high bytes then low.
fn write_column(out: &mut Vec<u8>, values: &[i32]) {
    let mut zz = Vec::with_capacity(values.len());
    let mut prev = 0;
    for &v in values {
        let d = i32::from((v - prev) as i16);
        zz.push(((d << 1) ^ (d >> 15)) & 0xffff);
        prev = v;
    }
    for &z in &zz {
        out.push((z >> 8) as u8);
    }
    for &z in &zz {
        out.push(z as u8);
    }
}
