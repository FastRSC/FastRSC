//! `StoredWrites` (util/StoredWrites.java): a staff command's write to a stored character, which the store makes only
//! while no world holds it, a deliberate deviation (design §2, D-stored-writes-held).

use crate::api::database::game_database::GameDatabase;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::util::stored_writes::Written;
use crate::cx::Cx;
use crate::eng::{engine, handles};
use crate::fault::{Fault, Result};
use fastrsc_server::persist::StoreError;
use fastrsc_server::sql_lane;

/// `heldElsewhere` (StoredWrites.java:22-24): whether `name`'s character is online on another world, as `staff`'s
/// world sees it: not here to write.
pub fn held_elsewhere(cx: &Cx, staff: Player, name: Option<&str>) -> Result<bool> {
    super::elsewhere::online(cx, staff, name)
}

/// `removalsRefused` (StoredWrites.java:30-34): whether the store refused a removal from `name`'s stored character
/// the running plugin asked for, a world having taken the character since [`held_elsewhere`] looked; once every one
/// is answered.
pub async fn removals_refused(cx: &Cx, staff: Player, name: Option<&str>) -> Result<bool> {
    handles::player_id(staff)?;
    let db = GameDatabase(handles::make(handles::Tag::Database, 0));
    let id = crate::eng::api::database::game_database::game_database_player_id_from_username(cx, db, name)?;
    Ok(id != -1 && crate::eng::api::database::game_database::settled(cx, i64::from(id)).await?)
}

/// `move` (StoredWrites.java:49-62): `updatePlayerLocation` (GameDatabase.java:1141-1143) of the character
/// `player_id`: `then` on the game thread once the store has answered.
pub fn move_(
    cx: &Cx,
    staff: Player,
    player_id: i32,
    to: Option<Point>,
    then: impl Fn(&Cx, Written) -> Result<()> + 'static,
) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    handles::player_id(staff)?;
    let Some(e) = engine(cx, |w| Ok(w.staff_index.by_id(i64::from(player_id)).map(|e| (e.username.clone(), e.id))))?
    else {
        return then(cx, Written::WRITTEN);
    };
    let store = engine(cx, |w| w.sql.store())?;
    let to = to.ok_or_else(Fault::null)?;
    let (x, y) = (to.get_x(cx)?, to.get_y(cx)?);
    let moved = store.move_character(&e.0, e.1, x, y);
    let at = super::elsewhere::answering(cx);
    let done: sql_lane::Done<Option<StoreError>> = Box::new(move |w, failure| {
        let held = matches!(failure, Some(StoreError::SessionHeld(_)));
        if let Some(f) = &failure
            && !held
        {
            w.log(&format!("could not write a moved character: {f}"));
        }
        let written = match failure {
            None => Written::WRITTEN,
            Some(_) if held => Written::HELD,
            Some(_) => Written::FAILED,
        };
        super::elsewhere::on(&at, w, |cx| then(cx, written))
    });
    engine(cx, |w| sql_lane::write_answered(w, moved, done))
}
