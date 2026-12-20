//! Text as JavaScript makes it (bot_lang::text), against what node made of the corpus's vectors.

mod replay;

use bot_lang::text;
use serde_json::Value as Json;

fn rows<'a>(vectors: &'a Json, k: &str) -> &'a [Json] {
    let rows = vectors[k].as_array().unwrap_or_else(|| panic!("no {k} vectors"));
    assert!(rows.len() > 1000, "{k}: {} vectors", rows.len());
    rows
}

fn s(j: &Json) -> &str {
    j.as_str().expect("text")
}

#[test]
fn text_reads_as_javascript_writes_it() {
    let vectors = &replay::corpus().vectors;
    for r in rows(vectors, "numbers") {
        let x = f64::from_bits(u64::from_str_radix(s(&r[0]), 16).expect("bits"));
        let mut got = String::new();
        text::js_num(&mut got, x);
        assert_eq!(got, s(&r[1]), "String({x:e})");
    }
    for r in rows(vectors, "words") {
        assert_eq!(text::words(s(&r[0])), s(&r[1]), "words({})", r[0]);
    }
    for r in rows(vectors, "quoted") {
        let mut got = String::new();
        text::json_str(&mut got, s(&r[0]));
        assert_eq!(got, s(&r[1]), "JSON.stringify({})", r[0]);
    }
    for r in rows(vectors, "replaced") {
        assert_eq!(text::replace_dollar("no $ carried", s(&r[0])), s(&r[1]), "replace with {}", r[0]);
    }
    for r in rows(vectors, "compared") {
        let (a, b) = (s(&r[0]), s(&r[1]));
        assert_eq!(text::utf16_cmp(a, b).is_lt(), r[2].as_bool().unwrap(), "{a:?} < {b:?}");
        let needle: String = b.encode_utf16().take(2).collect::<Vec<u16>>().pipe(|u| String::from_utf16_lossy(&u));
        if !needle.contains('\u{fffd}') {
            assert_eq!(text::utf16_index_of(a, &needle), r[3].as_f64().unwrap(), "{a:?}.indexOf({needle:?})");
        }
        assert_eq!(text::utf16_len(a) as f64, r[4].as_f64().unwrap(), "{a:?}.length");
    }
    for r in rows(vectors, "capped") {
        assert_eq!(text::cap(s(&r[0])), s(&r[1]), "cap({})", r[0]);
        assert_eq!(text::js_trim(s(&r[0])), s(&r[2]), "trim({})", r[0]);
    }
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}

impl<T> Pipe for T {}
