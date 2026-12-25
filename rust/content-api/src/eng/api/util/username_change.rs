//! `UsernameChange` (util/UsernameChange.java): upstream's rename, which does nothing while the character named
//! `formerName` is online and not logging out (UsernameChange.java:35-41); else the socials of the players online
//! here, the store's rename and former-name rows, and the word to whoever asked (:43-81).

use crate::api::database::struct_::username_change_type::UsernameChangeType;
use crate::api::model::entity::player::player::Player;
use crate::api::server::Server;
use crate::api::util::username_change::UsernameChange;
use crate::cx::Cx;
use crate::eng::ext::fastrsc::server::persist::character_store as records;
use crate::eng::{engine, handles, world};
use crate::ext::fastrsc::server::model::game_world::GameWorld as EngineWorld;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreRename;
use crate::fault::{Fault, Result, Throwable};
use crate::handle::HandleType;
use fastrsc_server::model::GameWorld;
use fastrsc_server::persist::character_store::{Rename, Renamed, Renaming};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::sql_lane;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The rename's fields as the constructor took them (UsernameChange.java:15-21).
struct Fields {
    command_user: Player,
    target_player_database_id: i32,
    former_former_name: Option<String>,
    former_name: Option<String>,
    new_username: Option<String>,
    change_type: UsernameChangeType,
    reason: String,
}

/// UsernameChange.java:23-32.
#[allow(clippy::too_many_arguments)]
pub fn username_change_new(
    cx: &Cx,
    command_user: Player,
    _server: Server,
    target_player_database_id: i32,
    former_former_name: Option<&str>,
    former_name: Option<&str>,
    new_username: Option<&str>,
    change_type: UsernameChangeType,
    reason: &str,
) -> Result<UsernameChange> {
    Ok(cx.content().heap.alloc(Fields {
        command_user,
        target_player_database_id,
        former_former_name: former_former_name.map(str::to_string),
        former_name: former_name.map(str::to_string),
        new_username: new_username.map(str::to_string),
        change_type,
        reason: reason.to_string(),
    }))
}

/// `String.valueOf` of a name that may be null.
fn shown(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or("null")
}

/// UsernameChange.java:34-82. Upstream's statements run on the plugin thread before its line to the command user, and
/// the command's own line follows (:76-81, Moderator.java:479-480, :648-650): a plugin waits for the store's answer,
/// or until the store waits out an outage for it, after which the rename's line comes once it is made, and a failure
/// is upstream's statement's, a `GameDatabaseException` (MySqlGameDatabase.java:219-220, :2848-2851). A rename run
/// after a logout's save (Logins) waits for nothing.
pub async fn username_change_do_change_username(cx: &Cx, this: UsernameChange) -> Result<()> {
    let f = cx.content().heap.get::<Fields>(this.handle())?;
    let user = handles::player_id(f.command_user)?;
    let former = f.former_name.clone();
    let hash = username_to_hash(former.as_deref().ok_or_else(Fault::null)?);
    let should_be_offline = world(cx, |w| w.first_online_by_index(hash));
    if let Some(p) = should_be_offline
        && !world(cx, |w| w.player(p).unregistering)
    {
        world(cx, |w| {
            w.log(&format!("{} name change attempted to process while still online, aborted.", shown(&former)))
        });
        return Ok(());
    }
    world(cx, |w| w.log(&format!("Processing name change for {} to {}", shown(&former), shown(&f.new_username))));
    let (time_sec, who) = world(cx, |w| (w.wall_time() / 1000, w.player(user).username.clone()));
    let r = rename_of(
        f.target_player_database_id,
        f.former_former_name.as_deref(),
        former.as_deref(),
        f.new_username.as_deref(),
        f.change_type,
        time_sec,
        &who,
        &f.reason,
    )?;
    // The store makes it only where upstream's would: for this world's player logging out, or a player no world holds,
    // a player online on another world being online (:37-41). The socials and the word once it is made.
    let how = match should_be_offline {
        Some(_) => Renaming::at_logout(engine(cx, |w| Ok(w.sql.store()?.epoch_of(hash)))?),
        None => Renaming::offline(),
    };
    let out_of_reach = Arc::new(AtomicBool::new(false));
    let marked = out_of_reach.clone();
    let reminder: sql_lane::OutOfReach = Box::new(move |_| {
        marked.store(true, Ordering::SeqCst);
        Ok(())
    });
    let at = super::elsewhere::answering(cx);
    let (made, command_user, new_username) = (r.clone(), f.command_user, f.new_username.clone());
    let done: sql_lane::Done<Renamed> = Box::new(move |w, o| {
        match o {
            Renamed::Made => {
                renamed(w, &made)?;
                let line =
                    format!("@red@{}@whi@ was successfully renamed to @cya@{}", shown(&former), shown(&new_username));
                super::elsewhere::on(&at, w, |cx| command_user.message(cx, Some(&line)))?;
            }
            Renamed::Parked => {
                let former = shown(&former);
                w.log(&format!("{former} name change parked with the world {former} plays on now."))
            }
            Renamed::Held => {
                w.log(&format!("{} name change attempted to process while still online, aborted.", shown(&former)))
            }
            o => w.log(&format!("{} name change not made: {}", shown(&former), o.name())),
        }
        Ok(())
    });
    let answered = engine(cx, |w| sql_lane::rename(w, r, how, reminder, done))?;
    if cx.script_state().is_none() {
        return Ok(());
    }
    while !answered.is_done() && !out_of_reach.load(Ordering::SeqCst) {
        crate::script::pause(cx, 1).await?;
    }
    let mut failure = None;
    if answered.failed_so(|e| {
        failure = Some(e.message());
        true
    }) {
        return Err(Fault::with(
            Throwable::GameDatabaseException,
            format!("UsernameChange: {}", failure.unwrap_or_default()),
        ));
    }
    Ok(())
}

/// `UsernameChange.rename` (UsernameChange.java:88-112): the store's rename of `former_name`: MySqlGameDatabase.java:
/// 192-208's former name the account and its friend entries keep, and its ignore entries' former hash, by the kind
/// of change.
#[allow(clippy::too_many_arguments)]
fn rename_of(
    character_id: i32,
    former_former_name: Option<&str>,
    former_name: Option<&str>,
    new_username: Option<&str>,
    change_type: UsernameChangeType,
    time_sec: i64,
    who_changed: &str,
    reason: &str,
) -> Result<Rename> {
    let hash = |name: Option<&str>| name.map(username_to_hash).ok_or_else(Fault::null);
    let (kept, kept_hash) = match change_type {
        UsernameChangeType::VOLUNTARY => (former_name.unwrap_or("null").to_string(), hash(former_name)?),
        UsernameChangeType::RELEASED => (format!("${}", former_name.unwrap_or("null")), hash(former_name)?),
        UsernameChangeType::REMOVE_FORMER_NAME => (String::new(), 0),
        _ => (former_former_name.unwrap_or("null").to_string(), hash(former_former_name)?),
    };
    Ok(Rename {
        character_id: i64::from(character_id),
        old_name: former_name.ok_or_else(Fault::null)?.to_string(),
        new_name: new_username.ok_or_else(Fault::null)?.to_string(),
        former_name: kept,
        former_hash: kept_hash,
        change_type: change_type.id(),
        time_sec,
        who_changed: who_changed.to_string(),
        reason: reason.to_string(),
    })
}

/// UsernameChange.java:88-112, as [`rename_of`].
#[allow(clippy::too_many_arguments)]
pub fn rename(
    cx: &Cx,
    character_id: i32,
    former_former_name: Option<&str>,
    former_name: Option<&str>,
    new_username: Option<&str>,
    change_type: UsernameChangeType,
    time_sec: i64,
    who_changed: &str,
    reason: &str,
) -> Result<CharacterStoreRename> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    let r = rename_of(
        character_id,
        former_former_name,
        former_name,
        new_username,
        change_type,
        time_sec,
        who_changed,
        reason,
    )?;
    Ok(records::rename(cx, r))
}

/// `renamedHere` (UsernameChange.java:115-121): `r`'s part beyond the store on this world: its players' socials and
/// its indexes.
fn renamed(w: &mut GameWorld, r: &Rename) -> std::result::Result<(), fastrsc_server::Fault> {
    let name_changed = w.name_changed.clone();
    name_changed(w, &r.old_name, &r.new_name, &r.former_name, r.change_type == UsernameChangeType::RELEASED.id())?;
    w.staff_index.renamed(r.character_id, &r.new_name);
    Ok(())
}

/// `renamedHere` (UsernameChange.java:115-121).
pub fn renamed_here(cx: &Cx, engine_world: EngineWorld, r: CharacterStoreRename) -> Result<()> {
    if !handles::is(engine_world.handle(), handles::Tag::GameWorld) {
        return Err(Fault::null());
    }
    let r = records::rename_of(cx, r)?.as_ref().clone();
    engine(cx, |w| renamed(w, &r))
}
