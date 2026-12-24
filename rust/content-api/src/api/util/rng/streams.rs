use crate::api::util::rng::purpose::Purpose;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rng.Streams`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Streams(pub Handle);
handle!(Streams);
pub fn mining_gem(cx: &Cx) -> Result<Purpose> {
    crate::eng::api::util::rng::streams::mining_gem(cx)
}
pub fn tongues(cx: &Cx) -> Result<Purpose> {
    crate::eng::api::util::rng::streams::tongues(cx)
}
