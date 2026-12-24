//! `WorldLoader.loadWorld` (`io/WorldLoader.java:452-556`): the map files of a data root into a [`TileStore`], sector
//! by sector, then the regions collapsed.
//!
//! The sectors are written as upstream writes them, into the one coordinate space, and three of its oddities follow
//! from that:
//!
//! - A plane is 944 rows but its sectors are loaded in twenty rows of 48, 960 rows in all
//!   (`WorldLoader.java:526-535`). Each plane's last sector row writes 16 rows into the next plane, which that
//!   plane's first sectors then overwrite; where the next plane has no sector, the spill stays, and the wall bits it
//!   sets on its neighbours stay too.
//! - A wall sets bits on the tile north or west of it, in whichever sector that tile is, and the bits survive unless
//!   a later sector rewrites that tile.
//! - Only regions 0 to 19 across and 0 to 79 down are checked for collapse (`WorldLoader.java:546-553`), so the
//!   column from x 960 and the rows from y 3840 never collapse.

use std::path::{Path, PathBuf};

use super::jag_archive::{JagArchive, Reader};
use super::tile_store::{self, TileStore};
use super::world_area;
use crate::config::ServerConfig;
use crate::defs::{BoundaryDef, Definitions, TileDef};
use crate::error::WorldError;
use crate::io::zip::ZipFile;

/// `WorldLoader.ALLOWED_WALL_ID_TYPES`: wall ids a projectile passes.
const ALLOWED_WALL_ID_TYPES: [i32; 8] = [5, 6, 14, 42, 63, 128, 229, 230];
const SIZE: usize = world_area::TILES_PER_REGION as usize;

pub(crate) struct LandscapeLoader<'a> {
    server_dir: PathBuf,
    config: &'a ServerConfig,
    defs: &'a Definitions,
    tiles: &'a mut TileStore,
    jag: Option<JagArchive>,
    mem: Option<JagArchive>,
    land_jag: Option<JagArchive>,
    land_mem: Option<JagArchive>,
    tile_archive: Option<ZipFile>,
    /// The sector the archive's tiles are read into: one, every sector read in turn.
    archived: Sector,
}

/// One sector's tiles, indexed `x * 48 + y`, as `io/Tile.java` holds them.
struct Sector {
    elevation: Vec<i8>,
    overlay: Vec<i8>,
    horizontal_wall: Vec<i8>,
    vertical_wall: Vec<i8>,
    diagonal_wall: Vec<i16>,
}

impl Sector {
    fn new() -> Sector {
        Sector {
            elevation: vec![0; SIZE],
            overlay: vec![0; SIZE],
            horizontal_wall: vec![0; SIZE],
            vertical_wall: vec![0; SIZE],
            diagonal_wall: vec![0; SIZE],
        }
    }
}

fn projectile_clip_allowed(wall_id: i32) -> bool {
    ALLOWED_WALL_ID_TYPES.contains(&wall_id)
}

/// A store to an array's index past its end.
fn out_of_bounds(index: usize) -> WorldError {
    WorldError::array_index_out_of_bounds(format!("Index {index} out of bounds for length {SIZE}"))
}

fn slot<T>(array: &mut [T], index: usize) -> Result<&mut T, WorldError> {
    array.get_mut(index).ok_or_else(|| out_of_bounds(index))
}

impl LandscapeLoader<'_> {
    /// The landscape under `server_dir` (upstream's working directory) into `tiles`.
    pub(crate) fn load(
        server_dir: &Path,
        config: &ServerConfig,
        defs: &Definitions,
        tiles: &mut TileStore,
    ) -> Result<(), WorldError> {
        let mut l = LandscapeLoader {
            server_dir: server_dir.to_path_buf(),
            config,
            defs,
            tiles,
            jag: None,
            mem: None,
            land_jag: None,
            land_mem: None,
            tile_archive: None,
            archived: Sector::new(),
        };
        l.load_world()
    }

    fn load_world(&mut self) -> Result<(), WorldError> {
        let based_map_data = self.config.game.based_map_data;
        if !self.config.custom.want_custom_landscape {
            let use_bzip2 = based_map_data >= 28;
            let maps = self.server_dir.join("conf/server/data/maps");
            let (f_jag, f_mem, f_land_jag, f_land_mem) = if based_map_data == 100 {
                (
                    maps.join("content4_ffffffffaaca2b0d"),
                    maps.join("content5_6a1d6b00"),
                    maps.join("content6_ffffffffe997514b"),
                    maps.join("content7_3fc5d9e3"),
                )
            } else {
                (
                    maps.join(format!("maps{based_map_data}.jag")),
                    maps.join(format!("maps{based_map_data}.mem")),
                    maps.join(format!("land{based_map_data}.jag")),
                    maps.join(format!("land{based_map_data}.mem")),
                )
            };
            let open = |f: &Path| if f.exists() { JagArchive::open(f, use_bzip2) } else { Ok(None) };
            self.jag = open(&f_jag)?;
            self.mem = open(&f_mem)?;
            self.land_jag = open(&f_land_jag)?;
            self.land_mem = open(&f_land_mem)?;
        }
        if self.jag.is_none() && self.mem.is_none() {
            let archive = if self.config.game.member_world {
                if self.config.custom.want_custom_landscape {
                    "Custom_Landscape.orsc"
                } else {
                    "Authentic_Landscape.orsc"
                }
            } else {
                "F2PLandscape.orsc"
            };
            let file = self.server_dir.join("conf/server/data").join(archive);
            let bytes = std::fs::read(&file).map_err(|e| WorldError::file(&file, &e))?;
            self.tile_archive = Some(ZipFile::open(bytes)?);
        }

        for lvl in 0..4 {
            let wild_x = 2304;
            let wild_y = 1776 - lvl * 944;
            let mut sx = 0;
            while sx <= world_area::WIDTH - world_area::REGION_SIZE {
                let mut sy = 0;
                while sy < 944 {
                    let x = (sx + wild_x) / world_area::REGION_SIZE;
                    let y = (sy + lvl * 944 + wild_y) / world_area::REGION_SIZE;
                    self.load_section(x, y, lvl, sx, sy + 944 * lvl)?;
                    sy += world_area::REGION_SIZE;
                }
                sx += world_area::REGION_SIZE;
            }
        }

        for lvl in 0..4 {
            for sx in 0..20 {
                for sy in 0..20 {
                    let r = self.tiles.region(
                        sx * world_area::REGION_SIZE,
                        sy * world_area::REGION_SIZE + world_area::REGION_SIZE * 20 * lvl,
                    );
                    self.tiles.check_region_values(r);
                }
            }
        }
        Ok(())
    }

    /// `WorldLoader.loadSection` (`WorldLoader.java:337-450`).
    fn load_section(
        &mut self,
        section_x: i32,
        section_y: i32,
        height: i32,
        big_x: i32,
        big_y: i32,
    ) -> Result<bool, WorldError> {
        let mut jag_sector = None;
        let s: &mut Sector =
            if self.jag.is_some() || self.mem.is_some() || self.land_jag.is_some() || self.land_mem.is_some() {
                let based_map_data = self.config.game.based_map_data;
                match self.load_jag_sector(section_x, section_y, height, (28..=62).contains(&based_map_data))? {
                    Some(sector) => jag_sector.insert(sector),
                    None => return Ok(false),
                }
            } else {
                let name = format!("h{height}x{section_x}y{section_y}");
                let archive = self.tile_archive.as_ref().expect("an archive when there is no Jagex one");
                if !archive.has_entry(&name) {
                    return Ok(false);
                }
                Self::unpack(archive, &name, &mut self.archived)?;
                &mut self.archived
            };
        let tiles = &mut *self.tiles;
        let defs = self.defs;

        for y in 0..world_area::REGION_SIZE {
            for x in 0..world_area::REGION_SIZE {
                let bx = big_x + x;
                let by = big_y + y;
                if !world_area::within_world(bx, by) {
                    continue;
                }
                let index = (x * world_area::REGION_SIZE + y) as usize;
                let tile = tiles.cell(bx, by) as usize;
                tiles.overlay[tile] = s.overlay[index];
                tiles.diagonal_wall[tile] = s.diagonal_wall[index];
                tiles.horizontal_wall[tile] = s.horizontal_wall[index];
                tiles.vertical_wall[tile] = s.vertical_wall[index];
                tiles.elevation[tile] = s.elevation[index];
                tiles.mask[tile] = 0;

                // The tile keeps overlay 250; only the sector's copy, which the checks below read, becomes 2
                // (WorldLoader.java:380-382).
                if (s.overlay[index] as i32 & 0xff) == 250 {
                    s.overlay[index] = 2;
                }
                let ground_overlay = s.overlay[index];
                if ground_overlay > 0 && tile_def(defs, ground_overlay as i32 - 1)?.object_type != 0 {
                    tiles.or_mask(tile, 0x40);
                }

                let vertical_wall = s.vertical_wall[index] as i32 & 0xFF;
                if vertical_wall > 0
                    && door(defs, vertical_wall - 1)?.unknown == 0
                    && door(defs, vertical_wall - 1)?.door_type != 0
                {
                    let here = tiles.cell_or_throw(bx, by)?;
                    tiles.or_mask(here, 1);
                    let south = tiles.cell_or_throw(bx, by - 1)?;
                    tiles.or_mask(south, 4);
                    if projectile_clip_allowed(vertical_wall) {
                        projectile(tiles, tile);
                        projectile(tiles, south);
                    }
                }

                let horizontal_wall = s.horizontal_wall[index] as i32 & 0xFF;
                if horizontal_wall > 0
                    && door(defs, horizontal_wall - 1)?.unknown == 0
                    && door(defs, horizontal_wall - 1)?.door_type != 0
                {
                    tiles.or_mask(tile, 2);
                    let west = tiles.cell_or_throw(bx - 1, by)?;
                    tiles.or_mask(west, 8);
                    if projectile_clip_allowed(horizontal_wall) {
                        projectile(tiles, tile);
                        projectile(tiles, west);
                    }
                }

                // Signed: a diagonal id of 48000 and up (a .loc file's) wraps negative and is ignored. The projectile
                // check reads the low byte of the raw value, not the wall id.
                let diagonal_walls = s.diagonal_wall[index] as i32;
                if diagonal_walls > 0
                    && diagonal_walls < 12000
                    && door(defs, diagonal_walls - 1)?.unknown == 0
                    && door(defs, diagonal_walls - 1)?.door_type != 0
                {
                    tiles.or_mask(tile, 0x20);
                    if projectile_clip_allowed(diagonal_walls & 0xFF) {
                        projectile(tiles, tile);
                    }
                }
                if diagonal_walls > 12000
                    && diagonal_walls < 24000
                    && door(defs, diagonal_walls - 12001)?.unknown == 0
                    && door(defs, diagonal_walls - 12001)?.door_type != 0
                {
                    tiles.or_mask(tile, 0x10);
                    if projectile_clip_allowed(diagonal_walls & 0xFF) {
                        projectile(tiles, tile);
                    }
                }

                if tiles.overlay[tile] == 2 || tiles.overlay[tile] == 11 {
                    projectile(tiles, tile);
                }
            }
        }
        Ok(true)
    }

    /// `Sector.unpack`: ten bytes a tile (`io/Tile.java:42-56`), the bytes past them unread.
    fn unpack(archive: &ZipFile, name: &str, s: &mut Sector) -> Result<(), WorldError> {
        let raw = archive.read(name, 10 * SIZE)?.expect("an entry the archive was asked for");
        if raw.len() < 10 * SIZE {
            // Upstream logs the IOException and then dereferences the missing sector (WorldLoader.java:356-370).
            return Err(WorldError::io(format!("sector {name} too short: {}", raw.len())));
        }
        for i in 0..SIZE {
            let at = i * 10;
            s.elevation[i] = raw[at] as i8;
            s.overlay[i] = raw[at + 2] as i8;
            s.horizontal_wall[i] = raw[at + 4] as i8;
            s.vertical_wall[i] = raw[at + 5] as i8;
            // The low half of a big-endian int.
            s.diagonal_wall[i] = ((raw[at + 8] as i32) << 8 | raw[at + 9] as i32) as i16;
        }
        Ok(())
    }

    /// `WorldLoader.loadJAGSector` (`WorldLoader.java:50-335`).
    fn load_jag_sector(
        &mut self,
        section_x: i32,
        section_y: i32,
        height: i32,
        alt_format: bool,
    ) -> Result<Option<Sector>, WorldError> {
        let map_name = format!("m{height}{}{}{}{}", section_x / 10, section_x % 10, section_y / 10, section_y % 10);
        let mut terrain_height = vec![0i8; SIZE];
        let mut walls_east_west = vec![0i8; SIZE];
        let mut walls_north_south = vec![0i8; SIZE];
        let mut walls_diagonal = vec![0i32; SIZE];
        let mut tile_decoration = vec![0i8; SIZE];
        let mut last_val = 0i32;

        let member_world = self.config.game.member_world;
        let Some(jag) = self.jag.as_mut() else {
            // Upstream reads the maps archive unchecked (WorldLoader.java:65), whichever archive made it come here.
            return Err(WorldError::illegal_state(format!(
                "no maps archive for map data {}",
                self.config.game.based_map_data
            )));
        };
        let mut jm_file = jag.unpack(&format!("{map_name}.jm"))?;
        let mut dat_file = jag.unpack(&format!("{map_name}.dat"))?;
        let mut hei_file = match self.land_jag.as_mut() {
            Some(land_jag) => land_jag.unpack(&format!("{map_name}.hei"))?,
            None => None,
        };
        let mut loc_file = jag.unpack(&format!("{map_name}.loc"))?;
        if let Some(mem) = self.mem.as_mut().filter(|_| member_world) {
            let member_jm = mem.unpack(&format!("{map_name}.jm"))?;
            let member_dat = mem.unpack(&format!("{map_name}.dat"))?;
            let member_hei = match self.land_mem.as_mut() {
                Some(land_mem) => land_mem.unpack(&format!("{map_name}.hei"))?,
                None => None,
            };
            if member_dat.is_some() {
                dat_file = member_dat;
            }
            if member_jm.is_some() {
                jm_file = member_jm;
            }
            if member_hei.is_some() {
                hei_file = member_hei;
            }
        }
        if jm_file.is_none() && dat_file.is_none() {
            return Ok(None);
        }

        if let Some(dat_file) = dat_file.as_mut() {
            if alt_format {
                let mut i = 0;
                while i < SIZE {
                    let val = dat_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut walls_east_west, i)? = val as i8;
                        i += 1;
                    } else {
                        for _ in 0..val - 128 {
                            *slot(&mut walls_east_west, i)? = 0;
                            i += 1;
                        }
                    }
                }
                let mut i = 0;
                while i < SIZE {
                    let val = dat_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut walls_north_south, i)? = val as i8;
                        i += 1;
                    } else {
                        for _ in 0..val - 128 {
                            *slot(&mut walls_north_south, i)? = 0;
                            i += 1;
                        }
                    }
                }
                let mut i = 0;
                while i < SIZE {
                    let val = dat_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut walls_diagonal, i)? = val;
                        i += 1;
                    } else {
                        for _ in 0..val - 128 {
                            *slot(&mut walls_diagonal, i)? = 0;
                            i += 1;
                        }
                    }
                }
                let mut i = 0;
                while i < SIZE {
                    let val = dat_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut walls_diagonal, i)? = val + 12000;
                        i += 1;
                    } else {
                        i += (val - 128) as usize;
                    }
                }
                skip_runs(dat_file)?;
                let mut i = 0;
                while i < SIZE {
                    let val = dat_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut tile_decoration, i)? = val as i8;
                        i += 1;
                    } else {
                        for _ in 0..val - 128 {
                            *slot(&mut tile_decoration, i)? = 0;
                            i += 1;
                        }
                    }
                }
                skip_runs(dat_file)?;
            } else {
                for wall in walls_east_west.iter_mut() {
                    *wall = dat_file.read_byte()?;
                }
                for wall in walls_north_south.iter_mut() {
                    *wall = dat_file.read_byte()?;
                }
                for wall in walls_diagonal.iter_mut() {
                    *wall = dat_file.read_unsigned_byte()?;
                }
                for wall in walls_diagonal.iter_mut() {
                    let val = dat_file.read_unsigned_byte()?;
                    if val > 0 {
                        *wall = val + 12000;
                    }
                }
                skip_runs(dat_file)?;
                last_val = 0;
                let mut tile = 0;
                while tile < SIZE {
                    let val = dat_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut tile_decoration, tile)? = val as i8;
                        tile += 1;
                        last_val = val;
                    } else {
                        for _ in 0..val - 128 {
                            *slot(&mut tile_decoration, tile)? = last_val as i8;
                            tile += 1;
                        }
                    }
                }
                skip_runs(dat_file)?;
            }
        } else {
            for decoration in tile_decoration.iter_mut() {
                *decoration = 0;
                if height == 0 {
                    *decoration = -6;
                }
                if height == 3 {
                    *decoration = 8;
                }
            }
            if let Some(loc_file) = loc_file.as_mut() {
                let mut tile = 0;
                while tile < SIZE {
                    let val = loc_file.read_unsigned_byte()?;
                    if val < 128 {
                        *slot(&mut walls_diagonal, tile)? = val + 48000;
                        tile += 1;
                    } else {
                        tile += (val - 128) as usize;
                    }
                }
            }
        }

        if let Some(hei_file) = hei_file.as_mut() {
            let mut tile = 0;
            while tile < SIZE {
                let val = hei_file.read_unsigned_byte()?;
                if val < 128 {
                    *slot(&mut terrain_height, tile)? = val as i8;
                    tile += 1;
                    last_val = val;
                }
                if val >= 128 {
                    for _ in 0..val - 128 {
                        *slot(&mut terrain_height, tile)? = last_val as i8;
                        tile += 1;
                    }
                }
            }
            last_val = 64;
            for tile_y in 0..48 {
                for tile_x in 0..48 {
                    last_val = (terrain_height[tile_x * 48 + tile_y] as i32 + last_val) & 0x7f;
                    terrain_height[tile_x * 48 + tile_y] = (last_val * 2) as i8;
                }
            }
            // The colour runs that follow only feed groundTexture, which upstream never keeps; they are still read so
            // a malformed file fails where upstream's does.
            last_val = 0;
            let mut terrain_colour = vec![0i8; SIZE];
            let mut tile = 0;
            while tile < SIZE {
                let val = hei_file.read_unsigned_byte()?;
                if val < 128 {
                    *slot(&mut terrain_colour, tile)? = val as i8;
                    tile += 1;
                    last_val = val;
                }
                if val >= 128 {
                    for _ in 0..val - 128 {
                        *slot(&mut terrain_colour, tile)? = last_val as i8;
                        tile += 1;
                    }
                }
            }
        }

        if let Some(jm_file) = jm_file.as_mut() {
            let mut val = 0i32;
            for height in terrain_height.iter_mut() {
                val = val.wrapping_add(jm_file.read_unsigned_byte()?);
                *height = val as i8;
            }
            for _ in 0..SIZE {
                jm_file.read_unsigned_byte()?;
            }
            for wall in walls_east_west.iter_mut() {
                *wall = jm_file.read_byte()?;
            }
            for wall in walls_north_south.iter_mut() {
                *wall = jm_file.read_byte()?;
            }
            for wall in walls_diagonal.iter_mut() {
                let high = jm_file.read_unsigned_byte()?;
                *wall = high * 256 + jm_file.read_unsigned_byte()?;
            }
            for _ in 0..SIZE {
                jm_file.read_byte()?;
            }
            for decoration in tile_decoration.iter_mut() {
                *decoration = jm_file.read_byte()?;
            }
            for _ in 0..SIZE {
                jm_file.read_byte()?;
            }
        }

        let mut s = Sector::new();
        for i in 0..SIZE {
            s.elevation[i] = terrain_height[i];
            s.diagonal_wall[i] = walls_diagonal[i] as i16;
            s.vertical_wall[i] = walls_north_south[i];
            s.horizontal_wall[i] = walls_east_west[i];
            s.overlay[i] = tile_decoration[i];
        }
        Ok(Some(s))
    }
}

fn projectile(tiles: &mut TileStore, cell: usize) {
    tiles.set_flag(cell, tile_store::PROJECTILE_ALLOWED, true);
    tiles.set_flag(cell, tile_store::ORIGINAL_PROJECTILE_ALLOWED, true);
}

/// Upstream dereferences a missing definition here, which fails the world's load.
fn tile_def(defs: &Definitions, id: i32) -> Result<&TileDef, WorldError> {
    defs.tile(id).ok_or_else(|| WorldError::illegal_state(format!("no tile definition {id}")))
}

fn door(defs: &Definitions, id: i32) -> Result<&BoundaryDef, WorldError> {
    defs.boundary(id).ok_or_else(|| WorldError::illegal_state(format!("no boundary definition {id}")))
}

/// A run-length block upstream decodes into a field it never keeps (the roof, or the tile direction): read through,
/// with the same bounds failure as upstream's fill would have.
fn skip_runs(input: &mut Reader) -> Result<(), WorldError> {
    let mut i = 0;
    while i < SIZE {
        let val = input.read_unsigned_byte()?;
        if val < 128 {
            i += 1;
        } else {
            if i + (val - 128) as usize > SIZE {
                return Err(WorldError::array_index_out_of_bounds(SIZE.to_string()));
            }
            i += (val - 128) as usize;
        }
    }
    Ok(())
}
