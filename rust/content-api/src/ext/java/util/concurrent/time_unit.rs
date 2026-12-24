#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.concurrent.TimeUnit`.
java_enum!(TimeUnit { NANOSECONDS, MICROSECONDS, MILLISECONDS, SECONDS, MINUTES, HOURS, DAYS });
impl TimeUnit {
    pub fn to_millis(self, cx: &Cx, _arg0: i64) -> Result<i64> {
        crate::eng::ext::java::util::concurrent::time_unit::time_unit_to_millis(cx, self, _arg0)
    }
}
