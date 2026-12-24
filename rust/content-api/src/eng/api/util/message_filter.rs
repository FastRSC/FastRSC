//! `MessageFilter` (util/MessageFilter.java): the world's word lists (`player::word_filter`), as content reaches
//! them; a sync names the staff member whose command it is.

use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::ext::org::apache::commons::lang3::tuple::triple;
use crate::eng::rt::detached;
use crate::eng::{handles, world};
use crate::ext::org::apache::commons::lang3::tuple::triple::Triple;
use crate::fault::{Fault, Result};
use fastrsc_server::model::GameWorld;
use fastrsc_server::player::word_filter::{self, Kind, WordFilter};

/// The world's lists, lent to `f`, which may log.
fn lists<R>(cx: &Cx, f: impl FnOnce(&mut WordFilter, &GameWorld) -> R) -> R {
    world(cx, |w| {
        let mut filter = std::mem::take(&mut w.social.word_filter);
        let r = f(&mut filter, w);
        w.social.word_filter = filter;
        r
    })
}

/// MessageFilter.java:27-102: good, alert and bad words read again; their counts in that order.
pub fn load_good_and_bad_words_from_disk(cx: &Cx) -> Result<Triple> {
    let counts = lists(cx, |l, w| l.load(&|line| w.log(line)));
    Ok(triple::of(cx, counts[0] as i32, counts[1] as i32, counts[2] as i32))
}

/// MessageFilter.java:104-106.
pub fn add_bad_word(cx: &Cx, badword: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.add(Kind::Bad, badword)))
}

/// MessageFilter.java:108-110.
pub fn remove_bad_word(cx: &Cx, oldbadword: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.remove(Kind::Bad, oldbadword)))
}

/// MessageFilter.java:112-114.
pub fn add_good_word(cx: &Cx, goodword: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.add(Kind::Good, goodword)))
}

/// MessageFilter.java:116-118.
pub fn remove_good_word(cx: &Cx, oldgoodword: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.remove(Kind::Good, oldgoodword)))
}

/// MessageFilter.java:120-122.
pub fn add_alert_word(cx: &Cx, alertword: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.add(Kind::Alert, alertword)))
}

/// MessageFilter.java:124-126.
pub fn remove_alert_word(cx: &Cx, oldalertword: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.remove(Kind::Alert, oldalertword)))
}

/// MessageFilter.java:128-283, the engine's filter over the sender's world's lists.
pub fn filter(cx: &Cx, sender: Option<Player>, message: &str, context: &str) -> Result<String> {
    let p = handles::player_id(sender.ok_or_else(Fault::null)?)?;
    Ok(world(cx, |w| word_filter::filter(w, p, message, context)))
}

/// MessageFilter.java:396-398.
pub fn badwords_contains(cx: &Cx, new_bad_word: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.contains(Kind::Bad, new_bad_word)))
}

/// MessageFilter.java:399-401.
pub fn goodwords_contains(cx: &Cx, new_good_word: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.contains(Kind::Good, new_good_word)))
}

/// MessageFilter.java:402-404.
pub fn alertwords_contains(cx: &Cx, new_alert_word: &str) -> Result<bool> {
    Ok(lists(cx, |l, _| l.contains(Kind::Alert, new_alert_word)))
}

/// The staff member whose command syncs, for the store's staff row; none for none.
fn issuer(cx: &Cx) -> Option<String> {
    let p = detached::acting(cx)?;
    Some(world(cx, |w| w.player(p).username.clone()))
}

fn sync(cx: &Cx, kind: Kind) -> Result<()> {
    let issuer = issuer(cx);
    lists(cx, |l, w| l.sync(kind, issuer.as_deref(), &|line| w.log(line)));
    Ok(())
}

/// MessageFilter.java:406-413: `badwords.txt` in the data root, or a deployment's store.
pub fn sync_badwords_to_disk(cx: &Cx) -> Result<()> {
    sync(cx, Kind::Bad)
}

/// MessageFilter.java:415-422.
pub fn sync_goodwords_to_disk(cx: &Cx) -> Result<()> {
    sync(cx, Kind::Good)
}

/// MessageFilter.java:424-431.
pub fn sync_alertwords_to_disk(cx: &Cx) -> Result<()> {
    sync(cx, Kind::Alert)
}
