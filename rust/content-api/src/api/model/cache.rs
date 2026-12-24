#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.Cache`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cache(pub Handle);
handle!(Cache);
impl Cache {
    pub fn get_boolean(self, cx: &Cx, _key: Option<&str>) -> Result<bool> {
        crate::eng::api::model::cache::cache_get_boolean(cx, self, _key)
    }
    pub fn get_cache_map(self, cx: &Cx) -> Result<Map<String, Obj>> {
        crate::eng::api::model::cache::cache_get_cache_map(cx, self)
    }
    pub fn get_int(self, cx: &Cx, _key: &str) -> Result<i32> {
        crate::eng::api::model::cache::cache_get_int(cx, self, _key)
    }
    pub fn get_long(self, cx: &Cx, _key: &str) -> Result<i64> {
        crate::eng::api::model::cache::cache_get_long(cx, self, _key)
    }
    pub fn get_string(self, cx: &Cx, _key: &str) -> Result<String> {
        crate::eng::api::model::cache::cache_get_string(cx, self, _key)
    }
    pub fn has_key(self, cx: &Cx, _key: Option<&str>) -> Result<bool> {
        crate::eng::api::model::cache::cache_has_key(cx, self, _key)
    }
    pub fn put(self, cx: &Cx, _key: &str, _o: Obj) -> Result<()> {
        crate::eng::api::model::cache::cache_put(cx, self, _key, _o)
    }
    pub fn remove(self, cx: &Cx, _key: Option<&str>) -> Result<()> {
        crate::eng::api::model::cache::cache_remove(cx, self, _key)
    }
    pub fn remove_strs(self, cx: &Cx, _key: &[impl AsRef<str>]) -> Result<()> {
        crate::eng::api::model::cache::cache_remove_strs(cx, self, _key)
    }
    pub fn set(self, cx: &Cx, _key: &str, _i: i32) -> Result<()> {
        crate::eng::api::model::cache::cache_set(cx, self, _key, _i)
    }
    pub fn store(self, cx: &Cx, _key: Option<&str>, _b: bool) -> Result<()> {
        crate::eng::api::model::cache::cache_store(cx, self, _key, _b)
    }
    pub fn store_str_i64(self, cx: &Cx, _key: Option<&str>, _l: i64) -> Result<()> {
        crate::eng::api::model::cache::cache_store_str_i64(cx, self, _key, _l)
    }
    pub fn store_str_str(self, cx: &Cx, _key: Option<&str>, _s: Option<&str>) -> Result<()> {
        crate::eng::api::model::cache::cache_store_str_str(cx, self, _key, _s)
    }
}
