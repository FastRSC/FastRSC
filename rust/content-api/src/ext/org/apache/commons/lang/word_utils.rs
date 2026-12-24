#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `org.apache.commons.lang.WordUtils`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct WordUtils(pub Handle);
handle!(WordUtils);
pub fn capitalize(cx: &Cx, _str: &str) -> Result<String> {
    crate::eng::ext::org::apache::commons::lang::word_utils::capitalize(cx, _str)
}
