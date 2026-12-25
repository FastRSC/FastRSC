//! `RealmBake.realms` and `RealmBake.each`: several realms' arguments, each set after the last separated by `--and`,
//! baked all at once, each in a process of the program itself. Shared by `realm-bake` and `world3d-bake`.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

/// `RealmBake.AND`: between one realm's arguments and the next's.
pub const AND: &str = "--and";

/// `RealmBake.realms`: `args` split at each `--and`.
pub fn realms(args: &[String]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut one = Vec::new();
    for a in args {
        if a == AND {
            out.push(std::mem::take(&mut one));
        } else {
            one.push(a.clone());
        }
    }
    out.push(one);
    out
}

/// `RealmBake.each`: each realm's arguments baked by a process of this program, all at once; each line of a bake's
/// output printed with its realm's key before it. The worst exit code of the bakes.
pub fn each(realms: &[Vec<String>]) -> std::io::Result<u8> {
    let exe = std::env::current_exe()?;
    let mut bakes = Vec::new();
    for args in realms {
        let at = args.iter().position(|a| a == "--key");
        let key = match at {
            Some(at) if at + 1 < args.len() => args[at + 1].clone(),
            _ => format!("realm {}", bakes.len() + 1),
        };
        let mut child = Command::new(&exe).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let out = child.stdout.take().expect("piped");
        let err = child.stderr.take().expect("piped");
        let readers = [out_reader(key.clone(), Box::new(out)), out_reader(key.clone(), Box::new(err))];
        bakes.push((key, child, readers));
    }
    let mut worst = 0u8;
    for (key, mut child, readers) in bakes {
        let status = child.wait()?;
        for r in readers {
            let _ = r.join();
        }
        let code = status.code().unwrap_or(1);
        if code != 0 {
            eprintln!("realm bake: {key} exited {code}");
            worst = worst.max(u8::try_from(code).unwrap_or(1));
        }
    }
    Ok(worst)
}

fn out_reader(key: String, stream: Box<dyn std::io::Read + Send>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines() {
            match line {
                Ok(line) => println!("{key}: {line}"),
                Err(e) => {
                    eprintln!("{key}: its output: {e}");
                    break;
                }
            }
        }
    })
}
