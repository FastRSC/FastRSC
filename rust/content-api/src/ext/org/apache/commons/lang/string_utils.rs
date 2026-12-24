#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `org.apache.commons.lang.StringUtils`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StringUtils(pub Handle);
handle!(StringUtils);
pub fn capitalize(cx: &Cx, _str: &str) -> Result<String> {
    crate::eng::ext::org::apache::commons::lang::string_utils::capitalize(cx, _str)
}
pub fn replace_chars(cx: &Cx, _str: &str, _search_char: char, _replace_char: char) -> Result<String> {
    crate::eng::ext::org::apache::commons::lang::string_utils::replace_chars(cx, _str, _search_char, _replace_char)
}
