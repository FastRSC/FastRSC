//! `openrsc.livemap.live`: the live feed of the bots and what they see, and the map's stream socket. The
//! application's parts it calls are traits: [`AnonymousView`], [`LiveRoster`], [`SeedHistory`], [`LiveOverlay`] and
//! [`StreamOps`].

pub mod bot_live_store;
pub mod detail_fanout;
pub mod live_feed;
pub mod live_seeder;
pub mod stream_handler;
pub mod world_pool;

pub use bot_live_store::BotLiveStore;
pub use detail_fanout::DetailFanout;
pub use live_feed::LiveFeed;
pub use live_seeder::LiveSeeder;
pub use stream_handler::StreamHandler;
pub use world_pool::WorldPool;

use std::sync::Arc;

use fastrsc_map::json::Node;

use crate::dto::BotLiveDto;
use crate::obj::Obj;
use crate::stream::{StreamClient, StreamRegistry};

/// One event of the map's stream, sent to a viewer as `{"e": event, "d": data}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub event: String,
    pub data: Obj,
}

/// What a viewer who has not logged in is shown of the bots: the application decides, the feed applies it.
pub trait AnonymousView: Send + Sync {
    /// Whether an anonymous viewer is sent this bot, and what it sees.
    fn shows(&self, bot: &BotLiveDto) -> bool;

    /// Whether an anonymous viewer may watch the bot of this name for its detail.
    fn shows_detail(&self, username: &str) -> bool;
}

/// History a viewer is sent right after the bots, whose new entries are broadcast as they come, such as chat.
pub trait SeedHistory: Send + Sync {
    /// Holds `client`'s frames ([`StreamClient::hold`]) inside the lock new entries are broadcast under, so that none
    /// is lost or sent twice, and returns the history events for a viewer of that kind.
    fn hold_and_take(&self, client: &Arc<StreamClient>, authed: bool) -> Vec<Frame>;
}

/// Events the live feed carries beyond the bots and the world, such as markers the application draws on the map. Both
/// methods are called under the feed's stream lock, so a viewer's seed is always the base of the next change it is
/// sent.
pub trait LiveOverlay: Send + Sync {
    /// Broadcasts what changed; called at the world's cadence on the feed's flush thread.
    fn flush(&self, registry: &StreamRegistry, now_ms: i64);

    /// The events a viewer of that kind is seeded with, in order.
    fn seed(&self, authed: bool) -> Vec<Frame>;
}

/// Ops an application adds to the map's stream, and what it hears of each viewer.
pub trait StreamOps: Send + Sync {
    /// Handles `op`; false when it is not one of the application's. An error is the Java method's exception.
    fn handle(&self, client: &Arc<StreamClient>, op: &str, msg: &Node) -> Result<bool, String>;

    /// The viewer watches `bot` now (none for none) in place of `previous`.
    fn watching(&self, client: &Arc<StreamClient>, previous: Option<&str>, bot: Option<&str>);

    /// The viewer's socket closed while it watched `bot`.
    fn closed(&self, client: &Arc<StreamClient>, bot: Option<&str>);
}

/// The bots the live feed shows, as the application knows them, online or not.
pub trait LiveRoster: Send + Sync {
    /// The bots a viewer of that kind is seeded with, in the order it is sent them.
    fn usernames(&self, authed: bool) -> Vec<String>;

    /// The record of a bot in [`LiveRoster::usernames`] that no tick has parked one for; none once it is gone.
    fn unparked(&self, username: &str) -> Option<BotLiveDto>;

    /// Called on the feed's flush thread before each flush, to park what changed outside the bots' ticks.
    fn before_flush(&self, _store: &BotLiveStore) {}
}
