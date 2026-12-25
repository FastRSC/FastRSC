//! realm-bake's Java tests, translated: `RulerWorldTest`, `PlannerFilesTest` and `RebakeTest`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("realm-bake").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

mod ruler_world_test {
    use fastrsc_realm_bake::ruler_world;

    #[derive(Debug, PartialEq)]
    struct Loc {
        id: i32,
        x: i32,
        y: i32,
        dir: i32,
    }

    fn loc(id: i32, x: i32, y: i32, dir: i32) -> Loc {
        Loc { id, x, y, dir }
    }

    #[test]
    fn a_later_location_at_the_same_place_takes_the_earliers() {
        let locs = [
            loc(1, 177, 655, 0),
            loc(51, 374, 3352, 2),
            loc(1, 115, 532, 0),
            loc(2, 115, 532, 2),
            loc(1237, 374, 3352, 6),
            loc(1, 177, 655, 0),
        ];
        assert_eq!(vec![&locs[3], &locs[4], &locs[5]], ruler_world::registered(&locs, |l| (l.x, l.y)));
        assert_eq!(
            vec![&locs[1], &locs[2], &locs[3], &locs[4], &locs[5]],
            ruler_world::registered(&locs, |l| (l.x, l.y, l.dir))
        );
    }
}

/// The hosted planner's files: the overlay the walker's tools read, and the tools run over a walker file.
mod planner_files_test {
    use std::io;

    use fastrsc_game_data::landscape::{RawSector, SIZE};
    use fastrsc_realm_bake::planner_files;

    use super::*;

    /// A landscape of one sector, floor 1's north-west, each tile's overlay its place in the sector.
    fn one(floor: i32, section_x: i32, section_y: i32) -> io::Result<Option<Box<RawSector>>> {
        if floor != 1 || section_x != 48 || section_y != 37 {
            return Ok(None);
        }
        let mut s = RawSector::new();
        for i in 0..SIZE {
            s.ground_overlay[i] = (i % 200) as u8;
        }
        Ok(Some(s))
    }

    #[test]
    fn the_overlay_is_a_tiles_byte_row_by_row_the_floors_stacked_a_missing_sectors_255() {
        let o = planner_files::overlay_from(one).expect("the overlay");
        assert_eq!(1008 * 944 * 4, o.len());
        assert_eq!(255, o[0], "floor 0 has no sector");
        let floor1 = 944 * 1008;
        assert_eq!(0, o[floor1], "the sector's tile (0, 0)");
        assert_eq!(1, o[floor1 + 1008], "its tile (0, 1): x-major in the sector, a row down on the map");
        assert_eq!(48, o[floor1 + 1], "its tile (1, 0)");
        assert_eq!(((47 * 48 + 47) % 200) as u8, o[floor1 + 47 * 1008 + 47]);
        assert_eq!(255, o[floor1 + 48], "the sector east of it");
    }

    fn tool(tools: &Path, name: &str, script: &str) -> PathBuf {
        let t = tools.join(name);
        std::fs::write(&t, format!("#!/bin/sh\n{script}\n")).expect("the tool");
        std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o755)).expect("rwxr-xr-x");
        t
    }

    #[test]
    fn the_tools_are_run_over_the_walker_file_and_their_files_taken() {
        let dir = temp_dir("tools_run");
        let tools = dir.join("tools");
        std::fs::create_dir_all(&tools).expect("tools");
        // A stand-in for the walker's `table labfiles <walk> <overlay> <sites> <out>`.
        tool(
            &tools,
            "table",
            "for p in cut edges lbl paid sites sitelist; do cat \"$2\" \"$3\" \"$4\" > \"$5.$p\"; done",
        );
        let walk = dir.join("realm.walk");
        std::fs::write(&walk, "walk").expect("walk");
        let scratch = dir.join("scratch");
        std::fs::create_dir_all(&scratch).expect("scratch");

        let files = planner_files::make(&tools, &walk, b"ov", b"s", &scratch).expect("the files");

        assert_eq!(
            vec!["cut", "edges", "lbl", "paid", "sites", "sitelist"],
            files.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>()
        );
        let lbl = &files.iter().find(|(k, _)| k == "lbl").expect("lbl").1;
        assert_eq!("walkovs", std::fs::read_to_string(lbl).expect("lbl"));
        assert_eq!("api/nav/radium.paid", planner_files::path("radium", "paid"));
    }

    #[test]
    fn files_made_beforehand_are_taken_only_of_the_same_inputs() {
        let dir = temp_dir("given");
        let walk = dir.join("realm.walk");
        std::fs::write(&walk, "walk").expect("walk");
        let given = dir.join("given");
        std::fs::create_dir_all(&given).expect("given");
        for part in planner_files::HOSTED {
            std::fs::write(given.join(format!("radium.{part}")), part).expect("a part");
        }
        std::fs::write(given.join("radium.in-walk"), "walk").expect("in-walk");
        std::fs::write(given.join("radium.in-overlay"), b"o").expect("in-overlay");
        std::fs::write(given.join("radium.in-sites"), b"s").expect("in-sites");
        let take = |key: &str, o: &[u8], s: &[u8]| planner_files::given(&given, key, &walk, o, s).expect("read");

        let files = take("radium", b"o", b"s").expect("the files");
        assert_eq!(planner_files::HOSTED.to_vec(), files.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>());
        let lbl = &files.iter().find(|(k, _)| k == "lbl").expect("lbl").1;
        assert_eq!("lbl", std::fs::read_to_string(lbl).expect("lbl"));

        assert!(take("kimchi", b"o", b"s").is_none(), "another realm's");
        assert!(take("radium", b"x", b"s").is_none(), "another overlay");
        assert!(take("radium", b"o", b"x").is_none(), "other sites");
        std::fs::write(&walk, "another walk").expect("walk");
        assert!(take("radium", b"o", b"s").is_none(), "another walk");
        std::fs::write(&walk, "walk").expect("walk");
        std::fs::remove_file(given.join("radium.paid")).expect("paid");
        assert!(take("radium", b"o", b"s").is_none(), "a file missing");
    }

    #[test]
    fn a_site_is_a_defs_whose_first_command_is_not_walk_to_or_whose_second_is_not_examine() {
        assert!(planner_files::acts(Some("Open"), Some("Examine")), "a door shut");
        assert!(planner_files::acts(Some("WalkTo"), Some("Close")), "a doorframe");
        assert!(planner_files::acts(Some("Chop"), Some("")), "a tree");
        assert!(!planner_files::acts(Some("WalkTo"), Some("Examine")), "a plain wall");
        assert!(!planner_files::acts(Some("walkto"), Some("examine")), "the commands' case aside");
        assert!(!planner_files::acts(None, Some(" ")), "no commands");
    }

    #[test]
    fn a_tool_that_fails_or_is_missing_fails_the_bake_with_what_it_said() {
        let dir = temp_dir("tools_fail");
        let tools = dir.join("tools");
        std::fs::create_dir_all(&tools).expect("tools");
        let walk = dir.join("realm.walk");
        std::fs::write(&walk, "walk").expect("walk");
        let scratch = dir.join("scratch");
        std::fs::create_dir_all(&scratch).expect("scratch");
        let none = planner_files::make(&tools, &walk, &[0], &[], &scratch).expect_err("no tool");
        assert!(none.to_string().starts_with("no walker tool "), "{none}");

        tool(&tools, "table", "echo 'not this walker file'; exit 3");
        let failed = planner_files::make(&tools, &walk, &[0], &[], &scratch).expect_err("a failing tool");
        assert_eq!("table labfiles failed (3): not this walker file", failed.to_string());
    }
}

/// Files added to a bake: a new bake of its own hash, which a host opens, the one before it deleted or kept.
mod rebake_test {
    use fastrsc_map_bake::baked_tree::{self, BakedTree, Info};
    use fastrsc_realm_bake::{nav_files, rebake};

    use super::*;

    /// A stand-in bake: each file a bake holds, its contents its path.
    fn bake(bake_dir: &Path) -> Info {
        let files = bake_dir.join("staging");
        for f in baked_tree::required(false) {
            let out = files.join(&f);
            std::fs::create_dir_all(out.parent().expect("a parent")).expect("the folder");
            std::fs::write(&out, &f).expect("the file");
        }
        let hash = baked_tree::hash(&files).expect("the hash");
        std::fs::rename(&files, bake_dir.join(&hash)).expect("moved");
        let info = Info {
            format: baked_tree::FORMAT.to_string(),
            hash,
            key: "k".to_string(),
            world: "k".to_string(),
            conf: None,
            inputs: "in".to_string(),
            has3d: false,
            baked: "2026-01-01T00:00:00Z".to_string(),
        };
        std::fs::write(bake_dir.join(baked_tree::INFO), info.to_pretty_json()).expect("bake.json");
        info
    }

    #[test]
    fn the_files_go_into_a_new_bake_a_host_opens() {
        let dir = temp_dir("rebake");
        let bake_dir = dir.join("bake");
        let was = bake(&bake_dir);
        let wasm = dir.join("nav.wasm");
        std::fs::write(&wasm, [0, b'a', b's', b'm']).expect("wasm");
        let walk = dir.join("realm.walk");
        std::fs::write(&walk, [0u8; 4096]).expect("walk");
        let walked = nav_files::walk_file("k");
        let both = [(nav_files::WASM.to_string(), wasm.clone()), (walked.clone(), walk.clone())];

        let now = rebake::add(&bake_dir, &both, None, &mut |_| {}).expect("rebaked");

        assert_ne!(was.hash, now.hash);
        assert_eq!(was.inputs, now.inputs, "of the same inputs");
        let tree = BakedTree::open(&bake_dir).expect("the bake");
        assert_eq!(now.hash, tree.hash());
        assert!(tree.file(nav_files::WASM).is_some());
        assert!(tree.file(&format!("{}.gz", nav_files::WASM)).is_none(), "a module Cloudflare compresses itself");
        assert!(tree.file(&format!("{walked}.gz")).is_some(), "the walker file, gzipped");
        assert!(tree.file("api/world/scenery.json").is_some(), "the bake's own files");
        assert!(!bake_dir.join(&was.hash).exists(), "the bake without them, never served");
        assert_eq!(2, std::fs::read_dir(&bake_dir).expect("the bake dir").count(), "bake.json and the bake");

        assert_eq!(now, rebake::add(&bake_dir, &both, None, &mut |_| {}).expect("rebaked"));
        std::fs::write(&wasm, [0, b'a', b's', b'n']).expect("wasm");
        let next = rebake::add(&bake_dir, &[(nav_files::WASM.to_string(), wasm)], Some(&now.hash), &mut |_| {})
            .expect("rebaked");
        assert_ne!(now.hash, next.hash);
        assert!(bake_dir.join(&now.hash).is_dir(), "kept: a host may be serving it");
        assert_eq!(next.hash, BakedTree::open(&bake_dir).expect("the bake").hash());
    }
}
