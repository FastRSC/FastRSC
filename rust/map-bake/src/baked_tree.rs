//! `BakedTree`: a bake's layout, its files' hash and `bake.json`, as a host reads them.

use std::io;
use std::path::{Path, PathBuf};

use fastrsc_game_data::json;
use fastrsc_map::json::{Node, quote};
use sha2::{Digest, Sha256};

use crate::files;

pub const LAYOUT: i32 = 13;
pub const MESH_FORMAT: i32 = 31;
pub const SCENERY_ATLAS_FORMAT: i32 = 4;
pub const FORMAT: &str = "13.31.4";
pub const INFO: &str = "bake.json";
pub const HASH_CHARS: usize = 16;
pub const FLOORS: i32 = 4;
pub const FLOOR_FILES: [&str; 4] = [".png", ".walls-fill.png", ".walls-lines.png", ".geojson"];
pub const PUBLIC_SET: &str = "public";

const _: () = assert!(LAYOUT == 13 && MESH_FORMAT == 31 && SCENERY_ATLAS_FORMAT == 4);

/// `bake.json`: what a bake holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub format: String,
    pub hash: String,
    pub key: String,
    pub world: String,
    pub conf: Option<String>,
    pub inputs: String,
    pub has3d: bool,
    pub baked: String,
}

impl Info {
    /// As Jackson's default pretty printer writes the record.
    pub fn to_pretty_json(&self) -> String {
        let s = |v: &str| quote(v);
        let conf = self.conf.as_deref().map_or_else(|| "null".to_string(), quote);
        format!(
            "{{\n  \"format\" : {},\n  \"hash\" : {},\n  \"key\" : {},\n  \"world\" : {},\n  \"conf\" : {},\n  \
             \"inputs\" : {},\n  \"has3d\" : {},\n  \"baked\" : {}\n}}",
            s(&self.format),
            s(&self.hash),
            s(&self.key),
            s(&self.world),
            conf,
            s(&self.inputs),
            self.has3d,
            s(&self.baked)
        )
    }

    /// As Jackson binds the record, but none for a property of the record's other than `conf` missing or null,
    /// which Java binds to null and then fails on.
    fn from_json(n: &Node) -> Option<Info> {
        if !n.is_object() {
            return None;
        }
        let text = |k: &str| json::string(n, k).ok().flatten();
        Some(Info {
            format: text("format")?,
            hash: text("hash")?,
            key: text("key")?,
            world: text("world")?,
            conf: json::string(n, "conf").ok()?,
            inputs: text("inputs")?,
            has3d: json::boolean(n, "has3d").ok()?,
            baked: text("baked")?,
        })
    }
}

/// The bake `bake_dir` holds, if it holds a readable one.
pub fn info(bake_dir: &Path) -> Option<Info> {
    let bytes = std::fs::read(bake_dir.join(INFO)).ok()?;
    Info::from_json(&Node::parse_bytes(&bytes).ok()?)
}

/// The path of a floor's part in an image set; none for the staff's.
pub fn floor_file(f: i32, part: &str, set: Option<&str>) -> String {
    match set {
        None => format!("api/map/floor/{f}{part}"),
        Some(set) => {
            let dot = part.rfind('.').expect("a part has an extension");
            format!("api/map/floor/{f}{}.{set}{}", &part[..dot], &part[dot..])
        }
    }
}

/// Whether a bake's file is the staff's alone: a floor's image or GeoJSON outside the public set.
pub fn staff_only(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("api/map/floor/") else { return false };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return false;
    }
    let rest = &rest[digits..];
    let plain = rest.strip_suffix(".gz").unwrap_or(rest);
    if matches!(plain, ".png" | ".walls-fill.png" | ".walls-lines.png" | ".geojson") {
        return true;
    }
    let Some(tiles) =
        [".tiles/", ".walls-fill.tiles/", ".walls-lines.tiles/"].iter().find_map(|p| rest.strip_prefix(p))
    else {
        return false;
    };
    let Some((level, tile)) = tiles.split_once('/') else { return false };
    let Some((column, row)) = tile.strip_suffix(".png").and_then(|t| t.split_once('_')) else { return false };
    [level, column, row].iter().all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn content_type(path: &str) -> &'static str {
    let name = &path[path.rfind('/').map_or(0, |i| i + 1)..];
    let ext = name.rfind('.').map_or("", |d| &name[d + 1..]);
    match ext {
        "json" | "" => "application/json",
        "geojson" => "application/geo+json",
        "png" => "image/png",
        "ttf" => "font/ttf",
        "bin" => "application/octet-stream",
        "gz" => "application/gzip",
        "wasm" => "application/wasm",
        "js" => "text/javascript",
        _ => "application/octet-stream",
    }
}

pub fn compressible(path: &str) -> bool {
    let t = content_type(path);
    t.starts_with("application/json") || t == "application/geo+json" || t == "font/ttf"
}

/// The first [`HASH_CHARS`] hex digits of the SHA-256 of every file under `dir`, in the order of their paths
/// relative to it (`/` between names): each path, a 0 byte, then the file's bytes.
pub fn hash(dir: &Path) -> io::Result<String> {
    let mut files = files::regular_files(dir)?;
    files.sort_by(|a, b| files::compare_utf16(&a.0, &b.0));
    let mut d = Sha256::new();
    for (rel, path) in files {
        d.update(rel.as_bytes());
        d.update([0]);
        let bytes = std::fs::read(&path).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                io::Error::other(format!("{} went away while it was hashed", path.display()))
            } else {
                e
            }
        })?;
        d.update(&bytes);
    }
    Ok(hex(d))
}

pub fn hex(d: Sha256) -> String {
    let digest = d.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out.truncate(HASH_CHARS);
    out
}

/// The files a bake must hold.
pub fn required(has3d: bool) -> Vec<String> {
    let mut out = vec!["api/map/floors".to_string()];
    for f in 0..FLOORS {
        for part in FLOOR_FILES {
            for set in [None, Some(PUBLIC_SET)] {
                let file = floor_file(f, part, set);
                if file.ends_with(".png") {
                    let tiles = format!("{}/0/0_0.png", crate::floor_tiles::dir(&file));
                    out.push(file);
                    out.push(tiles);
                } else {
                    out.push(file);
                }
            }
        }
    }
    for f in [
        "api/world/scenery.json",
        "api/world/boundaries.json",
        "api/world/npc-spawns.json",
        "api/world/npc-defs.json",
        "api/world/wearables.json",
        "api/map/transports.json",
        "api/items/defs",
        "api/items/defs-full",
    ] {
        out.push(f.to_string());
    }
    if has3d {
        for f in [
            "api/world3d/manifest.json",
            "api/world3d/tex.png",
            "api/world3d/sprites.png",
            "api/world3d/sprites.json",
            "api/world3d/object-previews.png",
            "api/world3d/object-previews.json",
            "api/map/scenery-atlas.png",
            "api/map/scenery-atlas.json",
        ] {
            out.push(f.to_string());
        }
    }
    out
}

/// A bake as a host reads it: its files' directory, checked against `bake.json`.
pub struct BakedTree {
    dir: PathBuf,
    info: Info,
}

impl BakedTree {
    /// The bake `bake_dir` holds, refused with why when it holds none of this code's format, lacks a file a bake
    /// must hold, or its files were changed after it was baked.
    pub fn open(bake_dir: &Path) -> Result<BakedTree, String> {
        let real = std::fs::canonicalize(bake_dir)
            .map_err(|_| format!("there is no bake directory {}", bake_dir.display()))?;
        let info = info(&real).ok_or_else(|| format!("{} holds no bake (no readable {INFO})", bake_dir.display()))?;
        if info.format != FORMAT {
            return Err(format!(
                "{} holds a bake of format {}, and this code reads {FORMAT}",
                bake_dir.display(),
                info.format
            ));
        }
        let files = real.join(&info.hash);
        let missing: Vec<String> = required(info.has3d).into_iter().filter(|f| !files.join(f).is_file()).collect();
        if !missing.is_empty() {
            return Err(format!("{}'s bake {} lacks {}", bake_dir.display(), info.hash, missing.join(", ")));
        }
        let hash = hash(&files).map_err(|e| format!("cannot read {}: {e}", files.display()))?;
        if hash != info.hash {
            return Err(format!(
                "{}'s bake {} was changed after it was baked (its files hash to {hash})",
                bake_dir.display(),
                info.hash
            ));
        }
        Ok(BakedTree { dir: files, info })
    }

    pub fn files(&self) -> &Path {
        &self.dir
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    pub fn hash(&self) -> &str {
        &self.info.hash
    }

    /// The bake's file at `path`, relative and without a name that is empty or starts with a dot; none for any
    /// other path or no such file.
    pub fn file(&self, path: &str) -> Option<PathBuf> {
        if path.split('/').any(|p| p.is_empty() || p.starts_with('.')) {
            return None;
        }
        let f = self.dir.join(path);
        f.is_file().then_some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_files_and_staff_only() {
        assert_eq!(floor_file(2, ".walls-fill.png", Some(PUBLIC_SET)), "api/map/floor/2.walls-fill.public.png");
        assert_eq!(floor_file(0, ".geojson", None), "api/map/floor/0.geojson");
        assert!(staff_only("api/map/floor/0.png"));
        assert!(staff_only("api/map/floor/12.geojson.gz"));
        assert!(staff_only("api/map/floor/0.walls-lines.tiles/3/1_2.png"));
        assert!(!staff_only("api/map/floor/0.public.png"));
        assert!(!staff_only("api/map/floor/0.public.tiles/0/0_0.png"));
        assert!(!staff_only("api/map/floor/0.tiles/0/0_0.png.gz"));
        assert!(!staff_only("api/map/floors"));
        assert_eq!(content_type("api/items/defs"), "application/json");
        assert!(compressible("api/map/floor/0.geojson"));
        assert!(!compressible("api/map/floor/0.png"));
    }
}
