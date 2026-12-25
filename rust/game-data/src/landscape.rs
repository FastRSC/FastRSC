//! `openrsc.gamedata.landscape`: a world's landscape, read from the server's JAG archives (`maps<rev>.jag` and the
//! rest) or from an `.orsc` zip of sectors, as the server's `WorldLoader` reads either.

use std::env;
use std::io;
use std::path::{Path, PathBuf};

use fastrsc_world::io::zip::ZipFile;

use crate::error;
use crate::jag::{JagArchive, JagFile};
use crate::server_conf::{ServerConf, absolute, normalize};
use crate::world_profile::WorldProfile;

pub const AUTHENTIC_MAP_REV: i32 = 64;
/// Java's `-Dopenrsc.landscape` and `$OPENRSC_LANDSCAPE`: a landscape in place of the world's own.
pub const LANDSCAPE_ENV: &str = "OPENRSC_LANDSCAPE";
/// Java's `-Dopenrsc.mapRev` and `$OPENRSC_MAP_REV`: the revision of a directory of JAG archives so named.
pub const MAP_REV_ENV: &str = "OPENRSC_MAP_REV";

/// `RawSector`: one 48x48 sector's planes, indexed `x * 48 + y`.
pub struct RawSector {
    pub ground_elevation: [u8; SIZE],
    pub ground_texture: [u8; SIZE],
    pub ground_overlay: [u8; SIZE],
    pub roof_texture: [u8; SIZE],
    pub horizontal_wall: [u8; SIZE],
    pub vertical_wall: [u8; SIZE],
    pub diagonal_walls: [i32; SIZE],
}

pub const REGION_SIZE: usize = 48;
pub const SIZE: usize = REGION_SIZE * REGION_SIZE;

impl RawSector {
    /// A sector of nothing: every byte 0.
    pub fn new() -> Box<RawSector> {
        Box::new(RawSector {
            ground_elevation: [0; SIZE],
            ground_texture: [0; SIZE],
            ground_overlay: [0; SIZE],
            roof_texture: [0; SIZE],
            horizontal_wall: [0; SIZE],
            vertical_wall: [0; SIZE],
            diagonal_walls: [0; SIZE],
        })
    }
}

/// `LandscapeSource`.
pub enum LandscapeSource {
    Jag(JagLandscape),
    Orsc(OrscLandscape),
}

impl LandscapeSource {
    pub fn from_jag(maps_dir: &Path, rev: i32, member_world: bool) -> io::Result<LandscapeSource> {
        match JagLandscape::open(maps_dir, rev, member_world)? {
            Some(jag) => Ok(LandscapeSource::Jag(jag)),
            None => Err(error(format!(
                "No JAG landscape at {} (set -Dopenrsc.landscape to point at a landscape, or -Dopenrsc.mapRev to pick \
                 another revision)",
                maps_dir.join(format!("maps{rev}.jag")).display()
            ))),
        }
    }

    pub fn from_orsc(orsc_file: &Path) -> io::Result<LandscapeSource> {
        Ok(LandscapeSource::Orsc(OrscLandscape::open(orsc_file)?))
    }

    /// The landscape `$OPENRSC_LANDSCAPE` names, else the world's own.
    pub fn resolve(conf: &ServerConf, world: &WorldProfile) -> io::Result<LandscapeSource> {
        let Some(spec) = setting(LANDSCAPE_ENV) else {
            return world.open_landscape(conf);
        };
        let path = normalize(&absolute(Path::new(&spec))?);
        if path.is_dir() {
            return LandscapeSource::from_jag(&path, map_rev()?, true);
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.len() >= 5
            && name.is_char_boundary(name.len() - 5)
            && name[name.len() - 5..].eq_ignore_ascii_case(".orsc")
        {
            return LandscapeSource::from_orsc(&path);
        }
        if let Some(rev) = jag_rev(&name) {
            let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
            return LandscapeSource::from_jag(&parent, rev, true);
        }
        Err(error(format!(
            "-Dopenrsc.landscape={spec} names neither an .orsc landscape, a maps<rev>.jag/.mem archive, nor a \
             directory of JAG archives"
        )))
    }

    /// The sector, or none where the landscape has none.
    pub fn sector(&self, floor: i32, section_x: i32, section_y: i32) -> io::Result<Option<Box<RawSector>>> {
        match self {
            LandscapeSource::Jag(j) => j.sector(floor, section_x, section_y),
            LandscapeSource::Orsc(o) => o.sector(floor, section_x, section_y),
        }
    }

    pub fn exists(&self, floor: i32, section_x: i32, section_y: i32) -> io::Result<bool> {
        match self {
            LandscapeSource::Jag(j) => j.exists(floor, section_x, section_y),
            LandscapeSource::Orsc(o) => Ok(o.zip.has_entry(&OrscLandscape::sector_name(floor, section_x, section_y))),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            LandscapeSource::Jag(j) => format!(
                "JAG maps{}{} under {}",
                j.rev,
                if j.member_world && j.maps_mem.is_some() { "+.mem" } else { "" },
                j.maps_dir.display()
            ),
            LandscapeSource::Orsc(o) => format!(".orsc landscape {}", o.file.display()),
        }
    }
}

/// `maps(\d+)\.(?:jag|mem)`, ignoring case: the revision.
fn jag_rev(name: &str) -> Option<i32> {
    let lower = name.to_ascii_lowercase();
    let rest = lower.strip_prefix("maps")?;
    let digits = rest.strip_suffix(".jag").or_else(|| rest.strip_suffix(".mem"))?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn map_rev() -> io::Result<i32> {
    let Some(raw) = setting(MAP_REV_ENV) else { return Ok(AUTHENTIC_MAP_REV) };
    fastrsc_java::number::parse_int(fastrsc_java::string::trim(&raw), 10)
        .map_err(|_| error(format!("-Dopenrsc.mapRev={raw} is not a number")))
}

/// An environment setting, trimmed; none when unset or blank.
pub fn setting(env: &str) -> Option<String> {
    let v = env::var(env).ok()?;
    let t = fastrsc_java::string::trim(&v);
    if t.is_empty() { None } else { Some(t.to_string()) }
}

pub struct OrscLandscape {
    file: PathBuf,
    zip: ZipFile,
}

const TILE_BYTES: usize = 10;

impl OrscLandscape {
    fn open(file: &Path) -> io::Result<OrscLandscape> {
        let zip = ZipFile::open(std::fs::read(file)?).map_err(|e| error(format!("{}: {e:?}", file.display())))?;
        Ok(OrscLandscape { file: file.to_path_buf(), zip })
    }

    fn sector_name(floor: i32, section_x: i32, section_y: i32) -> String {
        format!("h{floor}x{section_x}y{section_y}")
    }

    fn sector(&self, floor: i32, section_x: i32, section_y: i32) -> io::Result<Option<Box<RawSector>>> {
        let name = OrscLandscape::sector_name(floor, section_x, section_y);
        let wanted = SIZE * TILE_BYTES;
        let read = self
            .zip
            .read(&name, wanted)
            .map_err(|e| error(format!("Failed reading {name} from {}: {e:?}", self.file.display())))?;
        let Some(packed) = read else { return Ok(None) };
        if packed.len() != wanted {
            return Err(error(format!(
                "Failed reading {name} from {}: sector {name} is short: expected {wanted} bytes",
                self.file.display()
            )));
        }
        let mut s = RawSector::new();
        for (i, t) in packed.as_chunks::<TILE_BYTES>().0.iter().enumerate() {
            s.ground_elevation[i] = t[0];
            s.ground_texture[i] = t[1];
            s.ground_overlay[i] = t[2];
            s.roof_texture[i] = t[3];
            s.horizontal_wall[i] = t[4];
            s.vertical_wall[i] = t[5];
            s.diagonal_walls[i] = i32::from_be_bytes([t[6], t[7], t[8], t[9]]);
        }
        Ok(Some(s))
    }
}

pub struct JagLandscape {
    maps_dir: PathBuf,
    rev: i32,
    maps_jag: JagArchive,
    maps_mem: Option<JagArchive>,
    land_jag: Option<JagArchive>,
    land_mem: Option<JagArchive>,
    member_world: bool,
    alt_format: bool,
}

impl JagLandscape {
    pub fn open(maps_dir: &Path, rev: i32, member_world: bool) -> io::Result<Option<JagLandscape>> {
        let bzip2 = rev >= 28;
        let Some(maps_jag) = JagArchive::open(&maps_dir.join(format!("maps{rev}.jag")), bzip2)? else {
            return Ok(None);
        };
        Ok(Some(JagLandscape {
            maps_dir: maps_dir.to_path_buf(),
            rev,
            maps_jag,
            maps_mem: JagArchive::open(&maps_dir.join(format!("maps{rev}.mem")), bzip2)?,
            land_jag: JagArchive::open(&maps_dir.join(format!("land{rev}.jag")), bzip2)?,
            land_mem: JagArchive::open(&maps_dir.join(format!("land{rev}.mem")), bzip2)?,
            member_world,
            // WorldLoader.java:343 at df86308af.
            alt_format: (28..=62).contains(&rev),
        }))
    }

    fn sector_name(height: i32, section_x: i32, section_y: i32) -> String {
        format!("m{height}{}{}{}{}", section_x / 10, section_x % 10, section_y / 10, section_y % 10)
    }

    fn exists(&self, height: i32, section_x: i32, section_y: i32) -> io::Result<bool> {
        let name = JagLandscape::sector_name(height, section_x, section_y);
        let has = |a: &JagArchive| -> io::Result<bool> {
            Ok(a.unpack(&format!("{name}.jm"))?.is_some() || a.unpack(&format!("{name}.dat"))?.is_some())
        };
        if has(&self.maps_jag)? {
            return Ok(true);
        }
        Ok(self.member_world && self.maps_mem.as_ref().map(has).transpose()?.unwrap_or(false))
    }

    fn sector(&self, height: i32, section_x: i32, section_y: i32) -> io::Result<Option<Box<RawSector>>> {
        let name = JagLandscape::sector_name(height, section_x, section_y);
        let entry = |a: &JagArchive, ext: &str| a.unpack(&format!("{name}.{ext}"));
        let mut jm = entry(&self.maps_jag, "jm")?;
        let mut dat = entry(&self.maps_jag, "dat")?;
        let mut hei = match &self.land_jag {
            Some(l) => entry(l, "hei")?,
            None => None,
        };
        let loc = entry(&self.maps_jag, "loc")?;
        if self.member_world
            && let Some(mem) = &self.maps_mem
        {
            let member_jm = entry(mem, "jm")?;
            let member_dat = entry(mem, "dat")?;
            let member_hei = match &self.land_mem {
                Some(l) => entry(l, "hei")?,
                None => None,
            };
            if member_dat.is_some() {
                dat = member_dat;
            }
            if member_jm.is_some() {
                jm = member_jm;
            }
            if member_hei.is_some() {
                hei = member_hei;
            }
        }
        if jm.is_none() && dat.is_none() {
            return Ok(None);
        }
        let overrun = || error(format!("sector {name} of {} runs past its data", self.maps_dir.display()));
        let mut height_plane = [0u8; SIZE];
        let mut colour = [0u8; SIZE];
        let mut ew = [0u8; SIZE];
        let mut ns = [0u8; SIZE];
        let mut diag = [0i32; SIZE];
        let mut roof = [0u8; SIZE];
        let mut deco = [0u8; SIZE];
        let mut dir = [0u8; SIZE];
        if let Some(f) = dat.as_mut() {
            let planes =
                Planes { ew: &mut ew, ns: &mut ns, diag: &mut diag, roof: &mut roof, deco: &mut deco, dir: &mut dir };
            if self.alt_format { decode_dat_alt(f, planes) } else { decode_dat_classic(f, planes) }
                .ok_or_else(overrun)?;
            if f.overran() {
                return Err(overrun());
            }
        } else {
            // The server's defaults for a sector with no .dat entry (WorldLoader.java:212 at df86308af).
            if height == 0 {
                deco.fill(-6i8 as u8);
            }
            if height == 3 {
                deco.fill(8);
            }
            if let Some(mut l) = loc {
                let mut tile = 0;
                while tile < SIZE {
                    let val = l.read_unsigned_byte();
                    if val < 128 {
                        diag[tile] = val + 48000;
                        tile += 1;
                    } else {
                        tile += (val - 128) as usize;
                    }
                }
                if l.overran() {
                    return Err(overrun());
                }
            }
        }
        if let Some(h) = hei.as_mut() {
            rle_running(h, &mut height_plane).ok_or_else(overrun)?;
            let mut last: i32 = 64;
            for tile_y in 0..48 {
                for tile_x in 0..48 {
                    let at = tile_x * 48 + tile_y;
                    last = (i32::from(height_plane[at] as i8) + last) & 0x7f;
                    height_plane[at] = (last * 2) as u8;
                }
            }
            rle_running(h, &mut colour).ok_or_else(overrun)?;
            let mut last: i32 = 35;
            for tile_y in 0..48 {
                for tile_x in 0..48 {
                    let at = tile_x * 48 + tile_y;
                    last = (i32::from(colour[at] as i8) + last) & 0x7f;
                    colour[at] = (last * 2) as u8;
                }
            }
            if h.overran() {
                return Err(overrun());
            }
        }
        if let Some(f) = jm.as_mut() {
            let mut val: i32 = 0;
            for b in height_plane.iter_mut() {
                val += f.read_unsigned_byte();
                *b = val as u8;
            }
            val = 0;
            for b in colour.iter_mut() {
                val += f.read_unsigned_byte();
                *b = val as u8;
            }
            for plane in [&mut ew, &mut ns] {
                for b in plane.iter_mut() {
                    *b = f.read_byte() as u8;
                }
            }
            for d in diag.iter_mut() {
                *d = f.read_unsigned_byte() * 256 + f.read_unsigned_byte();
            }
            for plane in [&mut roof, &mut deco, &mut dir] {
                for b in plane.iter_mut() {
                    *b = f.read_byte() as u8;
                }
            }
            if f.overran() {
                return Err(overrun());
            }
        }
        let mut s = RawSector::new();
        s.ground_elevation = height_plane;
        s.ground_texture = colour;
        s.ground_overlay = deco;
        s.roof_texture = roof;
        s.horizontal_wall = ew;
        s.vertical_wall = ns;
        s.diagonal_walls = diag;
        Ok(Some(s))
    }
}

struct Planes<'a> {
    ew: &'a mut [u8; SIZE],
    ns: &'a mut [u8; SIZE],
    diag: &'a mut [i32; SIZE],
    roof: &'a mut [u8; SIZE],
    deco: &'a mut [u8; SIZE],
    dir: &'a mut [u8; SIZE],
}

/// A run-length plane: a value under 128 is one tile, one of 128 or more is that less 128 tiles of `fill(last)`.
/// None when a run passes the plane's end, where the Java throws.
fn rle(f: &mut JagFile, out: &mut [u8; SIZE], fill: impl Fn(u8) -> u8) -> Option<()> {
    let mut last = 0u8;
    let mut i = 0;
    while i < SIZE {
        let val = f.read_unsigned_byte();
        if val < 128 {
            out[i] = val as u8;
            last = val as u8;
            i += 1;
        } else {
            for _ in 0..val - 128 {
                *out.get_mut(i)? = fill(last);
                i += 1;
            }
        }
    }
    Some(())
}

/// Runs repeat the last value.
fn rle_running(f: &mut JagFile, out: &mut [u8; SIZE]) -> Option<()> {
    rle(f, out, |last| last)
}

/// Runs are zeros.
fn rle_zeros(f: &mut JagFile, out: &mut [u8; SIZE]) -> Option<()> {
    rle(f, out, |_| 0)
}

fn decode_dat_alt(f: &mut JagFile, p: Planes) -> Option<()> {
    rle_zeros(f, p.ew)?;
    rle_zeros(f, p.ns)?;
    let mut i = 0;
    while i < SIZE {
        let val = f.read_unsigned_byte();
        if val < 128 {
            p.diag[i] = val;
            i += 1;
        } else {
            for _ in 0..val - 128 {
                *p.diag.get_mut(i)? = 0;
                i += 1;
            }
        }
    }
    let mut i = 0;
    while i < SIZE {
        let val = f.read_unsigned_byte();
        if val < 128 {
            p.diag[i] = val + 12000;
            i += 1;
        } else {
            i += (val - 128) as usize;
        }
    }
    rle_zeros(f, p.roof)?;
    rle_zeros(f, p.deco)?;
    rle_zeros(f, p.dir)
}

fn decode_dat_classic(f: &mut JagFile, p: Planes) -> Option<()> {
    for b in p.ew.iter_mut() {
        *b = f.read_byte() as u8;
    }
    for b in p.ns.iter_mut() {
        *b = f.read_byte() as u8;
    }
    for d in p.diag.iter_mut() {
        *d = f.read_unsigned_byte();
    }
    for d in p.diag.iter_mut() {
        let val = f.read_unsigned_byte();
        if val > 0 {
            *d = val + 12000;
        }
    }
    rle_zeros(f, p.roof)?;
    rle_running(f, p.deco)?;
    rle_zeros(f, p.dir)
}
