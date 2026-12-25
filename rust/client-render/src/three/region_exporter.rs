//! `orsc.graphics.three.RegionExporter`: a loaded region's chunk models (terrain, walls, roofs, the grids the scene
//! draws) and placed models fed into a [`MeshExporter`].

use crate::three::mesh_exporter::MeshExporter;
use crate::three::rs_model::RsModel;
use crate::three::world::World;

/// `exportTerrain`: the terrain chunks.
pub fn export_terrain(world: &World, ex: &mut MeshExporter) {
    for c in world.landscape_chunks().iter().flatten() {
        ex.export(&c.borrow());
    }
}

/// `exportWalls`: one plane's wall chunks.
pub fn export_walls(world: &World, ex: &mut MeshExporter, plane: i32) {
    for c in world.wall_chunks(plane).iter().flatten() {
        ex.export(&c.borrow());
    }
}

/// `exportRoofs`: one plane's roof chunks.
pub fn export_roofs(world: &World, ex: &mut MeshExporter, plane: i32) {
    for c in world.roof_chunks(plane).iter().flatten() {
        ex.export(&c.borrow());
    }
}

/// `exportAnchorLocal`: a placed model in its own anchor's coordinates (its translation taken off, the ground at 0),
/// far-flung faces left out.
pub fn export_anchor_local(m: &RsModel, ex: &mut MeshExporter) {
    let t = m.translate_for_export();
    ex.set_origin3(t[0], t[1], t[2]);
    ex.set_anchor_filter(t[0], t[1], t[2]);
    ex.export(m);
}

/// `exportPlaced`: a placed model where it stands in the load, far-flung faces left out.
pub fn export_placed(m: &RsModel, ex: &mut MeshExporter) {
    let t = m.translate_for_export();
    ex.set_anchor_filter(t[0], t[1], t[2]);
    ex.export(m);
}
