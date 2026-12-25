//! `PlannerInputs`: what a realm's hosted planner files are made of, as its bake makes them ([`nav_files::add`]): its
//! walker file, its ground's overlay and its sites, into a folder as `<key>.in-walk`, `<key>.in-overlay` and
//! `<key>.in-sites` ([`planner_files::INPUTS`]). Web's plannerFiles makes the files of them with the walker's tools before
//! the bake, which takes them (`realm-bake --planner-files`): a task of those inputs alone, which the build cache keeps
//! across the deployments that change the server's code but not the realm's walks.
//!
//! `planner-inputs --out <dir> --data-root <dir> --conf <realm conf> --key <key> --npc-spawns <file.json>`; several
//! realms' arguments, each set after the last separated by `--and`, each in a process of its own. Exits 0 when written,
//! 2 on arguments it cannot use, 1 when it failed.

use std::io;
use std::path::{Path, PathBuf};

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_map_bake::realms;
use fastrsc_map_bake::world_bake::Inputs;

use crate::lab_nav::write_walk;
use crate::{nav_files, planner_files};

const OPTIONS: [&str; 5] = ["--out", "--data-root", "--conf", "--key", "--npc-spawns"];

/// The process's exit code for `args`, as `PlannerInputs.main` exits.
pub fn main(args: &[String]) -> u8 {
    let realms = realms::realms(args);
    if realms.len() > 1 {
        return match realms::each(&realms) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("planner inputs: the realms failed");
                eprintln!("{e}");
                1
            }
        };
    }
    let o = match options(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("planner inputs: {e}");
            eprintln!("usage: PlannerInputs {} <…>", OPTIONS.join(" <…> "));
            return 2;
        }
    };
    match write(&o) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("planner inputs: failed");
            eprintln!("{e}");
            1
        }
    }
}

fn options(args: &[String]) -> Result<Vec<(&'static str, PathBuf)>, String> {
    let mut o: Vec<(&'static str, PathBuf)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let Some(&option) = OPTIONS.iter().find(|&&op| op == args[i]) else {
            return Err(format!("unknown argument {}", args[i]));
        };
        if i + 1 >= args.len() {
            return Err(format!("unknown argument {}", args[i]));
        }
        o.retain(|(k, _)| *k != option);
        o.push((option, PathBuf::from(&args[i + 1])));
        i += 2;
    }
    for option in OPTIONS {
        if !o.iter().any(|(k, _)| *k == option) {
            return Err(format!("no {option}"));
        }
    }
    Ok(o)
}

fn write(o: &[(&'static str, PathBuf)]) -> io::Result<()> {
    let get = |k: &str| o.iter().find(|(o, _)| *o == k).map(|(_, v)| v.as_path()).expect("checked when parsed");
    let data_root = get("--data-root");
    let realm_conf = data_root.join(get("--conf"));
    let spawns = get("--npc-spawns");
    for file in [realm_conf.as_path(), spawns] {
        if !file.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("no file {}", file.display())));
        }
    }
    let key = get("--key").display().to_string();
    let inputs = Inputs {
        key: key.clone(),
        conf: ServerConf::at(&data_root.join("conf/server"))?,
        realm_conf: Some(realm_conf),
        client_cache: None,
        landscape_file: None,
        npc_spawns: Some(spawns.to_path_buf()),
    };
    let (data, overlay) = nav_files::load(&inputs, true)?;
    let out: &Path = get("--out");
    std::fs::create_dir_all(out)?;
    write_walk(&data, &out.join(format!("{key}.in-walk")))?;
    std::fs::write(out.join(format!("{key}.in-overlay")), overlay.expect("asked for"))?;
    std::fs::write(out.join(format!("{key}.in-sites")), planner_files::sites(&data))?;
    println!("planner inputs of {key}: {}", out.display());
    Ok(())
}
