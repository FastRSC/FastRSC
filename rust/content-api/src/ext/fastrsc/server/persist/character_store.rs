#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.persist.CharacterStore.AccountState`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CharacterStoreAccountState(pub Handle);
handle!(CharacterStoreAccountState);
impl CharacterStoreAccountState {
    pub fn rank(self, cx: &Cx) -> Result<i32> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_account_state_rank(cx, self)
    }
    pub fn username(self, cx: &Cx) -> Result<String> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_account_state_username(cx, self)
    }
}

/// `fastrsc.server.persist.CharacterStore.ChangeOutcome`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CharacterStoreChangeOutcome(pub Handle);
handle!(CharacterStoreChangeOutcome);
impl CharacterStoreChangeOutcome {
    pub fn before(self, cx: &Cx) -> Result<CharacterStoreAccountState> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_change_outcome_before(cx, self)
    }
    pub fn changed(self, cx: &Cx) -> Result<CharacterStoreChanged> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_change_outcome_changed(cx, self)
    }
    pub fn state(self, cx: &Cx) -> Result<Option<CharacterStoreAccountState>> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_change_outcome_state(cx, self)
    }
}

/// `fastrsc.server.persist.CharacterStore.Changed`.
java_enum!(CharacterStoreChanged { MADE, REFUSED, NOT_HELD, NO_ACCOUNT });

/// `fastrsc.server.persist.CharacterStore.Flag`.
java_enum!(CharacterStoreFlag { MUTE_EXPIRES, GLOBAL_MUTE, SHADOW_MUTE, MAP_HIDDEN });

/// `fastrsc.server.persist.CharacterStore.FlagChange`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CharacterStoreFlagChange(pub Handle);
handle!(CharacterStoreFlagChange);
impl CharacterStoreFlagChange {
    pub fn new(
        cx: &Cx,
        _flag: CharacterStoreFlag,
        _value: Obj,
        _mode: CharacterStoreFlagMode,
    ) -> Result<CharacterStoreFlagChange> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_flag_change_new(
            cx, _flag, _value, _mode,
        )
    }
}

/// `fastrsc.server.persist.CharacterStore.FlagMode`.
java_enum!(CharacterStoreFlagMode { SET, UPDATE, SET_IF });

/// `fastrsc.server.persist.CharacterStore.Rename`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CharacterStoreRename(pub Handle);
handle!(CharacterStoreRename);
impl CharacterStoreRename {
    pub fn old_name(self, cx: &Cx) -> Result<String> {
        crate::eng::ext::fastrsc::server::persist::character_store::character_store_rename_old_name(cx, self)
    }
}

/// `fastrsc.server.persist.CharacterStore.Renamed`.
java_enum!(CharacterStoreRenamed { MADE, PARKED, HELD, STALE, TAKEN, GONE });

/// `fastrsc.server.persist.CharacterStore.AccountChange`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CharacterStoreAccountChange(pub Handle);
handle!(CharacterStoreAccountChange);
