//! What the engine holds of a plugin: the object, and it again under each trigger it implements. The generated
//! `triggers` module declares the traits and the `Triggers` struct.

pub use crate::api::plugins::triggers::Triggers;
use std::any::Any;
use std::rc::Rc;

/// A plugin made for one world.
pub struct Plugin {
    /// Its Java class name: the registry's key, and the order plugins are asked in.
    pub name: &'static str,
    pub triggers: Triggers,
    pub instance: Rc<dyn Any>,
    /// The plugin as what the world registers of it when it is loaded (PluginHandler.java:82-114): a minigame, a
    /// quest, a registrar, a shop plugin.
    pub mini_game: Option<Rc<dyn crate::api::plugins::mini_game_interface::MiniGameInterface>>,
    pub quest: Option<Rc<dyn crate::api::plugins::quest_interface::QuestInterface>>,
    pub registrar: Option<Rc<dyn crate::api::plugins::abstract_registrar::AbstractRegistrar>>,
    pub shop: Option<Rc<dyn crate::api::plugins::abstract_shop::AbstractShop>>,
    /// The plugin as what runs a resumable crossing on at a login.
    pub resumer: Option<Rc<dyn crate::api::content::resumable_crossings::Resumer>>,
}
