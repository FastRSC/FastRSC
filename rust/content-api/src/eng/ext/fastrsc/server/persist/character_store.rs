//! `fastrsc.server.persist.CharacterStore`'s records as content holds them (CharacterStore.java:351-352, :696,
//! :761-765, :775-776, :809-814): each a value the engine's store takes or answers, kept on content's heap.

use crate::cx::Cx;
use crate::ext::fastrsc::server::persist::character_store::{
    CharacterStoreAccountChange, CharacterStoreAccountState, CharacterStoreChangeOutcome, CharacterStoreChanged,
    CharacterStoreFlag, CharacterStoreFlagChange, CharacterStoreFlagMode, CharacterStoreRename, CharacterStoreRenamed,
};
use crate::fault::{Fault, Result};
use crate::handle::{HandleType, Obj};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_store::{
    AccountChange, AccountState, ChangeOutcome, Changed, Flag, FlagChange, FlagMode, Rename, Renamed,
};
use std::rc::Rc;

/// A record's value on the heap, as the facade type `F` names it.
fn of<F: HandleType + 'static, V: 'static>(cx: &Cx, value: V) -> F {
    cx.content().heap.alloc::<F, V>(value)
}

fn get<V: 'static>(cx: &Cx, h: impl HandleType) -> Result<Rc<V>> {
    cx.content().heap.get::<V>(h.handle())
}

pub(crate) fn account_change(cx: &Cx, change: AccountChange) -> CharacterStoreAccountChange {
    of(cx, change)
}

pub(crate) fn account_change_of(cx: &Cx, h: CharacterStoreAccountChange) -> Result<Rc<AccountChange>> {
    get(cx, h)
}

pub(crate) fn outcome(cx: &Cx, o: ChangeOutcome) -> CharacterStoreChangeOutcome {
    of(cx, o)
}

pub(crate) fn outcome_of(cx: &Cx, h: CharacterStoreChangeOutcome) -> Result<Rc<ChangeOutcome>> {
    get(cx, h)
}

pub(crate) fn rename(cx: &Cx, r: Rename) -> CharacterStoreRename {
    of(cx, r)
}

pub(crate) fn rename_of(cx: &Cx, h: CharacterStoreRename) -> Result<Rc<Rename>> {
    get(cx, h)
}

pub(crate) fn flag_change_of(cx: &Cx, h: CharacterStoreFlagChange) -> Result<Rc<FlagChange>> {
    get(cx, h)
}

/// `Renamed` as content's enum names it.
pub(crate) fn renamed(o: Renamed) -> CharacterStoreRenamed {
    match o {
        Renamed::Made => CharacterStoreRenamed::MADE,
        Renamed::Parked => CharacterStoreRenamed::PARKED,
        Renamed::Held => CharacterStoreRenamed::HELD,
        Renamed::Stale => CharacterStoreRenamed::STALE,
        Renamed::Taken => CharacterStoreRenamed::TAKEN,
        Renamed::Gone => CharacterStoreRenamed::GONE,
    }
}

/// `AccountState.rank`.
pub fn character_store_account_state_rank(cx: &Cx, this: CharacterStoreAccountState) -> Result<i32> {
    Ok(get::<AccountState>(cx, this)?.rank)
}

/// `AccountState.username`.
pub fn character_store_account_state_username(cx: &Cx, this: CharacterStoreAccountState) -> Result<String> {
    Ok(get::<AccountState>(cx, this)?.username.clone())
}

/// `ChangeOutcome.before`: null for no account, whose read is the caller's `NullPointerException`.
pub fn character_store_change_outcome_before(
    cx: &Cx,
    this: CharacterStoreChangeOutcome,
) -> Result<CharacterStoreAccountState> {
    let o = get::<ChangeOutcome>(cx, this)?;
    let before = o.before.clone().ok_or_else(Fault::null)?;
    Ok(of(cx, before))
}

/// `ChangeOutcome.changed`.
pub fn character_store_change_outcome_changed(
    cx: &Cx,
    this: CharacterStoreChangeOutcome,
) -> Result<CharacterStoreChanged> {
    Ok(match get::<ChangeOutcome>(cx, this)?.changed {
        Changed::Made => CharacterStoreChanged::MADE,
        Changed::Refused => CharacterStoreChanged::REFUSED,
        Changed::NotHeld => CharacterStoreChanged::NOT_HELD,
        Changed::NoAccount => CharacterStoreChanged::NO_ACCOUNT,
    })
}

/// `ChangeOutcome.state`: null for no account.
pub fn character_store_change_outcome_state(
    cx: &Cx,
    this: CharacterStoreChangeOutcome,
) -> Result<Option<CharacterStoreAccountState>> {
    let state = get::<ChangeOutcome>(cx, this)?.state.clone();
    Ok(state.map(|s| of(cx, s)))
}

/// `new FlagChange(flag, value, mode)` (CharacterStore.java:762-764): no value expected. The value is kept as the
/// boxed one it is: the store reads a Long for an end and a Boolean for the others, and any other class as its
/// `ClassCastException` (`UserFlags.with`, CharacterStore.java:658-665).
pub fn character_store_flag_change_new(
    cx: &Cx,
    flag: CharacterStoreFlag,
    value: Obj,
    mode: CharacterStoreFlagMode,
) -> Result<CharacterStoreFlagChange> {
    let flag = match flag {
        CharacterStoreFlag::MUTE_EXPIRES => Flag::MuteExpires,
        CharacterStoreFlag::GLOBAL_MUTE => Flag::GlobalMute,
        CharacterStoreFlag::SHADOW_MUTE => Flag::ShadowMute,
        CharacterStoreFlag::MAP_HIDDEN => Flag::MapHidden,
    };
    let mode = match mode {
        CharacterStoreFlagMode::SET => FlagMode::Set,
        CharacterStoreFlagMode::UPDATE => FlagMode::Update,
        CharacterStoreFlagMode::SET_IF => FlagMode::SetIf,
    };
    let value = match value {
        Obj::Null => CacheValue::Null,
        Obj::Bool(b) => CacheValue::Bool(b),
        Obj::Long(n) => CacheValue::Long(n),
        Obj::Int(n) => CacheValue::Int(n),
        Obj::Str(s) => CacheValue::Str(s),
        other => CacheValue::Other(other.to_string(cx)?),
    };
    Ok(of(cx, FlagChange { flag, value, mode, expected: CacheValue::Null }))
}

/// `Rename.oldName`.
pub fn character_store_rename_old_name(cx: &Cx, this: CharacterStoreRename) -> Result<String> {
    Ok(get::<Rename>(cx, this)?.old_name.clone())
}
