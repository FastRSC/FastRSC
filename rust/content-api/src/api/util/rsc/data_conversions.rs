use crate::ext::java::util::random::Random;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.DataConversions`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DataConversions(pub Handle);
handle!(DataConversions);
pub fn date_format(cx: &Cx, _l: i64) -> Result<String> {
    crate::eng::api::util::rsc::data_conversions::date_format(cx, _l)
}
pub fn get_date_from_msec(cx: &Cx, _diff_m_sec: i64) -> Result<String> {
    crate::eng::api::util::rsc::data_conversions::get_date_from_msec(cx, _diff_m_sec)
}
pub fn get_random(cx: &Cx) -> Result<Option<Random>> {
    crate::eng::api::util::rsc::data_conversions::get_random(cx)
}
pub fn hash_to_username(cx: &Cx, _l: i64) -> Result<String> {
    crate::pure::hash_to_username(cx, _l)
}
pub fn in_array(cx: &Cx, _haystack: Option<Arr<i32>>, _needle: i32) -> Result<bool> {
    crate::pure::in_array(cx, &nn(&_haystack)?, _needle)
}
pub fn number_format(cx: &Cx, _i: i32) -> Result<String> {
    crate::eng::api::util::rsc::data_conversions::number_format(cx, _i)
}
pub fn parse_boolean(cx: &Cx, _str: Option<&str>) -> Result<bool> {
    crate::pure::parse_boolean(cx, nn(&_str)?)
}
pub fn random(cx: &Cx, _low: i32, _high: i32) -> Result<i32> {
    crate::eng::api::util::rsc::data_conversions::random(cx, _low, _high)
}
pub fn random_double(cx: &Cx) -> Result<f64> {
    crate::eng::api::util::rsc::data_conversions::random_double(cx)
}
pub fn round_up(cx: &Cx, _val: f64) -> Result<i32> {
    crate::pure::round_up(cx, _val)
}
pub fn speak_tongues(cx: &Cx, _common_tongue: &str) -> Result<String> {
    crate::eng::api::util::rsc::data_conversions::speak_tongues(cx, _common_tongue)
}
pub fn strip_bad_characters(cx: &Cx, _value: &str) -> Result<String> {
    crate::eng::api::util::rsc::data_conversions::strip_bad_characters(cx, _value)
}
pub fn upper_case_all_first(cx: &Cx, _value: &str) -> Result<String> {
    crate::eng::api::util::rsc::data_conversions::upper_case_all_first(cx, _value)
}
pub fn username_to_hash(cx: &Cx, _s: Option<&str>) -> Result<i64> {
    crate::eng::api::util::rsc::data_conversions::username_to_hash(cx, _s)
}
