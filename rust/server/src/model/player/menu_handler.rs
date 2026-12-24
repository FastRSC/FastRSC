//! An open option menu's listener.

use crate::fault::Fault;
use crate::model::GameWorld;

/// An open option menu's listener, upstream's `MenuOptionListener` as the reply handler calls it.
pub trait MenuHandler {
    /// The options shown, as the digest lists them: none for a null array, and none among them for a null option.
    fn options(&self) -> Option<Vec<Option<String>>>;

    /// The option's text, or none off the list (MenuOptionListener.java:22-27).
    fn option(&self, index: i32) -> Option<String>;

    /// The reply: `reply` is the option's text, "" for option 30, none for -1 (MenuReplyHandler.java:19-28).
    fn handle_reply(&mut self, world: &mut GameWorld, option: i32, reply: Option<&str>) -> Result<(), Fault>;

    /// Whether the menu is still the player's after a reply of -1: false for a listener whose reply drops it, as
    /// content's does (`Player.setOption(-1)`, Player.java:1382-1387).
    fn stays_after_cancel(&self) -> bool {
        true
    }
}
