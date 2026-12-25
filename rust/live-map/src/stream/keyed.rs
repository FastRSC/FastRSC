//! `Keyed`: topic records from a list, one per row in list order, keyed by `key`; a repeated key gets a suffix.

use fastrsc_java::map::HashMap;

use crate::obj::Obj;

/// `Keyed.by`.
pub fn by<T>(
    rows: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> String,
    value: impl Fn(T) -> Obj,
) -> Vec<(String, Obj)> {
    let mut out: Vec<(String, Obj)> = Vec::new();
    let mut seen: HashMap<String, i32> = HashMap::new();
    for row in rows {
        let k = key(&row);
        let n = seen.get(&k).map_or(1, |n| n + 1);
        seen.put(k.clone(), n);
        let key = if n == 1 { k } else { format!("{k}~{n}") };
        put(&mut out, key, value(row));
    }
    out
}

/// `LinkedHashMap.put`: the value replaced where it is, or the entry added last.
pub(crate) fn put(map: &mut Vec<(String, Obj)>, key: String, value: Obj) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some((_, v)) => *v = value,
        None => map.push((key, value)),
    }
}
