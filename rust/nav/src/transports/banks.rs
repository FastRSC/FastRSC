//! `Banks`: the bank stops the engine plans through: one [`BankSite`] per bank location but [`NO_STOP`], its tile a
//! reachable tile beside a banker (or a bank chest). A bank some worlds lack, such as a custom world's guild chest, is
//! a bank only on the worlds that have it, so planning asks for one world's banks; [`all`] is every bank stop of every
//! world.

use std::sync::{Arc, OnceLock};

use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::geometry::{Area, Dest, Point};
use fastrsc_game_data::server_data::ServerData;

use crate::bank_site::BankSite;

/// A stop's cost in deci-ticks: the walk up to the banker, the dialogue and the withdraw.
const DEFAULT_COST: i32 = 80;

/// The banks no stop is planned to. McGrubor's chest opens only through him, he talks to one player at a time, and
/// `::b` is refused in the guild, outside every bank area, so a crowd queues on him (WoodcuttingGuild.java:136,
/// NpcTalkTo.java:62 and RegularPlayer.java:108 at df86308af).
pub const NO_STOP: &[Location] = &[Location::BankWoodcuttingGuild];

fn stops() -> &'static [Location] {
    static STOPS: OnceLock<Vec<Location>> = OnceLock::new();
    STOPS.get_or_init(|| Location::banks().iter().copied().filter(|l| !NO_STOP.contains(l)).collect())
}

/// Every bank stop of every world. One list, which every world with all of them shares: the engine caches its cluster
/// graph by the bank list's identity, so two engines over one world share one graph.
pub fn all() -> &'static Arc<Vec<BankSite>> {
    &every().banks
}

/// One world's banks, their tiles and any of them as one goal.
pub struct World {
    pub banks: Arc<Vec<BankSite>>,
    pub tiles: Arc<Vec<Point>>,
    pub any: Dest,
}

impl World {
    fn of(banks: Arc<Vec<BankSite>>) -> World {
        let tiles: Vec<Point> = banks.iter().map(|b| b.tile).collect();
        let areas: Vec<Area> = tiles.iter().map(|&p| Area::Point(p)).collect();
        World { banks, tiles: Arc::new(tiles), any: Dest::any_of(&areas) }
    }
}

fn every() -> &'static Arc<World> {
    static EVERY: OnceLock<Arc<World>> = OnceLock::new();
    EVERY.get_or_init(|| {
        let all = stops()
            .iter()
            .map(|&l| BankSite::new(l.label(), l.point(), cost_for(l)).expect("a valid default cost"))
            .collect();
        Arc::new(World::of(Arc::new(all)))
    })
}

/// Kept per world, as Java's weak map keyed by the world keeps it.
struct Kept(Arc<World>);

fn world(data: &ServerData) -> Arc<World> {
    Arc::clone(
        &data
            .kept(|w| {
                let here: Vec<Location> = stops().iter().copied().filter(|l| l.exists_in(w)).collect();
                if here.len() == stops().len() {
                    return Kept(Arc::clone(every()));
                }
                let banks = all().iter().filter(|b| here.iter().any(|l| l.label() == b.name)).cloned().collect();
                Kept(Arc::new(World::of(Arc::new(banks))))
            })
            .0,
    )
}

/// The banks `data` has, in [`all`]'s order. The same list instance for every call with one world. Thread-safe.
pub fn on(data: &ServerData) -> Arc<Vec<BankSite>> {
    Arc::clone(&world(data).banks)
}

/// The tiles of [`on`], in its order.
pub fn tiles(data: &ServerData) -> Arc<Vec<Point>> {
    Arc::clone(&world(data).tiles)
}

/// Any bank of [`on`] as one goal: whichever tile is cheapest to reach.
pub fn any(data: &ServerData) -> Dest {
    world(data).any.clone()
}

/// `bank`'s site, whether or not a given world has it; an error when `bank` is not a bank, or is one of [`NO_STOP`].
pub fn of(bank: Location) -> Result<&'static BankSite, String> {
    all().iter().find(|b| b.name == bank.label()).ok_or_else(|| format!("{bank:?} is no bank stop"))
}

fn cost_for(_bank: Location) -> i32 {
    DEFAULT_COST
}
