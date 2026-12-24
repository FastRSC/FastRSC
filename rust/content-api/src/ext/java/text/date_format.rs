#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.text.DateFormat`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DateFormat(pub Handle);
handle!(DateFormat);
impl DateFormat {
    pub fn format(self, cx: &Cx, _arg0: Obj) -> Result<String> {
        crate::eng::ext::java::text::date_format::date_format_format(cx, self, _arg0)
    }
}
pub fn get_instance(cx: &Cx) -> Result<DateFormat> {
    crate::eng::ext::java::text::date_format::get_instance(cx)
}
