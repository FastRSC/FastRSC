//! The map's JSON against Jackson's own answers: `vectors/json-vectors.txt`, written by `vectors/JsonVectors.java`
//! against the server's jar. Every read, every accessor of every node read, every write.

use fastrsc_map::json::{Node, Value, quote};

/// A vector field back to its text: `\\` and `\uXXXX` undone; none when it holds a lone surrogate, which a Rust
/// string cannot.
fn unescape(s: &str) -> Option<String> {
    let mut units: Vec<u16> = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            let mut b = [0u16; 2];
            units.extend_from_slice(c.encode_utf16(&mut b));
            continue;
        }
        match it.next() {
            Some('\\') => units.push(u16::from(b'\\')),
            Some('u') => {
                let hex: String = (0..4).filter_map(|_| it.next()).collect();
                units.push(u16::from_str_radix(&hex, 16).expect("hex"));
            }
            other => panic!("a bad escape {other:?} in {s}"),
        }
    }
    String::from_utf16(&units).ok()
}

fn node_at<'a>(root: &'a Node, path: &str) -> &'a Node {
    let mut n = root;
    for seg in path.split('/').skip(1) {
        n = if seg == "0x" {
            n.at(0)
        } else if let (true, Ok(i)) = (n.is_array(), seg.parse()) {
            n.at(i)
        } else {
            n.path(seg)
        };
    }
    n
}

fn shown(r: Option<&Node>) -> String {
    r.map_or_else(|| "null".to_string(), Node::to_json)
}

fn answer(n: &Node, what: &str) -> Result<String, &'static str> {
    const FAIL: &str = "JsonNodeException";
    Ok(match what {
        "kind" => n.kind().to_string(),
        "isNull" => n.is_null().to_string(),
        "isMissingNode" => n.is_missing().to_string(),
        "isArray" => n.is_array().to_string(),
        "isObject" => n.is_object().to_string(),
        "isIntegralNumber" => n.is_integral_number().to_string(),
        "isInt" => n.is_int().to_string(),
        "isLong" => n.is_long().to_string(),
        "isString" => n.is_string().to_string(),
        "isBoolean" => n.is_boolean().to_string(),
        "size" => n.size().to_string(),
        "asString()" => n.as_string().map_err(|_| FAIL)?,
        "asString(d)" => n.as_string_or("D"),
        "asInt()" => n.as_int().map_err(|_| FAIL)?.to_string(),
        "asInt(-1)" => n.as_int_or(-1).to_string(),
        "asLong()" => n.as_long().map_err(|_| FAIL)?.to_string(),
        "asLong(0)" => n.as_long_or(0).to_string(),
        "asBoolean(false)" => n.as_boolean_or(false).to_string(),
        "asBoolean(true)" => n.as_boolean_or(true).to_string(),
        "toString" => n.to_json(),
        "has(a)" => n.has("a").to_string(),
        "hasNonNull(a)" => n.has_non_null("a").to_string(),
        "get(a)" => shown(n.get("a")),
        "get(0)" => shown(n.get_index(0)),
        "iterate" => n.elements().map(|c| c.to_json() + ";").collect(),
        _ => panic!("an accessor the vectors name and the test does not: {what}"),
    })
}

fn written(kind: &str, input: &str) -> String {
    match kind {
        "String" => quote(input),
        "Integer" | "Long" => Value::Int(input.parse().expect("a whole number")).to_json(),
        "Boolean" => Value::Bool(input == "true").to_json(),
        "Double" => Value::Double(input.parse().expect("a double")).to_json(),
        "Map" => Value::Object(vec![
            ("b".into(), Value::Int(1)),
            ("a".into(), Value::Array(vec![Value::Bool(true), Value::str("x"), Value::Int(2)])),
            ("n".into(), Value::Null),
            (
                "c".into(),
                Value::Array(vec![
                    Value::Array(vec![Value::Int(1), Value::Int(2), Value::Int(3)]),
                    Value::object(vec![("k", Value::str("v"))]),
                ]),
            ),
        ])
        .to_json(),
        _ => panic!("a kind the test does not write: {kind}"),
    }
}

#[test]
fn reads_and_writes_as_jackson_does() {
    let text = include_str!("vectors/json-vectors.txt");
    let (mut reads, mut answers, mut writes, mut skipped) = (0, 0, 0, 0);
    let mut root: Option<Node> = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "read" => {
                root = None;
                let Some(input) = unescape(f[1]) else {
                    skipped += 1;
                    continue;
                };
                let got = Node::parse(&input);
                match f[2] {
                    "ok" => {
                        let n = got.unwrap_or_else(|e| panic!("{input:?} reads in Java, here {e:?}"));
                        assert_eq!(Some(n.to_json()), unescape(f[3]), "the tree of {input:?}");
                        root = Some(n);
                    }
                    "fails" => {
                        let e = got.expect_err(&format!("{input:?} fails in Java, reads here"));
                        assert_eq!(e.class(), f[3], "how {input:?} fails");
                    }
                    other => panic!("a read outcome {other}"),
                }
                reads += 1;
            }
            "node" => {
                let Some(r) = root.as_ref() else { continue };
                let n = node_at(r, f[1]);
                let got = answer(n, f[2]);
                match f[3] {
                    "ok" => match unescape(f[4]) {
                        Some(want) => assert_eq!(got, Ok(want), "{} at {:?} of {}", f[2], f[1], r.to_json()),
                        None => skipped += 1,
                    },
                    "fails" => assert_eq!(got, Err(f[4]), "{} at {:?} of {}", f[2], f[1], r.to_json()),
                    other => panic!("an answer outcome {other}"),
                }
                answers += 1;
            }
            "write" => {
                let (Some(input), Some(want)) = (unescape(f[2]), unescape(f[3])) else {
                    skipped += 1;
                    continue;
                };
                assert_eq!(written(f[1], &input), want, "{} {input:?} written", f[1]);
                writes += 1;
            }
            other => panic!("a vector line of kind {other}"),
        }
    }
    assert!(reads >= 70 && answers >= 6000 && writes >= 27, "{reads} reads, {answers} answers, {writes} writes");
    // The lone surrogates: one read (its tree) and one write.
    assert!(skipped <= 30, "{skipped} vector lines a Rust string cannot hold");
}
