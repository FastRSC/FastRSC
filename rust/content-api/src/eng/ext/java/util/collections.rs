//! `java.util.Collections`. The maps it gives refuse every write in Java; here they are plain maps, which content
//! only reads: it holds each in a field it replaces whole (Quest.java:18-19, :143).

use crate::cx::Cx;
use crate::fault::Result;
use crate::lang::Map;
use fastrsc_java::JavaHash;

/// `Collections.singletonMap`.
pub fn singleton_map<K: JavaHash + Clone + 'static, V: Clone + 'static>(
    _cx: &Cx,
    key: K,
    value: V,
) -> Result<Map<K, V>> {
    Ok(Map::of_entries(vec![(key, value)]))
}

/// `Collections.unmodifiableMap`: a view of the map, which reads as the map does.
pub fn unmodifiable_map<K: JavaHash + Clone + 'static, V: Clone + 'static>(
    _cx: &Cx,
    map: Map<K, V>,
) -> Result<Map<K, V>> {
    Ok(map)
}
