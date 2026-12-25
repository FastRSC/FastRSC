//! `openrsc.bot.render.Overhead`: what the client draws over a player or NPC (mudclient.java:6762-6853): the line over
//! its head (`message`, none for none), the item of its action bubble (`bubble_item`, -1 for none), its hits bar
//! (`health_step`, the bar's green steps of 30, -1 for none), the damage of the hit splat on it (`damage`, -1 for
//! none) and a player's skull (`skull`, 0 for none, 1 the skull, 2 the skull in red). The skull shows while no action
//! bubble does.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overhead {
    pub message: Option<String>,
    pub bubble_item: i32,
    pub health_step: i32,
    pub damage: i32,
    pub skull: i32,
}

impl Overhead {
    /// `Overhead.NONE`.
    pub fn none() -> Overhead {
        Overhead { message: None, bubble_item: -1, health_step: -1, damage: -1, skull: 0 }
    }

    /// Without a skull.
    pub fn new(message: Option<String>, bubble_item: i32, health_step: i32, damage: i32) -> Overhead {
        Overhead { message, bubble_item, health_step, damage, skull: 0 }
    }
}
