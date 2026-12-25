//! `Main`: `bench --jar <deployment jar or binary> --data-root <dir> --out <dir> [--realms
//! radium=uranium.conf:1,kimchi=rsccoleslaw.conf:5] [--players 2000] [--rate 4] [--crowding 1.0] [--mix fight=22,mine=11,…]
//! [--settle 60] [--window 120] [--windows 1] [--server-cpus 6-9] [--server-heap 5g] [--server-jvm "<flags>"]
//! [--pg-shared-buffers 1GB] [--memory-limit bytes] [--guests <name>,… [--guest-at x,y]] [--hold-file <file> [--still-file
//! <file>]] [--reference-jar <jar>] [--rsa <dir>] [--one-process true] [--deployment-extra <file>]`, then its report;
//! `--one-process true` runs every realm's worlds in one server process, `--deployment-extra` appends the file's lines to
//! its deployment file (every option takes a value). The worlds boot on a data root the bench
//! assembles from the corpora's embedded jar (`--reference-jar`, else `fastrsc-corpus/jars/`'s) with the login pair in
//! `--rsa` (else a fresh one), `--data-root`'s other files linked beside it; `report <out dir>` alone; or `atlas <data
//! root> <conf>`, the sites a realm's players use. Leading `-Dkey=value` arguments are the tool's system properties.

use crate::atlas::Atlas;
use crate::bench::{self, Bench};
use crate::client::nano_time;
use crate::error::{Error, Res};
use crate::grid;
use crate::jformat;
use crate::report;
use fastrsc_world::WorldImage;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub fn main(args: Vec<String>) -> Res<i32> {
    let args = crate::props::take(args);
    if args.is_empty() {
        eprintln!(
            "usage: bench --jar <deployment jar> --data-root <dir> --out <dir> [options] | report <dir> | atlas <root> <conf>"
        );
        return Ok(2);
    }
    let mut opts: HashMap<String, String> = HashMap::new();
    let mut positional: Vec<String> = Vec::new();
    let mut order: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if let Some(k) = args[i].strip_prefix("--") {
            if !order.iter().any(|o| o == k) {
                order.push(k.to_string());
            }
            if i + 1 < args.len() {
                opts.insert(k.to_string(), args[i + 1].clone());
                i += 1;
            } else {
                opts.insert(k.to_string(), "true".into());
            }
        } else {
            positional.push(args[i].clone());
        }
        i += 1;
    }
    bench::OPTION_ORDER.set(order).expect("the options once");
    let first = |what: &str| positional.first().cloned().ok_or_else(|| Error(format!("{what} needs a directory")));
    match args[0].as_str() {
        "bench" => {
            let out = opts.get("out").cloned();
            Bench::new(opts)?.run()?;
            report(Path::new(&out.expect("an out directory the bench was given")))?;
        }
        "report" => report(Path::new(&first("report")?))?,
        "atlas" => {
            if positional.len() < 2 {
                return Err(Error("atlas <root> <conf>".into()));
            }
            atlas(Path::new(&positional[0]), &positional[1])?;
        }
        "persist" => crate::persist_bench::main(&opts, positional.first().map(String::as_str))?,
        other => return Err(Error(other.to_string())),
    }
    Ok(0)
}

fn report(dir: &Path) -> Res<()> {
    let r = report::run(&std::path::absolute(dir)?)?;
    std::fs::write(dir.join("report.md"), &r)?;
    println!("{r}");
    Ok(())
}

fn atlas(root: &Path, conf: &str) -> Res<()> {
    let config = bench::config(root, conf)?;
    let t0 = nano_time();
    let a = Atlas::new(Arc::new(WorldImage::build(root, &config)?));
    println!("built in {} ms", (nano_time() - t0) / 1_000_000);
    print!("{}", a.summary());
    for (kind, sites) in &a.sites {
        println!("{}:", kind.name());
        for s in sites.iter().take(12) {
            let mut ids: Vec<i32> = Vec::new();
            for t in &s.targets {
                if !ids.contains(&t.id) && ids.len() < 6 {
                    ids.push(t.id);
                }
            }
            let bank = if s.bank_tile < 0 {
                "-".to_string()
            } else {
                format!(
                    "{},{} in {}/{} wp",
                    grid::x(s.bank_tile),
                    grid::y(s.bank_tile),
                    s.rank,
                    s.to_bank.as_ref().map_or(0, Vec::len)
                )
            };
            println!(
                "  {} start {},{} targets {} ids {} bank {bank}",
                s.name,
                grid::x(s.start),
                grid::y(s.start),
                s.targets.len(),
                jformat::list(&ids)
            );
        }
    }
    Ok(())
}
