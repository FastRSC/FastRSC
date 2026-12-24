#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.staff.StaffRules.Capability`.
java_enum!(StaffRulesCapability {
    SEARCH,
    ACCOUNT,
    HISTORY,
    REPORTS,
    WORLDS,
    LOGS_CHAT,
    AUDIT_OWN,
    CHARACTER,
    MANAGE_FILTER,
    LOGS_PLAY,
    SESSIONS,
    SEE_PRIVATE,
    AUDIT_ALL,
    USERS,
    VIEW_AS,
    MANAGE_RANKS,
    BAN,
    MUTE,
    KICK,
    BAN_RELATED,
    IP_SANCTIONS,
    EDIT_ITEMS,
    FORCE_EQUIP,
    SPAWN_ITEMS,
    EDIT_STATS,
    EDIT_LOCATION,
    EDIT_FATIGUE,
    EDIT_QUESTS,
    EDIT_CACHE,
    AUCTION
});
