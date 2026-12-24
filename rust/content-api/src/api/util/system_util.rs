#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.SystemUtil`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SystemUtil(pub Handle);
handle!(SystemUtil);
pub fn is_embedded(cx: &Cx) -> Result<bool> {
    crate::eng::api::util::system_util::is_embedded(cx)
}
