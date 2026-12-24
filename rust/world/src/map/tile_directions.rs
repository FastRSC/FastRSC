//! The direction each tile of a Jagex landscape turns the scenery standing on it, the plane the server reads through
//! and never keeps (`LandscapeLoader.skipRuns`): an authentic client draws a scenery it is sent with its tile's
//! direction (rsc-c packet-handler.c:607-652, world.c:372-374 and 626-636), where the custom client is sent one. Only
//! the map link's page reads it, to draw an authentic client's view (docs/2026-11-24-world-map.md §7.5).
//! A deliberate deviation (design §2, D-map-link).
//!
//! Each plane's tile `(x, y)` is its sector's, `m<plane><(x + 2304) / 48><(y + 1776) / 48>`, as the client loads it:
//! no plane's rows spill into the next, as the server's loader lets them. The members' archive's sector stands for
//! the free one's when it has one.

use std::path::Path;

use super::jag_archive::{JagArchive, Reader};
use super::world_area;
use crate::error::WorldError;

const SIZE: usize = world_area::TILES_PER_REGION as usize;

/// `tiles`: the tiles whose direction is not 0, ascending by [`TileDirections::key`]
///
/// `directions`: each tile's direction, 1 to 7
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TileDirections {
    pub tiles: Vec<i32>,
    pub directions: Vec<i8>,
}

impl TileDirections {
    /// A tile's key: `x * 4096 + y`, `y` the plane's rows added.
    pub fn key(x: i32, y: i32) -> i32 {
        x * 4096 + y
    }

    /// The directions of the landscape a world of map data `based_map_data` loads under `server_dir`, the members'
    /// sectors over the free ones' when `members`; none for a world of no Jagex archive (an `.orsc` landscape holds
    /// no directions).
    pub fn load(server_dir: &Path, based_map_data: i32, members: bool) -> Result<TileDirections, WorldError> {
        let maps = server_dir.join("conf/server/data/maps");
        let bzip2 = based_map_data >= 28;
        let jag = JagArchive::open(
            &maps.join(if based_map_data == 100 {
                "content4_ffffffffaaca2b0d".to_string()
            } else {
                format!("maps{based_map_data}.jag")
            }),
            bzip2,
        )?;
        let mut mem = if members {
            JagArchive::open(
                &maps.join(if based_map_data == 100 {
                    "content5_6a1d6b00".to_string()
                } else {
                    format!("maps{based_map_data}.mem")
                }),
                bzip2,
            )?
        } else {
            None
        };
        let Some(mut jag) = jag else { return Ok(TileDirections::default()) };
        let alt = (28..=62).contains(&based_map_data);
        let mut found: Vec<(i32, i8)> = Vec::new();
        for plane in 0..4 {
            let mut sx = 0;
            while sx <= world_area::WIDTH - world_area::REGION_SIZE {
                let mut sy = 0;
                while sy < world_area::PLANE_HEIGHT {
                    let d = sector(
                        &mut jag,
                        mem.as_mut(),
                        plane,
                        (sx + 2304) / world_area::REGION_SIZE,
                        (sy + 1776) / world_area::REGION_SIZE,
                        alt,
                    )?;
                    if let Some(d) = d {
                        for x in 0..world_area::REGION_SIZE {
                            let mut y = 0;
                            while y < world_area::REGION_SIZE && sy + y < world_area::PLANE_HEIGHT {
                                let v = d[(x * world_area::REGION_SIZE + y) as usize];
                                if v != 0 {
                                    found.push((
                                        TileDirections::key(sx + x, plane * world_area::PLANE_HEIGHT + sy + y),
                                        v,
                                    ));
                                }
                                y += 1;
                            }
                        }
                    }
                    sy += world_area::REGION_SIZE;
                }
                sx += world_area::REGION_SIZE;
            }
        }
        // Stable, as the sort of the tiles' order is.
        found.sort_by_key(|&(key, _)| key);
        Ok(TileDirections {
            tiles: found.iter().map(|&(key, _)| key).collect(),
            directions: found.iter().map(|&(_, v)| v).collect(),
        })
    }

    /// The direction of tile `(x, y)`: 0 for one the landscape turns no way.
    pub fn at(&self, x: i32, y: i32) -> i32 {
        self.tiles.binary_search(&TileDirections::key(x, y)).map_or(0, |i| self.directions[i] as i32)
    }
}

/// A sector's directions, x * 48 + y; `None` for a sector neither archive has.
fn sector(
    jag: &mut JagArchive,
    mem: Option<&mut JagArchive>,
    plane: i32,
    section_x: i32,
    section_y: i32,
    alt: bool,
) -> Result<Option<Vec<i8>>, WorldError> {
    let name = format!("m{plane}{}{}{}{}", section_x / 10, section_x % 10, section_y / 10, section_y % 10);
    let (mut dat, mut jm) = match mem {
        Some(mem) => (mem.unpack(&format!("{name}.dat"))?, mem.unpack(&format!("{name}.jm"))?),
        None => (None, None),
    };
    if dat.is_none() {
        dat = jag.unpack(&format!("{name}.dat"))?;
    }
    if jm.is_none() {
        jm = jag.unpack(&format!("{name}.jm"))?;
    }
    if jm.is_none() && dat.is_none() {
        return Ok(None);
    }
    let mut out = vec![0i8; SIZE];
    if let Some(dat) = dat.as_mut() {
        // The walls' four planes (run-length in the older format), the roofs, the decorations, then the directions.
        for _ in 0..4 {
            if alt {
                runs(dat, None)?;
            } else {
                for _ in 0..SIZE {
                    dat.read_byte()?;
                }
            }
        }
        runs(dat, None)?;
        runs(dat, None)?;
        runs(dat, Some(&mut out))?;
    }
    if let Some(jm) = jm.as_mut() {
        for _ in 0..8 * SIZE {
            jm.read_byte()?;
        }
        for direction in out.iter_mut() {
            *direction = jm.read_byte()?;
        }
    }
    Ok(Some(out))
}

/// A run-length plane: a byte below 128 a tile's, else that less 128 tiles of the plane's default; into `out`.
fn runs(input: &mut Reader, mut out: Option<&mut Vec<i8>>) -> Result<(), WorldError> {
    let mut i = 0;
    while i < SIZE {
        let v = input.read_unsigned_byte()?;
        if v < 128 {
            if let Some(out) = out.as_deref_mut() {
                out[i] = v as i8;
            }
            i += 1;
        } else {
            i += (v - 128) as usize;
        }
    }
    Ok(())
}
