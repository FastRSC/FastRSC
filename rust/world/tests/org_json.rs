//! The org.json reader against org.json itself: `vectors/org_json.txt` is what the Java module's `OrgJsonVectors`
//! writes with org.json 20190722, each text's tree or exception and what the getters answer for each key.

use fastrsc_world::org_json::{JSONObject, Value};
use fastrsc_world::shape::quote;

const VECTORS: &str = include_str!("vectors/org_json.txt");

/// The string a vector line quotes at its start, and the rest of the line.
fn unquote(s: &str) -> (String, &str) {
    let body = s.strip_prefix('"').expect("a quoted string");
    let end = body.find('"').expect("a closing quote");
    let mut units = Vec::new();
    let mut rest = &body[..end];
    while !rest.is_empty() {
        if let Some(escape) = rest.strip_prefix("\\u") {
            units.push(u16::from_str_radix(&escape[..4], 16).expect("four hex digits"));
            rest = &escape[4..];
        } else {
            units.push(rest.as_bytes()[0] as u16);
            rest = &rest[1..];
        }
    }
    (String::from_utf16(&units).expect("no lone surrogate in a vector"), &body[end + 1..])
}

fn quoted(s: &str) -> String {
    let mut out = String::new();
    quote(s, &mut out);
    out
}

fn render(v: &Value) -> String {
    match v {
        Value::Null => "N".to_string(),
        Value::Boolean(b) => format!("B{b}"),
        Value::Integer(i) => format!("I{i}"),
        Value::Long(l) => format!("L{l}"),
        Value::Double(d) => format!("D{:016x}", d.to_bits()),
        Value::String(s) => format!("S{}", quoted(s)),
        Value::Object(o) => render_object(o),
        Value::Array(a) => {
            let mut out = "[".to_string();
            for i in 0..a.length() {
                out.push_str(&render(a.get(i).expect("an element")));
                out.push(',');
            }
            out + "]"
        }
    }
}

fn render_object(o: &JSONObject) -> String {
    let mut out = "{".to_string();
    for k in o.get_names().unwrap_or_default() {
        out.push_str(&quoted(k));
        out.push(':');
        out.push_str(&render(o.get(k).expect("a named value")));
        out.push(',');
    }
    out + "}"
}

fn got<T>(value: Result<T, fastrsc_world::org_json::JSONException>, show: impl Fn(T) -> String) -> String {
    match value {
        Ok(v) => show(v),
        Err(e) => format!("!{}", quoted(&e.message)),
    }
}

#[test]
fn reads_what_org_json_reads() {
    let mut lines = VECTORS.lines().peekable();
    let mut texts = 0;
    while let Some(line) = lines.next() {
        let (text, _) = unquote(line.strip_prefix("text ").expect("a text line"));
        texts += 1;
        let outcome = lines.next().expect("a text's outcome");
        let o = match JSONObject::parse(&text) {
            Ok(o) => o,
            Err(e) => {
                assert_eq!(outcome, format!("error {}", quoted(&e.message)), "{text:?}");
                continue;
            }
        };
        assert_eq!(outcome, format!("tree {}", render_object(&o)), "{text:?}");
        for k in o.get_names().unwrap_or_default() {
            let ours = format!(
                "key {} int={} long={} boolean={} string={} array={} object={}",
                quoted(k),
                got(o.get_int(k), |v| v.to_string()),
                got(o.get_long(k), |v| v.to_string()),
                got(o.get_boolean(k), |v| v.to_string()),
                got(o.get_string(k), quoted),
                got(o.get_json_array(k), |a| a.length().to_string()),
                got(o.get_json_object(k), |o| o.get_names().map_or(0, |names| names.len()).to_string()),
            );
            assert_eq!(lines.next(), Some(ours.as_str()), "{text:?}");
        }
        assert!(lines.peek().is_none_or(|l| l.starts_with("text ")), "{text:?} has keys the reader lacks");
    }
    assert!(texts >= 50, "{texts} texts");
}
