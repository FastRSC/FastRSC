//! `fastrsc.server.social.ClanOp`: one change to the clans, as data, so it can cross to every world: what upstream's
//! `Clan` and `ClanManager` methods change (content/clan/Clan.java, ClanManager.java), and a line of clan chat,
//! which changes nothing but goes the same way so it keeps its order among them.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClanOp {
    /// `InterfaceOptionHandler`'s create (InterfaceOptionHandler.java:388-400): a clan led by its maker; `clan` is
    /// the id the maker's world gave it.
    Create { clan: i32, name: String, tag: String, leader: String },
    /// `Clan.addPlayer` once the clan has a leader (Clan.java:27-51), with the joiner's group and the icon it chose
    /// (`::set_icon`, -1 for none), from which the line it sends every member takes its icon (`getIcon`,
    /// Clan.java:155).
    Join { clan: i32, username: String, group: i32, preferred_icon: i32 },
    /// `Clan.removePlayer(username)` (Clan.java:53-80): a leave or a kick, the name as the caller gave it.
    Leave { clan: i32, username: String },
    /// `Clan.updateRankPlayer(actor, username, rank)` past its tests (Clan.java:82-116).
    Rank { clan: i32, actor: String, username: String, rank: i32 },
    /// `CLAN_SETTINGS` past its tests (InterfaceOptionHandler.java:477-509): a setting past 2 changes none.
    Settings { clan: i32, actor: String, setting: i32, state: i32 },
    /// `Clan.messageChat(player, string)` (Clan.java:151-158): the sender's name, group and chosen icon (-1 for
    /// none), which its icon is taken from, and the line.
    Chat { clan: i32, from: String, from_group: i32, from_preferred_icon: i32, text: String },
}

impl ClanOp {
    /// The clan the op is about.
    pub fn clan(&self) -> i32 {
        match self {
            ClanOp::Create { clan, .. }
            | ClanOp::Join { clan, .. }
            | ClanOp::Leave { clan, .. }
            | ClanOp::Rank { clan, .. }
            | ClanOp::Settings { clan, .. }
            | ClanOp::Chat { clan, .. } => *clan,
        }
    }
}
