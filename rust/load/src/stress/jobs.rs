//! The stress client's jobs: hbj's `StressJobs` names, each made one of the generator's activities at the job's own
//! site (the tile its accounts were seeded at): gathering the job's rocks, trees, spots or flax, pickpocketing its
//! marks, processing at its station, standing about, or one of the raw stressors.

use crate::act::{Job, Recipe, Stressor};
use crate::atlas::{Atlas, Kind, Site, Target};
use crate::grid;
use crate::mix::{Activity, Plan};
use fastrsc_java::string::to_lower_case;
use fastrsc_world::WorldImage;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicI32;

/// Each job's site, as `StressMain -Dstress.printSites=true` prints them.
pub const SITES: [(&str, i32, i32); 44] = [
    ("hero", 548, 599),
    ("paladin", 609, 1548),
    ("shark-catherby", 406, 504),
    ("oil-catherby", 409, 503),
    ("shark-fishing-guild", 587, 496),
    ("oil-fishing-guild", 587, 505),
    ("guard-varrock", 140, 1395),
    ("fly-ardougne", 615, 542),
    ("net-lumbridge-swamp", 85, 718),
    ("flax-pick", 714, 503),
    ("flax-spin", 296, 578),
    ("flax", 693, 525),
    ("mine-iron", 617, 656),
    ("mine-copper", 73, 548),
    ("mine-tin", 162, 535),
    ("mine-iron-alkharid", 73, 591),
    ("mine-coal-trucks", 612, 460),
    ("mine-coal", 269, 3392),
    ("wc-willow", 507, 439),
    ("wc-oak", 511, 446),
    ("wc-maple", 519, 468),
    ("wc-yew", 517, 473),
    ("wc-magic", 522, 491),
    ("wc-normal-draynor", 200, 639),
    ("wc-oak-gnome", 705, 467),
    ("wc-draynor-fire", 201, 635),
    ("cook-shark-catherby", 432, 482),
    ("cook-lobster-guild", 583, 519),
    ("cook-swordfish-alkharid", 87, 684),
    ("cook-lobster-edgeville", 210, 448),
    ("smith-plate", 146, 511),
    ("smelt-iron", 84, 679),
    ("spam-delayed-ignore", 124, 652),
    ("crowd-digsite", 20, 526),
    ("crowd-khazard", 648, 632),
    ("crowd-lumbridge", 122, 650),
    ("spam-sleep", 220, 635),
    ("spam-sleep-bag", 222, 637),
    ("spam-chat", 132, 508),
    ("spam-global", 134, 510),
    ("spam-uniqueonline", 126, 646),
    ("spam-shop", 134, 641),
    ("sock-prelogin", 122, 650),
    ("sock-relogin", 122, 650),
];

/// How far from its site a job looks for what it works.
const REACH: i32 = 14;

/// The stressors' live intensities, by knob name (`spam-shop`, …), packets a tick.
#[derive(Default)]
pub struct Knobs {
    pub by_name: HashMap<String, Arc<AtomicI32>>,
}

impl Knobs {
    /// The knob `name`, made at `default` the first time.
    pub fn knob(&mut self, name: &str, default: i32) -> Arc<AtomicI32> {
        self.by_name.entry(name.to_string()).or_insert_with(|| Arc::new(AtomicI32::new(default))).clone()
    }
}

fn site_of(job: &str) -> Option<i32> {
    SITES.iter().find(|s| s.0 == job).map(|s| grid::pack(s.1, s.2))
}

fn near(a: i32, b: i32) -> bool {
    grid::chebyshev(a, b) <= REACH
}

fn item(image: &WorldImage, name: &str) -> i32 {
    image
        .definitions
        .items
        .iter()
        .position(|d| d.name.as_deref().is_some_and(|n| fastrsc_java::string::equals_ignore_case(n, name)))
        .map_or(-1, |i| i as i32)
}

/// The scenery within reach of `at` whose test passes, as targets of its `command`.
fn scenery(image: &WorldImage, at: i32, test: impl Fn(i32, &str) -> Option<(i32, i32)>) -> Vec<Target> {
    scenery_within(image, at, REACH, test)
}

fn scenery_within(
    image: &WorldImage,
    at: i32,
    reach: i32,
    test: impl Fn(i32, &str) -> Option<(i32, i32)>,
) -> Vec<Target> {
    let defs = &image.definitions;
    let mut out = Vec::new();
    for s in &image.spawns.scenery {
        if s.r#type != 0 {
            continue;
        }
        let tile = grid::pack(s.x, s.y);
        if grid::chebyshev(tile, at) > reach {
            continue;
        }
        let name =
            defs.game_objects.get(s.id as usize).and_then(|d| d.name.as_deref()).map_or(String::new(), to_lower_case);
        if let Some((command, level)) = test(s.id, &name) {
            out.push(Target { tile, id: s.id, command, level });
        }
    }
    out
}

/// What a job does, and where: its plan and its activity, or None for a job this client does not know.
pub fn job(atlas: &mut Atlas, knobs: &mut Knobs, name: &str) -> Option<(Plan, Job)> {
    let at = site_of(name)?;
    let image = atlas.image.clone();
    let defs = &image.definitions;
    let gather = |kind: Kind, targets: Vec<Target>| (kind, targets);
    let (activity, kind, targets, job) = if let Some(rest) = name.strip_prefix("mine-") {
        let levels: &[i32] = match rest {
            "copper" | "tin" => &[1],
            "iron" | "iron-alkharid" => &[15],
            "coal" => &[30, 55],
            "coal-trucks" => &[30],
            _ => &[],
        };
        let t = scenery(&image, at, |id, _| {
            defs.object_mining
                .get(&id)
                .filter(|m| m.ore_id > 0 && levels.contains(&m.required_lvl))
                .map(|m| (1, m.required_lvl))
        });
        let (k, t) = gather(Kind::Mine, t);
        (Activity::Mine, k, t, Job::Plan)
    } else if let Some(rest) = name.strip_prefix("wc-") {
        let level = match rest {
            "oak" | "oak-gnome" => 15,
            "willow" => 30,
            "maple" => 45,
            "yew" => 60,
            "magic" => 75,
            _ => 1,
        };
        let t = scenery(&image, at, |id, _| {
            defs.object_woodcutting.get(&id).filter(|w| w.required_level == level).map(|w| (1, w.required_level))
        });
        (Activity::Chop, Kind::Chop, t, Job::Plan)
    } else if name.starts_with("shark-")
        || name.starts_with("oil-")
        || name == "fly-ardougne"
        || name == "net-lumbridge-swamp"
    {
        let highest = name.starts_with("shark-") || name.starts_with("oil-");
        let t = scenery(&image, at, |id, _| {
            let spot = defs.object_fishing.get(&id)?;
            let mut best: Option<(i32, i32)> = None;
            for (c, s) in spot.iter().take(2).enumerate() {
                let level = s.defs.as_ref().map_or(1, |fs| fs.iter().map(|f| f.required_level).min().unwrap_or(1));
                let better = match best {
                    None => true,
                    Some((_, l)) => highest == (level > l),
                };
                if better {
                    best = Some((c as i32 + 1, level));
                }
            }
            best
        });
        (Activity::Fish, Kind::Fish, t, Job::Plan)
    } else if name == "flax" || name == "flax-pick" {
        let flax = |id: i32, n: &str| {
            let d = defs.game_objects.get(id as usize)?;
            (n == "flax" && d.command1.as_deref().is_some_and(|c| to_lower_case(c) == "pick")).then_some((1, 1))
        };
        // The ladder patch's seats stand a little way off its flax.
        let mut t = scenery(&image, at, flax);
        if t.is_empty() {
            t = scenery_within(&image, at, 3 * REACH, flax);
        }
        (Activity::Chop, Kind::Chop, t, Job::Plan)
    } else if matches!(name, "hero" | "paladin" | "guard-varrock") {
        let mark = match name {
            "hero" => "hero",
            "paladin" => "paladin",
            _ => "guard",
        };
        let mut t = Vec::new();
        for n in &image.spawns.npcs {
            let tile = grid::pack(n.start_x, n.start_y);
            let Some(d) = defs.npcs.get(n.id as usize) else { continue };
            if !near(tile, at) || d.name.as_deref().map(to_lower_case).as_deref() != Some(mark) {
                continue;
            }
            let pick = |c: &Option<String>| c.as_deref().is_some_and(|c| to_lower_case(c) == "pickpocket");
            let command = if pick(&d.command1) {
                1
            } else if pick(&d.command2) {
                2
            } else {
                continue;
            };
            if !t.iter().any(|x: &Target| x.id == n.id) {
                t.push(Target { tile, id: n.id, command, level: 1 });
            }
        }
        (Activity::Pickpocket, Kind::Pickpocket, t, Job::Plan)
    } else if let Some(recipe) = recipe(&image, name) {
        let station = recipe.station;
        (
            Activity::Idle,
            Kind::Town,
            vec![Target { tile: station, id: 0, command: 0, level: 1 }],
            Job::Process(Arc::new(recipe)),
        )
    } else if let Some(stressor) = stressor(name) {
        let (s, default) = stressor;
        let knob = knobs.knob(name, default);
        (Activity::Idle, Kind::Town, Vec::new(), Job::Spam(s, knob))
    } else if name.starts_with("crowd-") || name.starts_with("sock-") || name == "spam-global" {
        (Activity::Idle, Kind::Town, Vec::new(), Job::Idle(4))
    } else {
        return None;
    };
    if matches!(job, Job::Plan) && targets.is_empty() {
        return None;
    }
    let site: Site = atlas.job_site(kind, name, at, targets);
    Some((Plan { activity, kind, site: Arc::new(site), partner: -1 }, job))
}

/// A processing job's recipe: hbj's `StressJobs` stations, their input and the menu its use opens.
fn recipe(image: &WorldImage, name: &str) -> Option<Recipe> {
    let (station, input, per_pack, keep, menu): (i32, &str, i32, &[&str], &[&str]) = match name {
        "cook-shark-catherby" => (grid::pack(432, 480), "raw shark", 30, &[], &[]),
        "cook-lobster-guild" => (grid::pack(583, 520), "raw lobster", 30, &[], &[]),
        "cook-swordfish-alkharid" => (grid::pack(87, 685), "raw swordfish", 30, &[], &[]),
        "cook-lobster-edgeville" => (grid::pack(209, 448), "raw lobster", 30, &[], &[]),
        "smith-plate" => {
            (grid::pack(145, 512), "iron bar", 25, &["hammer"], &["make armour", "armour", "plate mail body"])
        }
        "smelt-iron" => (grid::pack(85, 679), "iron ore", 30, &[], &[]),
        "flax-spin" => (grid::pack(295, 579), "flax", 30, &[], &[]),
        _ => return None,
    };
    let input = item(image, input);
    if input < 0 {
        return None;
    }
    Some(Recipe {
        station,
        input,
        per_pack,
        keep: keep.iter().map(|k| item(image, k)).filter(|i| *i >= 0).collect(),
        menu: menu.iter().map(|m| m.to_string()).collect(),
    })
}

/// A raw stressor and its default intensity, packets a tick (the knobs of the 12k plans).
fn stressor(name: &str) -> Option<(Stressor, i32)> {
    Some(match name {
        "spam-delayed-ignore" => (Stressor::DelayedIgnore, 50),
        "spam-sleep" => (Stressor::Sleep, 2),
        "spam-sleep-bag" => (Stressor::SleepBag, 0),
        "spam-shop" => (Stressor::Shop, 2),
        "spam-chat" => (Stressor::Chat, 0),
        "spam-uniqueonline" => (Stressor::UniqueOnline, 0),
        _ => return None,
    })
}
