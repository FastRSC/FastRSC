//! `Mix`: who does what where: each account's activity, drawn from the mix's weights, and its site, drawn from that
//! activity's sites with weight `(rank + 1)^-crowding`, rank 0 being the site nearest a bank. Crowding 0 spreads
//! players evenly over every site of the map; 1 and above gathers most of them at the few sites by the busiest banks,
//! as a full world's do. Traders come in pairs on one bank; idlers stand at the townsfolk's spawns.

use crate::atlas::{Atlas, Kind, Site};
use crate::grid;
use fastrsc_java::SplittableRandom;
use fastrsc_java::decimal::parse_double;
use fastrsc_java::regex::split;
use fastrsc_java::string::{to_upper_case, trim};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Activity {
    Mine,
    Chop,
    Fish,
    Stall,
    Pickpocket,
    Fight,
    Talk,
    Trade,
    Wander,
    Idle,
}

impl Activity {
    pub const ALL: [Activity; 10] = [
        Activity::Mine,
        Activity::Chop,
        Activity::Fish,
        Activity::Stall,
        Activity::Pickpocket,
        Activity::Fight,
        Activity::Talk,
        Activity::Trade,
        Activity::Wander,
        Activity::Idle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Activity::Mine => "MINE",
            Activity::Chop => "CHOP",
            Activity::Fish => "FISH",
            Activity::Stall => "STALL",
            Activity::Pickpocket => "PICKPOCKET",
            Activity::Fight => "FIGHT",
            Activity::Talk => "TALK",
            Activity::Trade => "TRADE",
            Activity::Wander => "WANDER",
            Activity::Idle => "IDLE",
        }
    }

    /// `Activity.valueOf(name)`, which throws on an unknown name.
    pub fn value_of(name: &str) -> Activity {
        Activity::ALL
            .into_iter()
            .find(|a| a.name() == name)
            .unwrap_or_else(|| panic!("No enum constant fastrsc.load.Mix.Activity.{name}"))
    }
}

/// One account's plan: its activity, its site, and for a trader its partner's account number.
#[derive(Clone, Debug)]
pub struct Plan {
    pub activity: Activity,
    pub kind: Kind,
    pub site: Arc<Site>,
    pub partner: i32,
}

/// Shaped on the live worlds the bot's recordings show (a sample of Uranium's and Coleslaw's evenings): most players
/// stand still at rocks, fishing spots and thieving marks or about the banks, one in five walks, under one in a
/// hundred fights at a time.
pub const DEFAULT: &str = "mine=20,fish=12,pickpocket=12,stall=4,chop=7,fight=8,talk=4,trade=4,wander=7,idle=22";

pub struct Mix {
    /// In the order the spec names them, a later repeat replacing the weight in place (a `LinkedHashMap`).
    weights: Vec<(Activity, f64)>,
    crowding: f64,
    atlas: Arc<Atlas>,
    idle_homes: OnceLock<Vec<Arc<Site>>>,
}

impl Mix {
    pub fn new(spec: &str, crowding: f64, atlas: Arc<Atlas>) -> Mix {
        let mut weights: Vec<(Activity, f64)> = Vec::new();
        for part in split(spec, ",", 0).expect("a split") {
            let kv = split(trim(part), "=", 0).expect("a split");
            let a = Activity::value_of(&to_upper_case(trim(kv[0])));
            let w = parse_double(trim(kv.get(1).expect("a weight"))).unwrap_or_else(|e| panic!("{e}"));
            match weights.iter_mut().find(|e| e.0 == a) {
                Some(e) => e.1 = w,
                None => weights.push((a, w)),
            }
        }
        Mix { weights, crowding, atlas, idle_homes: OnceLock::new() }
    }

    /// Plans for accounts 0 to `count - 1`, the same for the same seed.
    pub fn plans(&self, count: i32, seed: i64) -> Vec<Plan> {
        let mut r = SplittableRandom::new(seed);
        let mut total = 0.0;
        for (_, w) in &self.weights {
            total += w;
        }
        let count = count.max(0) as usize;
        let mut out: Vec<Plan> = Vec::new();
        while out.len() < count {
            let mut pick = r.next_double() * total;
            let mut a = None;
            for (k, w) in &self.weights {
                pick -= w;
                if pick < 0.0 {
                    a = Some(*k);
                    break;
                }
            }
            let a = a.unwrap_or(Activity::Idle);
            let kind = kind(a);
            let empty = Vec::new();
            let sites = if a == Activity::Idle { self.homes() } else { self.atlas.sites_of(kind).unwrap_or(&empty) };
            if sites.is_empty() {
                continue;
            }
            let site = sites[self.draw(sites.len() as i32, &mut r) as usize].clone();
            if a == Activity::Trade {
                if out.len() + 1 >= count {
                    continue;
                }
                let me = out.len() as i32;
                out.push(Plan { activity: a, kind, site: site.clone(), partner: me + 1 });
                out.push(Plan { activity: a, kind, site, partner: me });
            } else {
                out.push(Plan { activity: a, kind, site, partner: -1 });
            }
        }
        out
    }

    /// The idle crowd's sites: the townsfolk's tiles, in the bank-rank order of their town.
    fn homes(&self) -> &Vec<Arc<Site>> {
        self.idle_homes.get_or_init(|| {
            let towns = &self.atlas.towns;
            let mut hs = self.atlas.homes.clone();
            hs.sort_by_key(|&h| {
                let mut best = i32::MAX;
                for (i, t) in towns.iter().enumerate() {
                    if grid::chebyshev(h, t.start) < 24 {
                        best = best.min(i as i32);
                    }
                }
                best
            });
            let mut out = Vec::new();
            for h in hs {
                out.push(Arc::new(Site {
                    kind: Kind::Town,
                    name: format!("home@{},{}", grid::x(h), grid::y(h)),
                    start: h,
                    targets: Vec::new(),
                    bank_tile: -1,
                    to_bank: None,
                    from_bank: None,
                    rank: out.len() as i32,
                }));
            }
            out
        })
    }

    /// A site index, weighted `(rank + 1)^-crowding`.
    fn draw(&self, n: i32, r: &mut SplittableRandom) -> i32 {
        if self.crowding == 0.0 {
            return r.next_int_bound(n);
        }
        let mut total = 0.0;
        for i in 0..n {
            total += java_pow(f64::from(i + 1), -self.crowding);
        }
        let mut pick = r.next_double() * total;
        for i in 0..n {
            pick -= java_pow(f64::from(i + 1), -self.crowding);
            if pick < 0.0 {
                return i;
            }
        }
        n - 1
    }
}

/// `Math.pow` over a positive integer and a negative exponent; `tests/mix.rs` holds it to the JDK's values.
pub fn java_pow(a: f64, b: f64) -> f64 {
    a.powf(b)
}

pub fn kind(a: Activity) -> Kind {
    match a {
        Activity::Mine => Kind::Mine,
        Activity::Chop => Kind::Chop,
        Activity::Fish => Kind::Fish,
        Activity::Stall => Kind::Stall,
        Activity::Pickpocket => Kind::Pickpocket,
        Activity::Fight => Kind::Fight,
        Activity::Talk => Kind::Talk,
        Activity::Trade | Activity::Wander | Activity::Idle => Kind::Town,
    }
}

/// How the plans fall: per activity, its accounts, the sites used and the largest site's count.
pub fn summary(plans: &[Plan]) -> String {
    let mut by: Vec<(Activity, Vec<(String, i32)>)> = Vec::new();
    for p in plans {
        let i = match by.iter().position(|e| e.0 == p.activity) {
            Some(i) => i,
            None => {
                by.push((p.activity, Vec::new()));
                by.len() - 1
            }
        };
        let sites = &mut by[i].1;
        match sites.iter_mut().find(|e| e.0 == p.site.name) {
            Some(e) => e.1 += 1,
            None => sites.push((p.site.name.clone(), 1)),
        }
    }
    let mut b = String::new();
    for (a, sites) in &by {
        let mut total = 0;
        let mut max = 0;
        for (_, v) in sites {
            total += v;
            max = max.max(*v);
        }
        b.push_str(&format!("{}: {} accounts on {} sites, the busiest {}\n", a.name(), total, sites.len(), max));
    }
    b
}
