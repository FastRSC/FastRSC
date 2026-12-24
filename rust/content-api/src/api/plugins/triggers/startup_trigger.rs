#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.StartupTrigger`.
pub trait StartupTrigger {
    ///
    /// Called when the server starts up
    ///
    fn on_startup<'a>(&'a self, cx: &'a Cx) -> ScriptFuture<'a, ()>;
    fn block_startup(&self, cx: &Cx) -> Result<bool>;
}
