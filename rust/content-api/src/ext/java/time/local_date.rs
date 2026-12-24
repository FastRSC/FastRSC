#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.time.LocalDate`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LocalDate(pub Handle);
handle!(LocalDate);
impl LocalDate {
    pub fn get_day_of_month(self, cx: &Cx) -> Result<i32> {
        crate::eng::ext::java::time::local_date::local_date_get_day_of_month(cx, self)
    }
    pub fn get_month_value(self, cx: &Cx) -> Result<i32> {
        crate::eng::ext::java::time::local_date::local_date_get_month_value(cx, self)
    }
    pub fn get_year(self, cx: &Cx) -> Result<i32> {
        crate::eng::ext::java::time::local_date::local_date_get_year(cx, self)
    }
}
