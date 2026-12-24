use crate::api::model::path::Path;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.WalkingQueue`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct WalkingQueue(pub Handle);
handle!(WalkingQueue);
impl WalkingQueue {
    pub fn finished(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::walking_queue::walking_queue_finished(cx, self)
    }
    pub fn set_path(self, cx: &Cx, _path: Option<Path>) -> Result<()> {
        crate::eng::api::model::walking_queue::walking_queue_set_path(cx, self, _path)
    }
}
