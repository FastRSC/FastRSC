//! Json and Order against Java's own, from the vectors Java wrote (tests/parity/AdminApiProof.java `json` and
//! `order`): each input read and written again, or refused with the same message; each list's column picked each way,
//! its SQL, its cursor, and the cursors it refuses.

use fastrsc_admin::accounts::Refused;
use fastrsc_admin::json::{self, Value};
use fastrsc_admin::order::{Columns, Type, column, key, or_empty};

/// A vectors line's text: `\\`, `\r`, `\n`, `\t` and `\xHH` (a character) unescaped.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next().expect("an escape") {
            '\\' => out.push('\\'),
            'r' => out.push('\r'),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).expect("hex")).expect("a character"));
            }
            e => panic!("escape \\{e}"),
        }
    }
    out
}

/// `s` on one line, as the vectors write it.
fn escape(s: &str) -> String {
    let mut b = String::new();
    for c in s.chars() {
        match c {
            '\\' => b.push_str("\\\\"),
            '\r' => b.push_str("\\r"),
            '\n' => b.push_str("\\n"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => b.push_str(&format!("\\x{:02x}", c as u32)),
            c => b.push(c),
        }
    }
    b
}

#[test]
fn json_reads_and_writes_as_javas() {
    let frozen = include_str!("vectors/json.pairs");
    let mut out = String::new();
    for line in frozen.lines() {
        let Some(input) = line.strip_prefix("? ") else { continue };
        out.push_str(line);
        out.push('\n');
        match json::read(&unescape(input)) {
            Ok(v) => out.push_str(&format!("= {}\n", escape(&json::write(&v)))),
            Err(e) => out.push_str(&format!("! {}\n", escape(&e.message))),
        }
    }
    assert_eq!(out, frozen);
}

fn lists() -> Vec<(&'static str, Columns)> {
    vec![
        (
            "sessions",
            Columns::of(
                "login",
                vec![key("s.login_ms", Type::Long), key("s.instance", Type::Long), key("s.seq", Type::Long)],
                vec![
                    column("login", true, vec![key("s.login_ms", Type::Long)]),
                    column("account", false, vec![key("lower(coalesce(a.username, s.username))", Type::Text)]),
                    column("world", false, vec![key("s.world", Type::Long)]),
                    column(
                        "lasted",
                        true,
                        vec![
                            key("s.logout_ms IS NULL", Type::Bool),
                            key(
                                "CASE WHEN s.logout_ms IS NULL THEN -s.login_ms ELSE s.logout_ms - s.login_ms END",
                                Type::Long,
                            ),
                        ],
                    ),
                    column(
                        "end",
                        false,
                        vec![or_empty(
                            "CASE WHEN s.logout_ms IS NULL THEN 'online' ELSE s.logout_reason::text END",
                            Type::Text,
                        )],
                    ),
                    column(
                        "client",
                        false,
                        vec![or_empty("lower(s.client_family)", Type::Text), key("s.client_version", Type::Long)],
                    ),
                    column("ip", false, vec![or_empty("s.net", Type::Inet)]),
                ],
            ),
        ),
        (
            "handovers",
            Columns::of(
                "when",
                vec![
                    key("x.at", Type::Time),
                    key("x.pairing", Type::Long),
                    key("x.item_id", Type::Long),
                    key("x.giver", Type::Long),
                ],
                vec![
                    column("when", true, vec![key("x.at", Type::Time)]),
                    column("gave", true, vec![key("x.gave", Type::Bool)]),
                    column("with", false, vec![or_empty("lower(x.other)", Type::Text)]),
                    column("item", false, vec![key("x.item_id", Type::Long)]),
                    column("amount", true, vec![key("x.amount", Type::Long)]),
                    column("cause", false, vec![key("x.cause", Type::Text)]),
                    column("world", false, vec![key("x.world", Type::Long)]),
                ],
            ),
        ),
    ]
}

/// `Arrays.toString` of a cursor's values.
fn shown(values: &[Value]) -> String {
    let parts: Vec<String> = values
        .iter()
        .map(|v| match v {
            Value::Str(s) => s.clone(),
            other => json::write(other),
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

fn refused(r: &Refused) -> String {
    format!("{} {}", r.kind().name(), r.message())
}

#[test]
fn order_makes_javas_sql_and_cursors() {
    let frozen = include_str!("vectors/order.pairs");
    let mut w = String::new();
    for (list, cols) in lists() {
        let mut names: Vec<&str> = cols.names();
        names.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
        names.insert(0, "-");
        names.push("nope");
        for name in names {
            for desc in [None, Some(false), Some(true)] {
                let shown_desc = desc.map_or("null".to_string(), |d| d.to_string());
                w.push_str(&format!("pick {list} {name} {shown_desc}\n"));
                let s = match cols.pick_shown(if name == "-" { None } else { Some(name) }, desc, |n| n != "ip") {
                    Ok(s) => s,
                    Err(e) => {
                        w.push_str(&format!("! {}\n", refused(&e)));
                        continue;
                    }
                };
                w.push_str(&format!("select {}\n", s.select()));
                w.push_str(&format!("orderBy {}\n", s.order_by()));
                w.push_str(&format!("after {}\n", s.after()));
                let values: Vec<Value> = s
                    .keys()
                    .iter()
                    .enumerate()
                    .map(|(i, k)| match k.ty {
                        Type::Long | Type::Time => Value::Long(i as i64 * 1000 - 7),
                        Type::Bool => Value::Bool(i % 2 == 0),
                        Type::Text | Type::Inet => Value::Str(format!("v\"{i}")),
                    })
                    .collect();
                let cursor = s.cursor(&values);
                w.push_str(&format!("cursor {cursor}\n"));
                w.push_str(&format!("open {}\n", shown(&s.open(&cursor).expect("its own cursor"))));
                let nulls = if values.is_empty() {
                    "[]".to_string()
                } else {
                    format!("[null{}]", ",0".repeat(values.len() - 1))
                };
                let bad = [
                    "x".to_string(),
                    "{}".to_string(),
                    cursor.replace(&format!("\"desc\":{}", s.desc()), &format!("\"desc\":{}", !s.desc())),
                    cursor.replace('[', "[1,"),
                    format!("{{\"sort\":\"{}\",\"desc\":{},\"after\":{nulls}}}", s.column().name(), s.desc()),
                ];
                for b in bad {
                    match s.open(&b) {
                        Ok(_) => w.push_str(&format!("opened {b}\n")),
                        Err(e) => w.push_str(&format!("refused {}\n", refused(&e))),
                    }
                }
            }
        }
    }
    assert_eq!(w, frozen);
}
