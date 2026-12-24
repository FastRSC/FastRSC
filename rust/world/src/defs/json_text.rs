//! `new JSONObject(text)` (org.json 20190722). The Java module reads plain JSON by a faster path of its own that
//! builds the same objects, and leaves the rest to org.json; here the one reader, [`crate::org_json`], reads both.

use crate::org_json::{JSONException, JSONObject};

pub fn object(text: &str) -> Result<JSONObject, JSONException> {
    JSONObject::parse(text)
}
