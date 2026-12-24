#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.Date`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Date(pub Handle);
handle!(Date);
impl Date {
    pub fn new(cx: &Cx, _arg0: i64) -> Result<Date> {
        crate::eng::ext::java::util::date::date_new(cx, _arg0)
    }
    pub fn to_string(self, cx: &Cx) -> Result<String> {
        crate::eng::ext::java::util::date::date_to_string(cx, self)
    }
}
