//! `Crowd`: the load generator's players on a deployment another process runs and kills (the soak,
//! docs/item-integrity.md §14.7): `crowd --db <jdbc url> --data-root <dir> --worlds <number>=<realm>:<conf>:<port>,…
//! [--players 20] [--seed 1] [--mix …] [--crowding 1.3] [--rate 2]`. Each world's accounts are seeded into the database as
//! the bench seeds them, then its clients log in at the rate and play until the standard input closes, each from a
//! loopback address of its own (`127.<10 + world>.*`); a world that dies and comes back on its port is logged into again,
//! as a lost connection always is. Every 30 s, as play ends and once its clients are stopped, a line per world: its
//! clients online, logins, refusals by code, connections lost, errors.

use crate::atlas::Atlas;
use crate::bench;
use crate::client::{Client, nano_time};
use crate::error::{Error, Res};
use crate::jformat;
use crate::kit::Kit;
use crate::mix::{self, Mix, Plan};
use crate::population::{Population, Rules};
use crate::seed;
use fastrsc_server::persist::character_row::CharacterRow;
use fastrsc_world::WorldImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

struct Realm {
    rules: Arc<Rules>,
    kit: Kit,
    mix: Mix,
}

/// One world of `--worlds`: its accounts' plans and rows.
pub struct World {
    pub number: i32,
    pub realm: String,
    pub port: u16,
    rules: Arc<Rules>,
    pub plans: Vec<Plan>,
    pub rows: Vec<CharacterRow>,
}

fn parse_double(s: &str) -> Res<f64> {
    fastrsc_java::decimal::parse_double(s).map_err(|e| Error(format!("{e:?}: {s}")))
}

/// The options, `--key value` pairs.
pub fn options(args: &[String]) -> HashMap<String, String> {
    let mut opts: HashMap<String, String> = HashMap::new();
    let mut i = 0;
    while i + 1 < args.len() {
        opts.insert(args[i].strip_prefix("--").unwrap_or(&args[i]).to_string(), args[i + 1].clone());
        i += 2;
    }
    opts
}

fn get(opts: &HashMap<String, String>, k: &str, d: &str) -> String {
    opts.get(k).cloned().unwrap_or_else(|| d.to_string())
}

pub fn players(opts: &HashMap<String, String>) -> Res<i32> {
    Ok(get(opts, "players", "20").parse()?)
}

pub fn seed(opts: &HashMap<String, String>) -> Res<i64> {
    Ok(get(opts, "seed", "1").parse()?)
}

pub fn root(opts: &HashMap<String, String>) -> Res<PathBuf> {
    Ok(PathBuf::from(opts.get("data-root").ok_or_else(|| Error("--data-root is required".into()))?))
}

/// Each world's plans and rows, a realm's atlas, kit and rules built once per conf.
pub fn worlds(opts: &HashMap<String, String>) -> Res<Vec<World>> {
    let root = root(opts)?;
    let players = players(opts)?;
    let seed = seed(opts)?;
    let crowding = parse_double(&get(opts, "crowding", "1.3"))?;
    let mix_spec = get(opts, "mix", mix::DEFAULT);
    let hash = bench::password_hash()?;
    let mut by_conf: HashMap<String, Arc<Realm>> = HashMap::new();
    let mut worlds: Vec<World> = Vec::new();
    let specs = opts.get("worlds").ok_or_else(|| Error("--worlds is required".into()))?;
    for spec in fastrsc_java::string::split(specs, ',') {
        let p = fastrsc_java::regex::split(fastrsc_java::string::trim(spec), "[=:]", 0)
            .map_err(|e| Error(format!("{e:?}")))?;
        let number: i32 = p[0].parse()?;
        let conf = p[2].to_string();
        let r = match by_conf.get(&conf) {
            Some(r) => r.clone(),
            None => {
                let config = bench::config(&root, &conf)?;
                let image = Arc::new(WorldImage::build(&root, &config)?);
                let atlas = Arc::new(Atlas::new(image.clone()));
                let (rules, kit) = bench::rules(&image, &config, atlas.clone());
                let r = Arc::new(Realm { rules: Arc::new(rules), kit, mix: Mix::new(&mix_spec, crowding, atlas) });
                by_conf.insert(conf.clone(), r.clone());
                r
            }
        };
        let plans = r.mix.plans(players, seed.wrapping_mul(31).wrapping_add(i64::from(number)));
        let mut rows = Vec::new();
        for i in 0..players {
            let row_seed = seed
                .wrapping_mul(1_000_003)
                .wrapping_add(i64::from(number).wrapping_mul(10_007))
                .wrapping_add(i64::from(i));
            rows.push(r.kit.row(&bench::account(number, i), &hash, &plans[i as usize], row_seed));
        }
        worlds.push(World {
            number,
            realm: p[1].to_string(),
            port: p[3].parse()?,
            rules: r.rules.clone(),
            plans,
            rows,
        });
    }
    Ok(worlds)
}

/// Each world's population, its clients logging in at the rate from their own loopback addresses.
pub fn play(opts: &HashMap<String, String>, worlds: &[World]) -> Res<Vec<Arc<Population>>> {
    let players = players(opts)?;
    let seed = seed(opts)?;
    let rate = parse_double(&get(opts, "rate", "2"))?;
    let keys = fastrsc_prelogin::rsa::RsaKeys::load(&root(opts)?).map_err(Error)?;
    let mut pops: Vec<Arc<Population>> = Vec::new();
    for w in worlds {
        let pop = Arc::new(Population::new(
            "127.0.0.1",
            w.port,
            bench::PASSWORD,
            10010,
            keys.exponent.clone(),
            keys.modulus.clone(),
            Rules::clone_of(&w.rules),
            Some(format!("127.{}", 10 + w.number)),
        ));
        pops.push(pop.clone());
        let number = w.number;
        let plans = w.plans.clone();
        let levels: Vec<Vec<i32>> = w.rows.iter().map(|r| r.max_level.clone()).collect();
        std::thread::Builder::new().name(format!("crowd ramp {number}")).spawn(move || {
            let start = nano_time();
            let mut i = 0;
            while i < players && !pop.stopping() {
                let c = Client::new(
                    &pop,
                    &bench::account(number, i),
                    i,
                    plans[i as usize].clone(),
                    levels[i as usize].clone(),
                    seed + i64::from(i),
                );
                pop.add(c);
                let wait = (start + (f64::from(i + 1) * 1e9 / rate) as i64 - nano_time()) / 1_000_000;
                if wait > 0 {
                    std::thread::sleep(Duration::from_millis(wait as u64));
                }
                i += 1;
            }
        })?;
    }
    Ok(pops)
}

pub fn main(args: &[String]) -> Res<()> {
    let opts = options(args);
    let url = opts.get("db").ok_or_else(|| Error("--db is required".into()))?.clone();
    let worlds = worlds(&opts)?;
    let accounts: Vec<seed::Accounts> =
        worlds.iter().map(|w| seed::Accounts { realm: w.realm.clone(), rows: w.rows.clone() }).collect();
    seed::postgres(&url, "postgres", &accounts, 2)?;
    println!("crowd: seeded {} accounts on each of {} worlds", players(&opts)?, worlds.len());
    let pops = play(&opts, &worlds)?;
    let (stop, stopped) = mpsc::channel::<()>();
    let status_pops = pops.clone();
    let status = std::thread::Builder::new().name("crowd status".into()).spawn(move || {
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(Duration::from_secs(30)) {
            print("", &status_pops);
        }
    })?;
    // The soak keeps the pipe open while the crowd is wanted.
    std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink())?;
    drop(stop);
    status.join().expect("the status thread");
    print("playing, ", &pops);
    for p in &pops {
        p.stop(20_000);
    }
    print("stopped, ", &pops);
    Ok(())
}

pub fn print(when: &str, pops: &[Arc<Population>]) {
    for (n, p) in pops.iter().enumerate() {
        println!(
            "crowd: {when}world {} port {}: online {} of {}, logins {}, refused {}, unanswered {}, lost {}, errors {}",
            n + 1,
            p.port,
            p.online(),
            p.started(),
            p.logins.load(Ordering::SeqCst),
            jformat::map(p.refusals()),
            p.unanswered.load(Ordering::SeqCst),
            p.disconnects.load(Ordering::SeqCst),
            p.errors.load(Ordering::SeqCst)
        );
    }
}
