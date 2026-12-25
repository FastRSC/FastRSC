//! `openrsc.nav.transports.spec.TransportSpec`.

use std::fmt::Debug;
use std::sync::Arc;

use fastrsc_game_data::server_data::ServerData;

use crate::transport::{AsAny, Transport};

/// What a registry constant declares: a mechanic and its placement, before any world is consulted. Whatever the world
/// decides, such as which entry tiles are walkable or whether the object is placed at all, is derived in
/// [`TransportSpec::expand`].
///
/// Java's sealed interface permits `Bespoke`, `CutBoundary`, `CutScenery`, `NpcTalk`, `ObjectTeleport`,
/// `SceneryObstacle`, `ClimbScenery`, `SpellTeleport`, `WallTeleport`, `SceneryCrossing`, `WallCrossing`, `MenuDoor`,
/// `ItemRub`, `ItemUse`, `OperateItem`, `ScriptedClimb`, `AnyPlacement`, `AnyWallPlacement`, `AnyObstacle`,
/// `EveryPlacement`, `Door`, `OnlyIn` and `ByWorld`: the structs of this module's siblings, told apart with
/// [`AsAny`].
pub trait TransportSpec: AsAny + Debug + Send + Sync {
    /// The transports this declaration makes in `env`: any number, none where the world lacks what it names. `id` is
    /// the declaring constant's name, which addresses every one of them in a cost override.
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>>;

    /// Whether this expands every placement of an object the world loads, so that its transports are named by
    /// placement (`AllTransports::named_by_placement`).
    fn named_by_placement(&self) -> bool {
        false
    }
}

/// A declaration, shared.
pub type Spec = Arc<dyn TransportSpec>;

/// `spec instanceof T`.
pub fn downcast<T: TransportSpec>(spec: &Spec) -> Option<&T> {
    (**spec).as_any().downcast_ref::<T>()
}
