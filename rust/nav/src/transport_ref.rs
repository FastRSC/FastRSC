//! `openrsc.nav.TransportRef`.

/// Something a [`crate::nav_policy::NavPolicy`] can price or prohibit by key. A registry transport constant is one,
/// standing for every arm of it; a door constant also hands out an [`Arm`] for each direction.
pub trait TransportRef {
    /// The key the policy stores: the constant's name, or `CONSTANT#arm` for one arm. Equal refs give equal keys.
    fn key(&self) -> String;
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Arm {
    pub key: String,
}

impl TransportRef for Arm {
    fn key(&self) -> String {
        self.key.clone()
    }
}
