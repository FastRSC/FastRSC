//! The release's walker.zip (docs/self-hosted-bots.md §10, tools/launcher/walker-zip): the walker's module `walk.wasm`,
//! each realm's files in a folder of its name (`walk`, `cut`, `edges`, `sites`, `labels`, `paid` and `placement.tsv`),
//! and `walker.json` naming the realms (`{"realms": [{"name": …, "kimchi": …}]}`).

use crate::serve::{Pack, RealmSettings, Settings};
use fastrsc_cli::zip::Zip;
use sha2::Digest;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// The walker.zip at `path`, taken only at `sha`, its bytes held from that check on, made `s`'s: its module the
/// walker, and each realm it names one more of `s`'s realms, its files the zip's, unless `s` has a realm of its name.
pub fn walker_zip(path: &Path, sha: &str, s: &mut Settings) -> Result<(), String> {
    let at = |e: String| format!("{}: {e}", path.display());
    let bytes = std::fs::read(path).map_err(|e| at(e.to_string()))?;
    let got = hex(&sha2::Sha256::digest(&bytes));
    if !got.eq_ignore_ascii_case(sha.trim()) {
        return Err(at(format!("hashes to {got}, not {sha}: refused")));
    }
    let zip = Mutex::new(Zip::open(Cursor::new(bytes)).map_err(|e| at(e.to_string()))?);
    let read = move |name: &str| -> Result<Vec<u8>, String> {
        let mut z = zip.lock().expect("the walker's zip");
        let i = z.entries.iter().position(|e| e.name == name).ok_or("not in the walker's zip")?;
        let mut out = Vec::new();
        z.extract(i, &mut out, &mut |_| {}).map_err(|e| e.to_string())?;
        Ok(out)
    };
    let list = read("walker.json").map_err(|e| at(format!("walker.json: {e}")))?;
    let list: serde_json::Value = serde_json::from_slice(&list).map_err(|e| at(format!("walker.json: {e}")))?;
    let module = read("walk.wasm").map_err(|e| at(format!("walk.wasm: {e}")))?;
    s.walker = Some(path.join("walk.wasm"));
    s.walker_sha256 = Some(hex(&sha2::Sha256::digest(&module)));
    for r in list["realms"].as_array().ok_or_else(|| at("walker.json: no realms".into()))? {
        let name = r["name"].as_str().ok_or_else(|| at("walker.json: a realm of no name".into()))?;
        if s.realms.iter().any(|g| g.name == name) {
            continue;
        }
        let nav = path.join(name);
        s.realms.push(RealmSettings {
            name: name.into(),
            placement: nav.join("placement.tsv"),
            nav,
            kimchi: r["kimchi"].as_bool().unwrap_or(false),
            ..RealmSettings::default()
        });
    }
    s.pack = Some(Arc::new(Pack { at: path.to_path_buf(), read: Box::new(read) }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFS: &str = include_str!("../../../../web/frontend/src/lab/bots/gamedata/defs.ts");

    /// A zip of `files`, stored.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (name, body) in files {
            let mut c = flate2::Crc::new();
            c.update(body);
            let crc = c.sum().to_le_bytes();
            let (n, len) = ((name.len() as u16).to_le_bytes(), (body.len() as u32).to_le_bytes());
            let at = (out.len() as u32).to_le_bytes();
            out.extend(
                [&0x0403_4b50u32.to_le_bytes()[..], &[20, 0, 0, 0, 0, 0, 0, 0, 0, 0], &crc, &len, &len, &n, &[0, 0]]
                    .concat(),
            );
            out.extend(name.as_bytes());
            out.extend(*body);
            dir.extend(
                [&0x0201_4b50u32.to_le_bytes()[..], &[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0], &crc, &len, &len, &n]
                    .concat(),
            );
            dir.extend([0u8; 12]);
            dir.extend(at);
            dir.extend(name.as_bytes());
        }
        let (count, size, at) =
            ((files.len() as u16).to_le_bytes(), (dir.len() as u32).to_le_bytes(), out.len() as u32);
        out.extend(dir);
        out.extend(
            [&0x0605_4b50u32.to_le_bytes()[..], &[0, 0, 0, 0], &count, &count, &size, &at.to_le_bytes(), &[0, 0]]
                .concat(),
        );
        out
    }

    #[test]
    fn walker_zip_gives_the_realms_it_names_their_files_and_the_module_only_at_its_sha256() {
        let dir = std::env::temp_dir().join(format!("fastrsc-walker-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("walker.zip");
        let list = br#"{"realms": [{"name": "radium"}, {"name": "kimchi", "kimchi": true}]}"#;
        let bytes = zip(&[("walk.wasm", b"not a module"), ("walker.json", list), ("radium/walk", b"radium's walk")]);
        std::fs::write(&path, &bytes).unwrap();
        let sha = hex(&sha2::Sha256::digest(&bytes));

        let mut refused = Settings::default();
        let e = walker_zip(&path, &"0".repeat(64), &mut refused).unwrap_err();
        assert!(e.ends_with(&format!("hashes to {sha}, not {}: refused", "0".repeat(64))), "{e}");
        assert!(refused.realms.is_empty() && refused.pack.is_none());

        let mut s = Settings::default();
        let own = RealmSettings::parse("kimchi:nav=/elsewhere,placement=/elsewhere/p.tsv").unwrap();
        s.realms.push(own.clone());
        walker_zip(&path, &sha.to_uppercase(), &mut s).unwrap();
        assert_eq!(s.realms.len(), 2);
        assert_eq!(s.realms[0], own, "a realm of the zip's name keeps its own files");
        assert_eq!(
            s.realms[1],
            RealmSettings {
                name: "radium".into(),
                nav: path.join("radium"),
                placement: path.join("radium/placement.tsv"),
                ..RealmSettings::default()
            }
        );
        assert_eq!(s.walker, Some(path.join("walk.wasm")));
        assert_eq!(s.walker_sha256, Some(hex(&sha2::Sha256::digest(b"not a module"))));
        let pack = s.pack.clone().unwrap();
        assert_eq!((pack.read)("radium/walk").unwrap(), b"radium's walk");
        assert_eq!((pack.read)("radium/cut").unwrap_err(), "not in the walker's zip");

        // The engine reads the realms' files and the module from the zip it checked, not the file system.
        std::fs::remove_file(&path).unwrap();
        s.realms.remove(0);
        s.defs_built_in = Some(DEFS);
        let e = crate::serve::load(&s).err().expect("no module");
        assert!(e.starts_with(&format!("{}: ", path.join("walk.wasm").display())) && !e.contains("os error"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The release's walker.zip of the realms' maps (bot-lang-rs's walkerZipTest: tools/launcher/walker-zip of the
    /// walker's module and the realms' bake on the test data root, `FASTRSC_WALKER_ZIP`), loaded as fastrsc-bots loads
    /// it, answers as the walker linked in on the same files (`WALK_LAB_NAV`): the map, its components, and from tiles
    /// across each realm to others, what is reachable and a navigator's first step.
    #[cfg(feature = "native-walker")]
    #[test]
    #[ignore = "the realms' maps: bot-lang-rs's walkerZipTest"]
    fn the_release_walker_zip_of_the_realms_walks_as_the_walker_linked_in() {
        use crate::walker::Walk;
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is wanted (bot-lang-rs's walkerZipTest)"));
        let path = std::path::PathBuf::from(var("FASTRSC_WALKER_ZIP"));
        let nav = std::path::PathBuf::from(var("WALK_LAB_NAV"));
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut s = Settings { defs_built_in: Some(DEFS), ..Settings::default() };
        walker_zip(&path, &hex(&sha2::Sha256::digest(&bytes)), &mut s).unwrap();
        drop(bytes);
        let names: Vec<&str> = s.realms.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["radium", "kimchi"]);
        assert_eq!(s.realms.iter().map(|r| r.kimchi).collect::<Vec<_>>(), [false, true]);
        let realms = crate::serve::load(&s).unwrap();
        for (r, module) in s.realms.iter().zip(realms) {
            let file = |f: &str| std::fs::read(nav.join(&r.name).join(f)).unwrap_or_else(|e| panic!("{}: {e}", r.name));
            let world = walk::labplan::hosted_world_labels(
                &file("walk"),
                &file("cut"),
                &file("edges"),
                &file("lbl"),
                &file("paid"),
                &file("sites"),
            )
            .unwrap();
            let place = crate::data::Placement::parse(
                &String::from_utf8((s.pack.as_ref().unwrap().read)(&format!("{}/placement.tsv", r.name)).unwrap())
                    .unwrap(),
            )
            .unwrap();
            let linked = crate::Realm::new(
                Box::new(crate::walker::native::Native::new(Box::leak(Box::new(world)))),
                module.defs.clone(),
                place,
            );
            let (a, b) = (&*linked.walk, &*module.walk);
            assert!(a.map() == b.map(), "{}: the map", r.name);
            let components = a.map_components();
            assert_eq!(components, b.map_components(), "{}: the components", r.name);
            // Tiles across the map in its largest component, each a source and a goal.
            let map = a.map();
            let mut count = std::collections::HashMap::new();
            for c in &components {
                *count.entry(*c).or_insert(0u32) += 1;
            }
            let big = count.iter().filter(|(c, _)| **c != 0).max_by_key(|(_, n)| **n).map(|(c, _)| *c).unwrap();
            let tiles: Vec<(u32, u32)> = (0..map.height)
                .step_by(37)
                .flat_map(|y| (0..map.width).step_by(41).map(move |x| (x, y)))
                .filter(|&(x, y)| components[map.tile(x, y) as usize] == big)
                .take(12)
                .collect();
            assert!(tiles.len() >= 8, "{}: tiles to walk between: {tiles:?}", r.name);
            let (mut sa, mut sb) = (a.scratch(), b.scratch());
            let (mut ka, mut kb) = (a.keys(), b.keys());
            // A new character's gates: nothing carried, no quest begun, level 1 but 10 Hits.
            let mut levels = [1u8; 20];
            levels[crate::data::HITS] = 10;
            let new = crate::account::Account {
                inv: &[],
                worn: &[],
                cur: &levels,
                base: &levels,
                bank: &[],
                quests: &[],
                quest_points: 0,
            };
            let mut truth = Vec::new();
            crate::account::truth(&linked.map, &linked.defs, &new, &mut truth);
            let (pa, pb) = (a.plan_key(&mut ka, &truth, &[]), b.plan_key(&mut kb, &truth, &[]));
            let (qa, qb) = (a.profile(&ka, &pa).expect("a profile"), b.profile(&kb, &pb).expect("a profile"));
            let mut stepped = 0;
            for &(x, y) in &tiles {
                let from = map.tile(x, y);
                for &(tx, ty) in tiles.iter().rev().take(4) {
                    let at = format!("{}: ({x}, {y}) to ({tx}, {ty})", r.name);
                    assert_eq!(a.reachable(&mut sa, from, tx, ty, 40), b.reachable(&mut sb, from, tx, ty, 40), "{at}");
                    let mut view = bot_view::View::default();
                    (view.x, view.y) = (x as u16, y as u16);
                    let step = |w: &dyn Walk, s: &mut crate::walker::Scratch, p: &crate::walker::Profile| {
                        let mut n = w.navigator();
                        n.allow(100_000_000);
                        let mut out = crate::walker::step::Commands::default();
                        w.step(&mut n, s, p, 1, &view, &[map.tile(tx, ty)], &mut out);
                        out
                    };
                    let (ca, cb) = (step(a, &mut sa, &qa), step(b, &mut sb, &qb));
                    assert_eq!(ca, cb, "{at}: the first step");
                    stepped += (ca != crate::walker::step::Commands::default()) as u32;
                }
            }
            assert!(stepped >= 20, "{}: {stepped} first steps that do something", r.name);
        }
    }
}
