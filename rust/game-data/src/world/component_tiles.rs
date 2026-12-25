//! `ComponentTiles`: one floor's walking components as the pages read them (`api/map/floor/<n>.components.bin`).

use super::collision_map::{CollisionMap, FLOOR_HEIGHT, WIDTH};

/// Little-endian: width, height, the map's component count (i32 each), then each tile's component id (u16), row by
/// row.
pub fn encode(map: &CollisionMap, floor: i32) -> Vec<u8> {
    let width = WIDTH;
    let height = FLOOR_HEIGHT;
    let mut buf = Vec::with_capacity((12 + width * height * 2) as usize);
    buf.extend_from_slice(&width.to_le_bytes());
    buf.extend_from_slice(&height.to_le_bytes());
    buf.extend_from_slice(&map.component_count().to_le_bytes());
    let base = floor * FLOOR_HEIGHT;
    for z in 0..height {
        for x in 0..width {
            buf.extend_from_slice(&(map.component_id(x, base + z) as u16).to_le_bytes());
        }
    }
    buf
}
