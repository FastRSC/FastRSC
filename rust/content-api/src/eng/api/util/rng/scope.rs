use crate::api::util::rng::scope::Scope;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result};

/// Scope.java: the stream the scope replaced is drawn on again.
pub fn scope_close(cx: &Cx, this: Scope) -> Result<()> {
    if !handles::is(this.0, Tag::Scope) {
        return Err(Fault::null());
    }
    cx.content().scoped.set(handles::stream_of(this.0));
    Ok(())
}
