use crate::api::model::snapshot::snapshot::Snapshot;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.snapshot.Chatlog`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Chatlog(pub Handle);
handle!(Chatlog);
impl Chatlog {
    pub fn new(cx: &Cx, _sender: &str, _chatstring: &str) -> Result<Chatlog> {
        crate::eng::api::model::snapshot::chatlog::chatlog_new(cx, _sender, _chatstring)
    }
}
impl From<Chatlog> for Snapshot {
    fn from(x: Chatlog) -> Snapshot {
        Snapshot(x.0)
    }
}
