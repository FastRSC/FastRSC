use crate::api::model::entity::player::player::Player;
use crate::ext::org::apache::commons::lang3::tuple::triple::Triple;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.MessageFilter`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MessageFilter(pub Handle);
handle!(MessageFilter);
pub fn add_alert_word(cx: &Cx, _alertword: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::add_alert_word(cx, _alertword)
}
pub fn add_bad_word(cx: &Cx, _badword: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::add_bad_word(cx, _badword)
}
pub fn add_good_word(cx: &Cx, _goodword: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::add_good_word(cx, _goodword)
}
pub fn alertwords_contains(cx: &Cx, _new_alert_word: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::alertwords_contains(cx, _new_alert_word)
}
pub fn badwords_contains(cx: &Cx, _new_bad_word: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::badwords_contains(cx, _new_bad_word)
}
pub fn filter(cx: &Cx, _sender: Option<Player>, _message: &str, _context: &str) -> Result<String> {
    crate::eng::api::util::message_filter::filter(cx, _sender, _message, _context)
}
pub fn goodwords_contains(cx: &Cx, _new_good_word: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::goodwords_contains(cx, _new_good_word)
}
pub fn load_good_and_bad_words_from_disk(cx: &Cx) -> Result<Triple> {
    crate::eng::api::util::message_filter::load_good_and_bad_words_from_disk(cx)
}
pub fn remove_alert_word(cx: &Cx, _oldalertword: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::remove_alert_word(cx, _oldalertword)
}
pub fn remove_bad_word(cx: &Cx, _oldbadword: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::remove_bad_word(cx, _oldbadword)
}
pub fn remove_good_word(cx: &Cx, _oldgoodword: &str) -> Result<bool> {
    crate::eng::api::util::message_filter::remove_good_word(cx, _oldgoodword)
}
pub fn sync_alertwords_to_disk(cx: &Cx) -> Result<()> {
    crate::eng::api::util::message_filter::sync_alertwords_to_disk(cx)
}
pub fn sync_badwords_to_disk(cx: &Cx) -> Result<()> {
    crate::eng::api::util::message_filter::sync_badwords_to_disk(cx)
}
pub fn sync_goodwords_to_disk(cx: &Cx) -> Result<()> {
    crate::eng::api::util::message_filter::sync_goodwords_to_disk(cx)
}
