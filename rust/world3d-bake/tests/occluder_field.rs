//! The occluder field over a patch of the wilderness: the ground where nothing stands, and a tree's crown, clear of the
//! ground and topped where its model is, where one does, each where the 3D world draws it.

use std::cell::RefCell;
use std::rc::Rc;

use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_client_render::three::mesh_exporter::MeshExporter;
use fastrsc_client_render::three::region_exporter;
use fastrsc_game_data::defs::scenery_locs::{self, Loc};
use fastrsc_game_data::geometry::hidden_area::Tiles;
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_java::number::round;
use fastrsc_world3d_bake::landscape_sector_provider::{LandscapeSectorProvider, Shared};
use fastrsc_world3d_bake::occluder_field::OccluderField;

/// A patch of the wilderness's open ground and trees, floor-local rows.
const PATCH: Tiles = Tiles { x0: 200, x1: 224, z0: 300, z1: 324 };

struct Fixture {
    renderer: WorldRenderer,
    scenery: Vec<Loc>,
    field: OccluderField,
}

/// One bake for both checks, as the Java's `@BeforeAll` shares it: the renderer is not shared across test threads.
#[test]
fn the_field_over_the_patch() {
    let cache = ServerConf::client_cache().expect("the client cache");
    let conf = ServerConf::resolve().expect("the server conf");
    let world = WorldProfile::authentic();
    let mut scenery = Vec::new();
    for p in world.scenery_locs(&conf) {
        scenery.extend(scenery_locs::load(&p).expect("the scenery"));
    }
    let landscape = Rc::new(LandscapeSource::resolve(&conf, world).expect("the landscape"));
    let mut renderer = WorldRenderer::new(&cache.display().to_string(), 512, 512);
    let provider = Rc::new(RefCell::new(LandscapeSectorProvider::new(landscape.clone())));
    renderer.set_sector_provider(Box::new(Shared(provider.clone())));
    renderer.load_models();
    let textures = renderer.dump_textures();
    let mut field = OccluderField::new(&PATCH);
    field.bake(&mut renderer, &provider, &landscape, &scenery, &textures, &mut |_| {});
    let mut f = Fixture { renderer, scenery, field };
    open_ground_is_the_grounds_height(&mut f);
    a_tree_stands_to_its_models_top(&mut f);
}

fn open_ground_is_the_grounds_height(f: &mut Fixture) {
    let mut open = Vec::new();
    let mut x = PATCH.x0;
    while x <= PATCH.x1 && open.len() < 3 {
        let mut z = PATCH.z0;
        while z <= PATCH.z1 && open.len() < 3 {
            if nearest(f, x, z, None) > 2 {
                open.push([x, z]);
            }
            z += 1;
        }
        x += 1;
    }
    assert_eq!(3, open.len(), "open tiles in the patch");
    for t in open {
        let ground = ground_at(f, t[0], t[1]);
        let texel = f.field.at_tile(0, t[0], t[1]);
        assert!((ground - texel[0]).abs() <= 1, "the ground at {},{}", t[0], t[1]);
        assert!((ground - texel[2]).abs() <= 1, "nothing over the ground at {},{}", t[0], t[1]);
    }
}

fn a_tree_stands_to_its_models_top(f: &mut Fixture) {
    let mut checked = 0;
    for i in 0..f.scenery.len() {
        let loc = f.scenery[i];
        let x = loc.pos.x;
        let z = loc.pos.y;
        if checked == 3 || z >= 944 || !PATCH.covers(x, z) || !is_tree(f, loc.id) || nearest(f, x, z, Some(i)) < 4 {
            continue;
        }
        let top = top_of(f, &loc);
        assert!(top > ground_at(f, x, z) + 64, "tree {} at {x},{z} stands over the ground", loc.id);
        let mut highest = 0;
        for dx in -2..=2 {
            for dz in -2..=2 {
                highest = highest.max(f.field.highest_on_tile(0, x + dx, z + dz));
            }
        }
        // Its top, but where a see-through texture leaves out the very top.
        let ground = ground_at(f, x, z);
        assert!(
            highest <= top + 1 && f64::from(highest) >= f64::from(ground) + 0.75 * f64::from(top - ground),
            "the field round tree {} at {x},{z}: {highest}, its top {top}",
            loc.id
        );
        // Its crown stands clear of the ground somewhere round its trunk, so a low sheet passes under it.
        let mut crown = false;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let texel = f.field.at_tile(0, x + dx, z + dz);
                crown |= texel[1] > texel[0] + 32;
            }
        }
        assert!(crown, "a crown over the ground round tree {} at {x},{z}", loc.id);
        // Its top is over it, not tiles off.
        assert!(f.field.highest_on_tile(0, x, z) > ground_at(f, x, z) + 64, "over the tree's own tile");
        checked += 1;
    }
    assert_eq!(3, checked, "isolated trees in the patch");
}

fn is_tree(f: &Fixture, id: i32) -> bool {
    f.renderer.defs().object_def(id).name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("Tree"))
}

/// Tiles to the nearest scenery from tile `x, z`, Chebyshev, but the loc at `except`.
fn nearest(f: &Fixture, x: i32, z: i32, except: Option<usize>) -> i32 {
    let mut best = i32::MAX;
    for (i, loc) in f.scenery.iter().enumerate() {
        if Some(i) == except || loc.pos.y >= 944 {
            continue;
        }
        best = best.min((loc.pos.x - x).abs().max((loc.pos.y - z).abs()));
    }
    best
}

/// The load whose window holds tile `x, z`: its first tile.
fn load(f: &mut Fixture, x: i32, z: i32) -> [i32; 2] {
    let a = (x - 24).div_euclid(48) + 49;
    let b = (z - 24).div_euclid(48) + 38;
    f.renderer.load_region(a * 48 + 23, b * 48 + 23, 0);
    [(a - 49) * 48, (b - 38) * 48]
}

/// The ground's height at tile `x, z`'s centre, engine units up.
fn ground_at(f: &mut Fixture, x: i32, z: i32) -> i32 {
    let at = load(f, x, z);
    f.renderer.elevation((x - at[0]) * 128 + 64, (z - at[1]) * 128 + 64)
}

/// The highest point of `loc`'s model as the engine places it, engine units up.
fn top_of(f: &mut Fixture, loc: &Loc) -> i32 {
    let at = load(f, loc.pos.x, loc.pos.y);
    let m =
        f.renderer.place_object_client(loc.id, loc.pos.x - at[0], loc.pos.y - at[1], loc.direction).expect("a model");
    let mut ex = MeshExporter::new();
    region_exporter::export_placed(&m.borrow(), &mut ex);
    f.renderer.remove_model(&m);
    let mut top = f64::NEG_INFINITY;
    for g in ex.groups() {
        for p in &g.positions {
            top = top.max(f64::from(-p[1]));
        }
    }
    round(top) as i32
}
