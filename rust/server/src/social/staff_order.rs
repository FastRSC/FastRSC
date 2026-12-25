//! A staff command's change that every world of a deployment takes (`StaffOrder`): the IP sanctions' orders, which the
//! packet filter makes and applies.

/// A ban (`mute` false) or mute of `host` made, lifted (`until` 0) or made for good (-1) on a world; else its end in
/// wall ms. `version` is the kind's version of the change in the store, 0 for a change that has none yet; `world` the
/// world that made the change, 0 for none known. Every world of the deployment takes it,
/// a deliberate deviation (design §2, D-ip-sanctions-shared).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IpSanctioned {
    pub mute: bool,
    pub host: String,
    pub until: i64,
    pub list: Listed,
    pub version: i64,
    pub world: i32,
}

/// What a change did to the list kept for good, upstream's file (RSCPacketFilter.java:212, :228).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    Added,
    Removed,
    Untouched,
}

/// `clearAllIpBans` or `clearAllIpMutes` on another world (RSCPacketFilter.java:716-743): every IP ban, or mute,
/// forgotten in memory, the list kept for good left as it is. `version` as [`IpSanctioned`]'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IpSanctionsCleared {
    pub mute: bool,
    pub version: i64,
}

/// `reloadIpBans` or `reloadIpMutes` on another world (RSCPacketFilter.java:142-154). `version` as
/// [`IpSanctioned`]'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IpSanctionsReloaded {
    pub mute: bool,
    pub version: i64,
}

/// A character registered or made at its first login on another world, of the realm named: the row a staff lookup
/// by name finds in upstream's players table from then on (MySqlGameDatabase.java:605-660), for this world's staff
/// index, which holds every identity of the deployment (docs/account-changes.md §4.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterMade {
    pub id: i64,
    pub username: String,
    pub group_id: i32,
    pub login_ip: String,
    pub creation_ip: String,
    pub login_date: i64,
    pub total_level: i32,
    pub realm: String,
}

/// A chat filter list changed by a word command's sync on another world, or by the admin module
/// (`syncBadwordsToDisk` and the rest, MessageFilter.java:406-431), which upstream's one world reads at its next
/// reload: a deliberate deviation (design §2, D-filter-words-shared), every world of the deployment takes it.
/// `removed`: the words taken off, each once for each time it was; `added`: the words put on, in the list's order;
/// `version`: the kind's version the store gave the change, which orders it among the kind's changes by commit;
/// `world`: the world that made the change, 0 for the admin module and a data root's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterWordsChanged {
    pub kind: crate::player::word_filter::Kind,
    pub removed: Vec<String>,
    pub added: Vec<String>,
    pub version: i64,
    pub world: i32,
}

/// A session a change read: the world holding it and the epoch it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub world: i32,
    pub epoch: i64,
}

/// An account change committed (docs/account-changes.md §4.3): the account's state after it, which every world
/// takes into its indexes and the world holding the player into its play when it is later than what it holds;
/// `previous_name` the name it had before when the change renamed it, else none. `held_world` and `held_epoch` are
/// the session the change read, 0 when it read none: that world alone, and only while its player holds that epoch,
/// unregisters it with `kick` and tells it `lines`, and with `unregister_later`, a `::kick`'s, unregisters it again
/// a second later should it still be there, as upstream's "Manual Unregister Player" event does
/// (Moderator.java:1057-1068). With `log_out`, a logout its own user asked for elsewhere, the kick is no kick: an
/// ordinary logout request, then the connection closed. `world` made the change, 0 for the account tools.
/// `also_kicked` are the name's other sessions, each of which, with `kick`, its world unregisters too, told
/// nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountChanged {
    pub state: crate::persist::character_store::AccountState,
    pub previous_name: Option<String>,
    pub held_world: i32,
    pub held_epoch: i64,
    pub kick: bool,
    pub lines: Vec<String>,
    pub world: i32,
    pub unregister_later: bool,
    pub log_out: bool,
    pub also_kicked: Vec<Held>,
}

impl AccountChanged {
    /// The change as the world holding `s`, one of `also_kicked`, takes it: kicked, told nothing.
    pub fn kicked_at(&self, s: Held) -> AccountChanged {
        AccountChanged {
            state: self.state.clone(),
            previous_name: self.previous_name.clone(),
            held_world: s.world,
            held_epoch: s.epoch,
            kick: true,
            lines: Vec::new(),
            world: self.world,
            unregister_later: false,
            log_out: self.log_out,
            also_kicked: Vec::new(),
        }
    }
}

/// A rename of an account whose session another world held (docs/account-changes.md §4.9): that world, while its
/// player holds `held_epoch`, tells it `lines` and renames it after its final save, as upstream's world renames its
/// own player (Moderator.java:605-617, PlayerService.java:102-105), then tells `issuer`, the staff member who asked
/// for it, that it is made; an empty issuer, the account tools', is told nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameParked {
    pub rename: crate::persist::character_store::Rename,
    pub held_world: i32,
    pub held_epoch: i64,
    pub lines: Vec<String>,
    pub issuer: String,
}

/// `lines` for the player named `username`, on whichever world holds it: what upstream's world tells a staff member
/// once a change it asked for is made later (UsernameChange.java:79-81), on a world that may not be the staff
/// member's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub username: String,
    pub lines: Vec<String>,
}

/// A staff member's delete of a listing of the realm's auction house from the website (docs/staff-pages.md), for
/// world `world` alone, which makes it at its next tick boundary as its in-game "[Staff] Delete Item" makes one
/// (`Market.staffDelete`), as `issuer_name` of `issuer_group`; refused when the listing's version is no longer
/// `version`. Made once whatever the deliveries: the removal's transaction marks the request made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuctionDelete {
    pub request_id: String,
    pub world: i32,
    pub issuer_name: String,
    pub issuer_group: i32,
    pub auction: i32,
    pub version: i32,
}

/// A staff member's edit of a character from the website (docs/staff-edits.md §4), for world `world` alone: while
/// its player of the character holds the session at `epoch`, the world makes `edit` at its next tick boundary,
/// unless the issuer's group no longer holds the edit's capability under this world's rules or the player is of a
/// staff group at or above it; the edit is made once whatever the deliveries, and marked made in the save that
/// stores it.
///
/// `request_id` is the edit's id, the page's; `attempt` the post's number, which the world's answer names;
/// `issuer_group` the issuer's group as the website read it with the edit; `own` whether the character is of the
/// issuer's own user, whose rank never protects it from the issuer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterEdit {
    pub request_id: String,
    pub attempt: i32,
    pub world: i32,
    pub epoch: i64,
    pub character_id: i64,
    pub username: String,
    pub issuer_name: String,
    pub issuer_group: i32,
    pub own: bool,
    pub edit: crate::staff::staff_edit::StaffEdit,
}

/// The orders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaffOrder {
    CharacterMade(CharacterMade),
    IpSanctioned(IpSanctioned),
    IpSanctionsCleared(IpSanctionsCleared),
    IpSanctionsReloaded(IpSanctionsReloaded),
    FilterWordsChanged(FilterWordsChanged),
    AccountChanged(AccountChanged),
    RenameParked(RenameParked),
    Told(Told),
    AuctionDelete(AuctionDelete),
    CharacterEdit(CharacterEdit),
}
