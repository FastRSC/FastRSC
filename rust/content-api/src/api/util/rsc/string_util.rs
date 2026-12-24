#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.StringUtil`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StringUtil(pub Handle);
handle!(StringUtil);
pub fn convert_long_to_short_duration(cx: &Cx, _time: i64, _use_seconds: bool) -> Result<String> {
    crate::eng::api::util::rsc::string_util::convert_long_to_short_duration(cx, _time, _use_seconds)
}
pub fn convert_to_title_case(cx: &Cx, _text: Option<&str>) -> Result<Option<String>> {
    crate::eng::api::util::rsc::string_util::convert_to_title_case(cx, _text)
}
pub fn is_i_pv4_address(cx: &Cx, _input: Option<&str>) -> Result<bool> {
    crate::eng::api::util::rsc::string_util::is_i_pv4_address(cx, _input)
}
pub fn is_i_pv6_address(cx: &Cx, _input: Option<&str>) -> Result<bool> {
    crate::eng::api::util::rsc::string_util::is_i_pv6_address(cx, _input)
}
