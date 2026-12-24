#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.concurrent.atomic.AtomicReference`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AtomicReference(pub Handle);
handle!(AtomicReference);
impl AtomicReference {
    pub fn get<V: Clone + 'static>(self, cx: &Cx) -> Result<Option<V>> {
        crate::eng::ext::java::util::concurrent::atomic::atomic_reference::atomic_reference_get(cx, self)
    }
    pub fn new(cx: &Cx) -> Result<AtomicReference> {
        crate::eng::ext::java::util::concurrent::atomic::atomic_reference::atomic_reference_new(cx)
    }
    pub fn set<V: Clone + 'static>(self, cx: &Cx, _arg0: Option<V>) -> Result<()> {
        crate::eng::ext::java::util::concurrent::atomic::atomic_reference::atomic_reference_set(cx, self, _arg0)
    }
}
