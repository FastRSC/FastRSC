//! `java.time.LocalDate`: a calendar day, as `World.today` makes one.

use crate::cx::Cx;
use crate::ext::java::time::local_date::LocalDate;
use crate::fault::Result;
use fastrsc_server::calendar::Date;

/// A day on the content heap.
pub(crate) fn of(cx: &Cx, d: Date) -> LocalDate {
    cx.content().heap.alloc(d)
}

fn date(cx: &Cx, this: LocalDate) -> Result<Date> {
    Ok(*cx.content().heap.get::<Date>(this.0)?)
}

/// `getYear`: an int, as `LocalDate` holds it.
pub fn local_date_get_year(cx: &Cx, this: LocalDate) -> Result<i32> {
    Ok(date(cx, this)?.year as i32)
}

pub fn local_date_get_month_value(cx: &Cx, this: LocalDate) -> Result<i32> {
    Ok(date(cx, this)?.month as i32)
}

pub fn local_date_get_day_of_month(cx: &Cx, this: LocalDate) -> Result<i32> {
    Ok(date(cx, this)?.day as i32)
}
