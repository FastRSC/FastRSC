#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.Collections`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Collections(pub Handle);
handle!(Collections);
pub fn singleton_map<K: fastrsc_java::JavaHash + Clone + 'static, V: Clone + 'static>(
    cx: &Cx,
    _arg0: K,
    _arg1: V,
) -> Result<Map<K, V>> {
    crate::eng::ext::java::util::collections::singleton_map(cx, _arg0, _arg1)
}
pub fn unmodifiable_map<K: fastrsc_java::JavaHash + Clone + 'static, V: Clone + 'static>(
    cx: &Cx,
    _arg0: Map<K, V>,
) -> Result<Map<K, V>> {
    crate::eng::ext::java::util::collections::unmodifiable_map(cx, _arg0)
}
