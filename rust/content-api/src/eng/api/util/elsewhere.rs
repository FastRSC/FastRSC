//! `Elsewhere` (util/Elsewhere.java): an account command whose target is online on another world of the deployment.
//! A deliberate deviation (design §2, D-account-target-elsewhere).

use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::ext::fastrsc::server::persist::character_store as records;
use crate::eng::{engine, handles, world};
use crate::ext::fastrsc::server::persist::character_store::{
    CharacterStoreAccountChange, CharacterStoreChangeOutcome, CharacterStoreFlagChange, CharacterStoreRename,
    CharacterStoreRenamed,
};
use crate::ext::fastrsc::server::social::backbone::BackboneAccount;
use crate::fault::{Fault, Result};
use crate::lang::List;
use fastrsc_server::model::GameWorld;
use fastrsc_server::persist::character_store::{AccountChange, Command, Renaming};
use fastrsc_server::social::backbone;
use fastrsc_server::social::peer::Peer;
use fastrsc_server::sql_lane;

/// `OUT_OF_REACH` (Elsewhere.java:19): told once, before the reply, when the change waits for the database
/// (docs/account-changes.md §4.7).
pub(crate) const OUT_OF_REACH: &str = "The database is out of reach: the change is made when it answers.";

/// `online` (Elsewhere.java:24-26): whether the name's player is online on another world of the deployment
/// (`GameWorld.onlineElsewhere`, GameServer.java:392-395).
pub fn online(cx: &Cx, staff: Player, name: Option<&str>) -> Result<bool> {
    handles::player_id(staff)?;
    let hash = fastrsc_server::protocol::names::username_to_hash(name.ok_or_else(Fault::null)?);
    Ok(world(cx, |w| matches!(backbone::online(w, hash), Some(Peer::Elsewhere(_)))))
}

/// `account` (Elsewhere.java:32-34): the account named `name`, its case aside, as the staff member's world knows it
/// (`GameWorld.account`, GameServer.java:408): its name, former name and rank; null for none. The name is read as its
/// hash reads it, so `big_bob` is "big bob", as [`online`] reads it.
pub fn account(cx: &Cx, staff: Player, name: Option<&str>) -> Result<Option<BackboneAccount>> {
    handles::player_id(staff)?;
    let hash = fastrsc_server::protocol::names::username_to_hash(name.ok_or_else(Fault::null)?);
    let read = crate::pure::hash_to_username(cx, hash)?;
    let found = world(cx, |w| w.social.backbone.account(&read));
    Ok(found.map(|a| crate::eng::ext::fastrsc::server::social::backbone::account(cx, a)))
}

/// The context the lane's answer runs in: the plugin's own where the game thread waits for the store, as the Java
/// lane answers on the plugin's thread then; else one of its own, on the game thread at the boundary.
pub(crate) fn answering(cx: &Cx) -> Cx {
    if world(cx, |w| w.sql.waits() || w.sql.on_work()) { cx.clone() } else { Cx::new(cx.content().clone()) }
}

/// `run` in `at` on the world the lane hands over.
pub(crate) fn on(
    at: &Cx,
    w: &mut GameWorld,
    run: impl FnOnce(&Cx) -> Result<()>,
) -> std::result::Result<(), fastrsc_server::Fault> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    at.lend(w, || run(at)).map_err(|f| f.to_engine())
}

/// The staff member told [`OUT_OF_REACH`], as the lane's reminder.
fn out_of_reach(at: Cx, staff: Player) -> sql_lane::OutOfReach {
    Box::new(move |w| on(&at, w, |cx| staff.message(cx, Some(OUT_OF_REACH))))
}

/// `change` (Elsewhere.java:40-42): the change, then `then` on the game thread with its outcome once it commits;
/// `staff` told [`OUT_OF_REACH`] first when the change waits for the database (`SqlLane.change`).
pub fn change(
    cx: &Cx,
    staff: Player,
    change: CharacterStoreAccountChange,
    then: impl Fn(&Cx, CharacterStoreChangeOutcome) -> Result<()> + 'static,
) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    let asked = records::account_change_of(cx, change)?.as_ref().clone();
    let at = answering(cx);
    let reminder = out_of_reach(at.clone(), staff);
    let done: sql_lane::Done<_> = Box::new(move |w, o| {
        on(&at, w, |cx| {
            let o = records::outcome(cx, o);
            then(cx, o)
        })
    });
    engine(cx, |w| sql_lane::change(w, asked, reminder, done))
}

/// `command` (Elsewhere.java:48-52): a staff command's change of the account `name`: `issuer_group`'s rank test made
/// on its stored rank, `lines` told to the target where it plays.
#[allow(clippy::too_many_arguments)]
pub fn command(
    cx: &Cx,
    staff: Player,
    name: Option<&str>,
    rank: Option<i32>,
    banned: Option<i64>,
    keys: List<CharacterStoreFlagChange>,
    kick: bool,
    action: &str,
    issuer_group: Option<i32>,
    held_only: bool,
    lines: List<String>,
) -> Result<CharacterStoreAccountChange> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    let issuer = staff.get_username(cx)?;
    let mut flags = Vec::new();
    for k in keys.to_vec() {
        flags.push(records::flag_change_of(cx, k)?.as_ref().clone());
    }
    let change = AccountChange {
        username: name.ok_or_else(Fault::null)?.to_string(),
        rank,
        banned,
        flags,
        kick,
        issuer: Some(issuer),
        action: action.to_string(),
        password_of: None,
        command: Some(Command { issuer_group, held_only, lines: lines.to_vec() }),
    };
    Ok(records::account_change(cx, change))
}

/// `rename` (Elsewhere.java:59-63): `r`, parked with the world holding the target until its logout, its player told
/// `lines` there, or made now when no world holds it then; `then` on the game thread with what became of it.
/// `staff` is told [`OUT_OF_REACH`] first when the rename waits for the database. The rename logs its own failure.
pub fn rename(
    cx: &Cx,
    staff: Player,
    r: CharacterStoreRename,
    lines: List<String>,
    then: impl Fn(&Cx, CharacterStoreRenamed) -> Result<()> + 'static,
) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    let rename = records::rename_of(cx, r)?.as_ref().clone();
    let how = Renaming::park(lines.to_vec(), staff.get_username(cx)?);
    let at = answering(cx);
    let reminder = out_of_reach(at.clone(), staff);
    let done: sql_lane::Done<_> = Box::new(move |w, o| on(&at, w, |cx| then(cx, records::renamed(o))));
    engine(cx, |w| sql_lane::rename(w, rename, how, reminder, done)).map(|_| ())
}

/// `tellOtherCharacters` (Elsewhere.java:69-75): a mute's `lines` for the account `name`'s user's other characters,
/// wherever a world holds them: the mute is the user's, a deliberate deviation (design §2, D-user-state).
pub fn tell_other_characters(cx: &Cx, staff: Player, name: &str, lines: List<String>) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    if lines.is_empty() {
        return Ok(());
    }
    handles::player_id(staff)?;
    let lines = lines.to_vec();
    engine(cx, |w| {
        let store = w.sql.store()?;
        let told = store.tell_other_characters(name, lines);
        sql_lane::write(w, told, "a mute's lines to the user's other characters")
    })
}

/// `ban` (Elsewhere.java:78-80): `::ban` and `::unban` (`banPlayer`, GameDatabase.java:464-482) of a player online on
/// another world: `reply` once it is made.
pub fn ban(
    cx: &Cx,
    staff: Player,
    name: &str,
    minutes: i64,
    reply: impl Fn(&Cx, String) -> Result<()> + 'static,
) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    crate::eng::api::database::game_database::ban_elsewhere(cx, name, staff, minutes, std::rc::Rc::new(reply))
}

/// `isDev` (Elsewhere.java:83-85): `Player.isDev` of a player of `group` (Player.java:1998-2000, :2014-2016).
pub fn is_dev(_cx: &Cx, group: i32) -> Result<bool> {
    Ok(group == 5 || group == 1 || group == 0)
}
