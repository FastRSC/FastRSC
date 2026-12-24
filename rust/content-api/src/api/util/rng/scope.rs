#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rng.Scope`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Scope(pub Handle);
handle!(Scope);
impl Scope {
    pub fn close(self, cx: &Cx) -> Result<()> {
        crate::eng::api::util::rng::scope::scope_close(cx, self)
    }
}
