//! `Option` (plugins/menu/Option.java), kept for `TaskPlugin`'s signature, as `Menu` is.

use crate::api::plugins::menu::option::{Option as MenuOption, OptionHooks};
use crate::cx::Cx;
use crate::fault::{Fault, Result};
use fastrsc_server::not_built::unreachable;
use std::rc::Rc;

/// `new Option(string)` (Option.java:8-10).
pub fn option_new_with(_cx: &Cx, _string: &str, _hooks: Rc<dyn OptionHooks>) -> Result<MenuOption> {
    Err(Fault::from(unreachable("no achievement is loaded (Server.java:427-429), so TaskPlugin makes no Menu option")))
}
