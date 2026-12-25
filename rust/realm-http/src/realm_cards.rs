//! What the worlds' endpoint reads of the realms' 3D cards (`RealmCard3d`, `card3d/*`, `RealmShot`) ([`RealmCards`]),
//! and their static part, the frame clock. Until a [`RealmCards`] is given the endpoint, no realm has a card, no frame
//! and no view.

use std::sync::Arc;

use fastrsc_http::Site;

pub use fastrsc_map::realm_card::{FRAME_MS, HEIGHT, WIDTH, frame};

/// Where the 3D map shows a frame of a realm's card: `world` the world its crowd is of, `x, z` the tile the map's
/// camera looks at on floor `floor`, `zoom` the tiles the card shows top to bottom, and the card's angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub world: i32,
    pub x: f64,
    pub z: f64,
    pub floor: i32,
    pub zoom: f64,
    pub yaw: f64,
    pub pitch: f64,
}

/// `RealmCard3d` as the worlds' endpoint reads it.
pub trait RealmCards: Send + Sync {
    /// The realm's frame now; none while it has no 3D card.
    fn frame_now(&self, key: &str) -> Option<i64>;

    /// The 3D map's view of frame `n` of the realm's card; none while it has no 3D card or no world. Fails as
    /// RealmCard3d.java:105-118 throws: a ground the renderer could not read (`standAt`, line 396).
    fn map_view(&self, key: &str, n: i64) -> Result<Option<MapView>, String>;

    /// Whether the realm has a 3D card: its inputs are there and were read.
    fn has(&self, key: &str) -> bool;

    /// Registers the cards' routes, in their order.
    fn routes(self: Arc<Self>, site: &mut Site) -> Result<(), String>;
}
