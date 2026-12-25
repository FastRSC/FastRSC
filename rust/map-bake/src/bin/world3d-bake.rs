//! `world3d-bake`: `World3dBake`, the 3D world of a realm baked on its own, for a realm bake to copy
//! (`world_bake::bake3d`). Several realms' arguments, each set after the last separated by `--and`, bake all at once,
//! each in a process of its own.

use std::path::PathBuf;
use std::process::ExitCode;

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_map_bake::realms::{each, realms};
use fastrsc_map_bake::world_bake::{self, Inputs};

const OPTIONS: [&str; 5] = ["--out", "--data-root", "--conf", "--client-cache", "--key"];

fn main() -> ExitCode {
    fastrsc_map_bake::console_log::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let realms = realms(&args);
    if realms.len() > 1 {
        return match each(&realms) {
            Ok(code) => ExitCode::from(code),
            Err(e) => {
                eprintln!("3D world bake: the bakes failed");
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
    let mut o: Vec<(&str, PathBuf)> = Vec::new();
    let parsed = (|| {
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
        Ok(())
    })();
    if let Err(e) = parsed {
        eprintln!("3D world bake: {e}");
        eprintln!("usage: World3dBake {} <…>", OPTIONS.join(" <…> "));
        return ExitCode::from(2);
    }
    let get = |k: &str| o.iter().find(|(o, _)| *o == k).map(|(_, v)| v.clone()).expect("checked above");
    let result = (|| {
        let data_root = get("--data-root");
        let realm_conf = data_root.join(get("--conf"));
        if !realm_conf.is_file() {
            return Err(std::io::Error::other(format!("no file {}", realm_conf.display())));
        }
        let inputs = Inputs {
            key: get("--key").display().to_string(),
            conf: ServerConf::at(&data_root.join("conf/server"))?,
            realm_conf: Some(realm_conf),
            client_cache: Some(get("--client-cache")),
            landscape_file: None,
            npc_spawns: None,
        };
        let out = get("--out");
        if world_bake::is_current3d(&out, &inputs)? {
            println!("already baked: {} holds the 3D world of these inputs", out.display());
            Ok(())
        } else {
            world_bake::bake3d(&inputs, &out, &mut |line| println!("{line}"))
        }
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("3D world bake: the bake failed");
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
