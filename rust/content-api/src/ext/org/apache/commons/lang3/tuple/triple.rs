#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `org.apache.commons.lang3.tuple.Triple`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Triple(pub Handle);
handle!(Triple);
impl Triple {
    pub fn get_left<L: Clone + 'static>(self, cx: &Cx) -> Result<L> {
        crate::eng::ext::org::apache::commons::lang3::tuple::triple::triple_get_left(cx, self)
    }
    pub fn get_middle<M: Clone + 'static>(self, cx: &Cx) -> Result<M> {
        crate::eng::ext::org::apache::commons::lang3::tuple::triple::triple_get_middle(cx, self)
    }
    pub fn get_right<R: Clone + 'static>(self, cx: &Cx) -> Result<R> {
        crate::eng::ext::org::apache::commons::lang3::tuple::triple::triple_get_right(cx, self)
    }
}
