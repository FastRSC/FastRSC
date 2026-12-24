#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.menu.Option`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Option(pub Handle);
handle!(Option);
impl Option {
    pub fn new_with(cx: &Cx, _string: &str, _hooks: Rc<dyn OptionHooks>) -> Result<Option> {
        crate::eng::api::plugins::menu::option::option_new_with(cx, _string, _hooks)
    }
}
/// What an anonymous class of `Option` overrides; `this` is the object made.
pub trait OptionHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn action(&self, cx: &Cx, this: Option) -> Result<()>;
}
