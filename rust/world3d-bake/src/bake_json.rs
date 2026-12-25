//! `BakeJson`: the bake's JSON, as Jackson's default mapper writes it ([`fastrsc_map::json::Value`]).

use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use fastrsc_java::string;
use fastrsc_map::json::Value;

/// `menuCmd`: a def's menu command as the viewer offers it: none when blank or the implicit WalkTo.
pub fn menu_cmd(cmd: Option<&str>) -> Option<String> {
    let cmd = cmd?;
    if string::is_blank(cmd) || string::equals_ignore_case(cmd, "WalkTo") {
        return None;
    }
    Some(cmd.to_string())
}

/// `MAPPER.writeValue(file, value)`.
pub fn write(file: &Path, value: &Value) -> io::Result<()> {
    std::fs::write(file, value.to_json())
}

/// `System.currentTimeMillis()`, the time a file's `baked` field holds.
pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn int(v: i32) -> Value {
    Value::Int(i64::from(v))
}

/// A Java `String` field: `null` for none.
pub fn text(v: Option<&str>) -> Value {
    v.map_or(Value::Null, Value::str)
}

/// An `int[]`.
pub fn ints(v: &[i32]) -> Value {
    Value::Array(v.iter().map(|&i| int(i)).collect())
}

/// An object of `fields` without those that are `null`, as `@JsonInclude(NON_NULL)` writes a record.
pub fn non_null(fields: Vec<(&str, Value)>) -> Value {
    Value::object(fields.into_iter().filter(|(_, v)| *v != Value::Null).collect())
}
