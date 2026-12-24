//! `Cache` (model/Cache.java): a player's cache, the engine's map.

use crate::api::model::cache::Cache;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result, Throwable};
use crate::handle::Obj;
use fastrsc_server::model::player::CacheValue;

/// The key of a `TreeMap`, which takes no null.
fn key(key: Option<&str>) -> Result<&str> {
    key.ok_or_else(Fault::null)
}

fn read<R>(cx: &Cx, this: Cache, key: &str, f: impl FnOnce(Option<&CacheValue>) -> R) -> R {
    let owner = handles::part_owner(this.0);
    world(cx, |w| f(w.player(owner).cache.get(key)))
}

fn write(cx: &Cx, this: Cache, key: &str, value: CacheValue) {
    let owner = handles::part_owner(this.0);
    world(cx, |w| {
        w.player_mut(owner).cache.put(key, value);
    });
}

fn none(key: &str) -> Fault {
    Fault::with(Throwable::NoSuchElementException, format!("No object found for that key: {key}"))
}

pub fn cache_has_key(cx: &Cx, this: Cache, k: Option<&str>) -> Result<bool> {
    let k = key(k)?;
    Ok(read(cx, this, k, |v| v.is_some()))
}

pub fn cache_set(cx: &Cx, this: Cache, k: &str, i: i32) -> Result<()> {
    write(cx, this, k, CacheValue::Int(i));
    Ok(())
}

pub fn cache_store(cx: &Cx, this: Cache, k: Option<&str>, b: bool) -> Result<()> {
    write(cx, this, key(k)?, CacheValue::Bool(b));
    Ok(())
}

pub fn cache_store_str_i64(cx: &Cx, this: Cache, k: Option<&str>, l: i64) -> Result<()> {
    write(cx, this, key(k)?, CacheValue::Long(l));
    Ok(())
}

pub fn cache_store_str_str(cx: &Cx, this: Cache, k: Option<&str>, s: Option<&str>) -> Result<()> {
    write(cx, this, key(k)?, s.map_or(CacheValue::Null, |s| CacheValue::Str(s.to_string())));
    Ok(())
}

/// `Cache.getInt` (Cache.java): a number kept as text is parsed.
pub fn cache_get_int(cx: &Cx, this: Cache, k: &str) -> Result<i32> {
    match read(cx, this, k, |v| v.cloned()) {
        None => Err(none(k)),
        Some(CacheValue::Int(i)) => Ok(i),
        Some(CacheValue::Str(s)) => Ok(fastrsc_java::number::parse_int(&s, 10)?),
        Some(_) => {
            Err(Fault::with(Throwable::IllegalArgumentException, format!("Object found, but not an Integer: {k}")))
        }
    }
}

pub fn cache_get_string(cx: &Cx, this: Cache, k: &str) -> Result<String> {
    match read(cx, this, k, |v| v.cloned()) {
        None => Err(none(k)),
        Some(CacheValue::Str(s)) => Ok(s),
        Some(_) => {
            Err(Fault::with(Throwable::IllegalArgumentException, format!("Object found, but not an String: {k}")))
        }
    }
}

pub fn cache_get_boolean(cx: &Cx, this: Cache, k: Option<&str>) -> Result<bool> {
    let k = key(k)?;
    match read(cx, this, k, |v| v.cloned()) {
        None => Err(none(k)),
        Some(CacheValue::Bool(b)) => Ok(b),
        Some(_) => {
            Err(Fault::with(Throwable::IllegalArgumentException, format!("Object found, but not a Boolean: {k}")))
        }
    }
}

pub fn cache_get_long(cx: &Cx, this: Cache, k: &str) -> Result<i64> {
    match read(cx, this, k, |v| v.cloned()) {
        None => Err(none(k)),
        Some(CacheValue::Long(l)) => Ok(l),
        Some(_) => Err(Fault::with(Throwable::IllegalArgumentException, format!("Object found, but not a Long: {k}"))),
    }
}

pub fn cache_remove(cx: &Cx, this: Cache, k: Option<&str>) -> Result<()> {
    let k = key(k)?;
    let owner = handles::part_owner(this.0);
    world(cx, |w| {
        w.player_mut(owner).cache.remove(k);
    });
    Ok(())
}

pub fn cache_remove_strs(cx: &Cx, this: Cache, keys: &[impl AsRef<str>]) -> Result<()> {
    for k in keys {
        cache_remove(cx, this, Some(k.as_ref()))?;
    }
    Ok(())
}

/// `Cache.put`: the boxed value as the engine's cache keeps it, any other object as its `toString`.
pub fn cache_put(cx: &Cx, this: Cache, k: &str, o: Obj) -> Result<()> {
    let value = match o {
        Obj::Null => CacheValue::Null,
        Obj::Int(i) => CacheValue::Int(i),
        Obj::Long(l) => CacheValue::Long(l),
        Obj::Bool(b) => CacheValue::Bool(b),
        Obj::Str(s) => CacheValue::Str(s),
        other => CacheValue::Other(other.to_string(cx)?),
    };
    write(cx, this, k, value);
    Ok(())
}

/// `Cache.getCacheMap`: the keys in their order with their values boxed; a copy for a caller that reads it, not
/// Java's live map. A value of another class is its `toString`.
pub fn cache_get_cache_map(cx: &Cx, this: Cache) -> Result<crate::lang::Map<String, Obj>> {
    let owner = handles::part_owner(this.0);
    let entries: Vec<(String, Obj)> = world(cx, |w| {
        w.player(owner)
            .cache
            .iter()
            .map(|(k, v)| {
                let o = match v {
                    CacheValue::Int(i) => Obj::Int(*i),
                    CacheValue::Str(s) | CacheValue::Other(s) => Obj::Str(s.clone()),
                    CacheValue::Bool(b) => Obj::Bool(*b),
                    CacheValue::Long(l) => Obj::Long(*l),
                    CacheValue::Null => Obj::Null,
                };
                (k.to_string(), o)
            })
            .collect()
    });
    let map = crate::lang::Map::linked();
    for (k, o) in entries {
        map.put(k, o);
    }
    Ok(map)
}
