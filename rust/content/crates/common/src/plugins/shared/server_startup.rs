// Translated from fastrsc/content/plugins/shared/ServerStartup.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::plugins::triggers::startup_trigger::StartupTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ServerStartup {
    me: Weak<ServerStartup>,
}
impl ServerStartup {
    pub fn new(cx: &Cx) -> Result<Rc<ServerStartup>> {
        Ok(Rc::new_cyclic(|me| ServerStartup { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ServerStartup> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl StartupTrigger for ServerStartup {
    fn on_startup<'a>(&'a self, cx: &'a Cx) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // nothing to do here
        })
    }
    fn block_startup(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
}
