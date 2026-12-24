//! The JVM's system properties the Java tool reads (`-Dload.trace`, `-Dload.prefill`, `-Dload.sample`): given here as
//! `-Dkey=value` arguments ahead of the subcommand, where `java` takes them ahead of `-jar`.

use std::collections::HashMap;
use std::sync::OnceLock;

static PROPS: OnceLock<HashMap<String, String>> = OnceLock::new();

/// Takes the leading `-Dkey[=value]` arguments, which `java` reads as properties; the rest are the tool's.
pub fn take(args: Vec<String>) -> Vec<String> {
    let mut props = HashMap::new();
    let mut rest = Vec::new();
    let mut leading = true;
    for a in args {
        if leading && let Some(p) = a.strip_prefix("-D") {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            props.insert(k.to_string(), v.to_string());
        } else {
            leading = false;
            rest.push(a);
        }
    }
    PROPS.set(props).expect("properties set once");
    rest
}

/// `System.getProperty(key, def)`.
pub fn get(key: &str, def: &str) -> String {
    PROPS.get().and_then(|p| p.get(key).cloned()).unwrap_or_else(|| def.to_string())
}

/// `Boolean.getBoolean(key)`.
pub fn get_boolean(key: &str) -> bool {
    PROPS.get().and_then(|p| p.get(key)).is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

/// `Integer.getInteger(key, def)`: `Integer.decode` of the value, the default when it is missing or not a number.
pub fn get_integer(key: &str, def: i32) -> i32 {
    let Some(v) = PROPS.get().and_then(|p| p.get(key)) else {
        return def;
    };
    let (neg, body) = match v.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, v.strip_prefix('+').unwrap_or(v)),
    };
    let parsed = if let Some(h) =
        body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")).or_else(|| body.strip_prefix('#'))
    {
        i64::from_str_radix(h, 16).ok()
    } else if body.len() > 1 && body.starts_with('0') {
        i64::from_str_radix(&body[1..], 8).ok()
    } else {
        body.parse::<i64>().ok()
    };
    parsed.map(|n| if neg { -n } else { n }).and_then(|n| i32::try_from(n).ok()).unwrap_or(def)
}
