//! `openrsc.nav.transports.spec.TransportDef`, and the registry each constant belongs to.

use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::Spec;
use crate::transport::Transport;
use crate::transport_ref::TransportRef;
use crate::transports::all_transports;

/// The registry enums of `openrsc.nav.transports`, each the Java class a constant is declared in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Registry {
    Webs,
    Vines,
    Levers,
    SpiritTreeRoutes,
    NpcRoutes,
    FlameWalls,
    JungleTrees,
    QuestObstacles,
    SpecialCrossings,
    TeleportSpellRoutes,
    LadderSpecials,
    Climbs,
    AgilityObstacles,
    SceneryCrossings,
    WallCrossings,
    MenuDoors,
    ItemTeleports,
    SpecialDoor,
    ItemUses,
    Portals,
}

/// One declared transport: a constant of a registry enum. Its [`TransportDef::name`] is unique across every registry
/// and is the key that addresses all of its transports.
pub trait TransportDef: Send + Sync {
    fn name(&self) -> &'static str;

    fn spec(&self) -> Spec;

    /// The registry enum that declares it.
    fn registry(&self) -> Registry;

    /// This constant's transports in `env`, each named by the key that addresses it alone.
    fn expand(&self, env: &ServerData) -> Vec<Box<dyn Transport>> {
        let spec = self.spec();
        let arms = spec.expand(env, self.name());
        if spec.named_by_placement() {
            all_transports::named_by_placement(self.name(), arms)
        } else {
            all_transports::named(self.name(), arms)
        }
    }
}

impl<T: TransportDef + ?Sized> TransportRef for T {
    fn key(&self) -> String {
        self.name().to_string()
    }
}

/// A registry enum whose constants each carry only a spec: the enum, its `VALUES` in declaration order, and its
/// [`TransportDef`], each spec built once.
///
/// ```ignore
/// registry_enum! {
///     /// Docs.
///     pub enum Climbs: Registry::Climbs {
///         CLIMB => every_climb(),
///     }
/// }
/// ```
#[macro_export]
macro_rules! registry_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident : $registry:path {
            $( $(#[$vmeta:meta])* $variant:ident => $spec:expr ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $vis enum $name {
            $( $(#[$vmeta])* $variant ),*
        }

        impl $name {
            pub const VALUES: &'static [$name] = &[$($name::$variant),*];

            fn specs() -> &'static [$crate::transports::spec::transport_spec::Spec] {
                static SPECS: std::sync::OnceLock<Vec<$crate::transports::spec::transport_spec::Spec>> =
                    std::sync::OnceLock::new();
                SPECS.get_or_init(|| vec![$($spec),*])
            }
        }

        impl $crate::transports::spec::transport_def::TransportDef for $name {
            fn name(&self) -> &'static str {
                match self {
                    $($name::$variant => stringify!($variant)),*
                }
            }

            fn spec(&self) -> $crate::transports::spec::transport_spec::Spec {
                $name::specs()[*self as usize].clone()
            }

            fn registry(&self) -> $crate::transports::spec::transport_def::Registry {
                $registry
            }
        }
    };
}
