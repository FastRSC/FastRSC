//! `fastrsc.server.social.Notice`: what one player's socials do to players elsewhere, as data: each is applied by
//! the world the receiving player is on.

/// A change a player made to the name's socials, for the name's sessions in the other realms, which make it too
/// (`Backbone.twins`): the friends, the ignores and the privacy settings are the name's, the same in every realm.
/// A deliberate deviation (design §2, D-socials-every-realm).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocialChange {
    /// `name` added as a friend, its former name `former_name`.
    FriendAdded {
        hash: i64,
        name: String,
        former_name: String,
    },
    FriendRemoved {
        hash: i64,
    },
    /// One more listing of `hash` on the ignore list.
    IgnoreAdded {
        hash: i64,
        former_hash: i64,
    },
    /// A delayed ignore's listing, which comes off at `expires`, wall time in ms.
    DelayedIgnoreAdded {
        hash: i64,
        expires: i64,
    },
    /// One listing of `hash` taken off the ignore list.
    IgnoreRemoved {
        hash: i64,
    },
    /// Privacy setting `setting` (0 chat, 1 private messages, 2 trade, 3 duel) set to `value`.
    PrivacyChanged {
        setting: i32,
        value: i32,
    },
}

/// Which worlds a [`Notice::GlobalMessage`] reaches besides the sender's. Only `Global` exists; a realm chat would
/// be another value that reaches only the sender's realm, and a world chat one that never leaves its world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Every world of every realm (design §8).
    Global,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// `World.registerPlayer`'s `alertOfLogin` to every player (World.java:680-682).
    LoggedIn {
        username_hash: i64,
    },
    /// `PlayerSaveRequest.updateFriendsLists`' `alertOfLogout` to every player (PlayerSaveRequest.java:75-79), once
    /// the player has left the world list, so it reads as offline.
    LoggedOut {
        username_hash: i64,
        username: String,
        former_name: String,
    },
    /// `PlayerSettings.setPrivacySetting(PRIVACY_BLOCK_PRIVATE_MESSAGES)`: a friend update to every player who has
    /// this one as a friend but the one at `index` (PlayerSettings.java:57-63). The index is the player's own
    /// server index, or upstream's default 0 for a player still loading.
    PrivateBlockChanged {
        username_hash: i64,
        username: String,
        former_name: String,
        index: i32,
    },
    /// `ActionSender.sendFriendUpdate(to, about, name, formerName)`: the recipient's world works out the status. A
    /// remove carries no name.
    FriendUpdate {
        about: i64,
        name: Option<String>,
        former_name: Option<String>,
    },
    /// `ActionSender.sendPrivateMessageReceived(to, sender, message, false)`, counted by
    /// `Backbone.nextPrivateMessage`: the sender's icon for each kind of client (ActionSender.java:1318) and its
    /// world's number (:1297).
    PrivateMessage {
        from: i64,
        from_name: String,
        from_icon: i32,
        message: String,
        from_icon_authentic: i32,
        from_world: i32,
    },
    /// `World.addGlobalMessage`'s line (World.java:1081-1112, FriendHandler.java:177-185) from a player of another
    /// world: queued by every world of its channel that has the global friend, and shown in that world's
    /// global-message phase as its own would be. The sender's name, group and chosen icon (`::set_icon`, -1 for
    /// none) are as its own world had them. `other_realm` is not on the wire: the receiving world sets it for a
    /// line from a world of another realm.
    GlobalMessage {
        channel: Channel,
        from: i64,
        from_name: String,
        from_group: i32,
        from_preferred_icon: i32,
        message: String,
        other_realm: bool,
    },
    Socials {
        username_hash: i64,
        change: SocialChange,
    },
}

impl Notice {
    /// `Wire.subject`: the player a notice is about: who logged in or out, changed a setting, or sent the message.
    pub fn subject(&self) -> i64 {
        match self {
            Notice::LoggedIn { username_hash }
            | Notice::LoggedOut { username_hash, .. }
            | Notice::PrivateBlockChanged { username_hash, .. }
            | Notice::Socials { username_hash, .. } => *username_hash,
            Notice::FriendUpdate { about, .. } => *about,
            Notice::PrivateMessage { from, .. } | Notice::GlobalMessage { from, .. } => *from,
        }
    }
}
