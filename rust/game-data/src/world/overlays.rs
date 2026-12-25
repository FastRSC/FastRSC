//! `Overlays`: the two collision overlays of one view of the world. A [`CollisionMap`](super::CollisionMap) method
//! taking this reads the layer its question needs: walking reads [`walk_overlay`](Overlays::walk_overlay), reach and
//! line of sight read [`los_overlay`](Overlays::los_overlay). A layer of none reads the landscape as built.

use std::fmt;

use super::LocalOverlay;

pub trait Overlays {
    /// Edges as a walk reads them: a door the route may open on its way is not a wall.
    fn walk_overlay(&self) -> Option<&dyn LocalOverlay>;

    /// Edges as the server's collision has them, every closed door a wall.
    fn los_overlay(&self) -> Option<&dyn LocalOverlay>;
}

/// `Overlays.NONE`: no view, both layers none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoOverlays;

pub const NONE: NoOverlays = NoOverlays;

impl Overlays for NoOverlays {
    fn walk_overlay(&self) -> Option<&dyn LocalOverlay> {
        None
    }

    fn los_overlay(&self) -> Option<&dyn LocalOverlay> {
        None
    }
}

impl fmt::Display for NoOverlays {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Overlays.NONE")
    }
}
