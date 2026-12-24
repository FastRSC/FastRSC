//! `fastrsc.server.social.Peer`: a player online somewhere in the deployment, as another player's socials read it:
//! what upstream reads off the other `Player` when it decides a friend's status, a private message's delivery or a
//! privacy change's reach (ActionSender.java:575-590, GameStateUpdater.java:1331-1346). On the player's own world
//! it is the player itself; across worlds, the presence the backbone replicates.

use crate::model::{GameWorld, PlayerId};
use std::rc::Rc;

/// A world of the deployment (`Backbone.World`): its number, unique across the deployment, and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub number: i32,
    pub name: String,
}

/// A player of another world as its backbone replicates it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub username_hash: i64,
    pub username: String,
    /// `getFormerName`: "" for an account never renamed.
    pub former_name: String,
    /// `PRIVACY_BLOCK_PRIVATE_MESSAGES` as a custom client sets it: 0 none, 1 non-friends, 2 all.
    pub block_private: i32,
    pub friends: Vec<i64>,
    pub ignores: Vec<i64>,
    pub is_mod: bool,
    pub has_elevated_privileges: bool,
    /// `Player.getIcon`, which a private message from it carries (Player.java:3519-3560).
    pub icon: i32,
    /// Its server index on its own world.
    pub index: i32,
    pub world: World,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Peer {
    /// This world's own player (`Friends.peer`).
    Here(PlayerId),
    Elsewhere(Rc<Presence>),
}

impl Peer {
    pub fn username_hash(&self, world: &GameWorld) -> i64 {
        match self {
            Peer::Here(p) => world.player(*p).username_hash,
            Peer::Elsewhere(o) => o.username_hash,
        }
    }

    pub fn username(&self, world: &GameWorld) -> String {
        match self {
            Peer::Here(p) => world.player(*p).username.clone(),
            Peer::Elsewhere(o) => o.username.clone(),
        }
    }

    pub fn former_name(&self, world: &GameWorld) -> String {
        match self {
            Peer::Here(p) => world.player(*p).former_name.clone(),
            Peer::Elsewhere(o) => o.former_name.clone(),
        }
    }

    pub fn block_private(&self, world: &GameWorld) -> i32 {
        match self {
            Peer::Here(p) => {
                let player = world.player(*p);
                player.privacy_setting(1, player.profile.custom_privacy_options)
            }
            Peer::Elsewhere(o) => o.block_private,
        }
    }

    /// `getSocial().isFriendsWith`.
    pub fn friends_with(&self, world: &GameWorld, username_hash: i64) -> bool {
        match self {
            Peer::Here(p) => world.player(*p).friends.contains_key(&username_hash),
            Peer::Elsewhere(o) => o.friends.contains(&username_hash),
        }
    }

    /// `getSocial().isIgnoring`.
    pub fn ignoring(&self, world: &GameWorld, username_hash: i64) -> bool {
        match self {
            Peer::Here(p) => world.player(*p).ignores.contains(username_hash),
            Peer::Elsewhere(o) => o.ignores.contains(&username_hash),
        }
    }

    pub fn is_mod(&self, world: &GameWorld) -> bool {
        match self {
            Peer::Here(p) => world.player(*p).is_mod(),
            Peer::Elsewhere(o) => o.is_mod,
        }
    }

    pub fn has_elevated_privileges(&self, world: &GameWorld) -> bool {
        match self {
            Peer::Here(p) => world.player(*p).has_elevated_privileges(),
            Peer::Elsewhere(o) => o.has_elevated_privileges,
        }
    }

    /// `getIndex`: its server index on its own world.
    pub fn index(&self, world: &GameWorld) -> i32 {
        match self {
            Peer::Here(p) => world.player(*p).index,
            Peer::Elsewhere(o) => o.index,
        }
    }

    /// The world it is on, when that is another world of the deployment; none on the reader's own world. A
    /// friend's status names it: its number to every client, its name to the custom client too (design §8).
    pub fn world(&self) -> Option<&World> {
        match self {
            Peer::Here(_) => None,
            Peer::Elsewhere(o) => Some(&o.world),
        }
    }
}
