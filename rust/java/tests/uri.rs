//! `uri` against the JDK's `java.net.URI` (tests/java/UriVectors.java): each string's components, or its refusal's
//! message, reason and index.

mod common;
use common::*;
use fastrsc_java::uri::Uri;

fn opt(field: &str) -> Option<String> {
    (field != "\\N").then(|| text(field))
}

#[test]
fn parses_as_the_jdk_parses() {
    let mut cases = 0;
    for l in lines("uri.txt") {
        let input = text(&l[1]);
        let got = Uri::parse(&input);
        match l[0].as_str() {
            "ok" => {
                let u = got.unwrap_or_else(|e| panic!("{input:?}: refused: {}", e.message()));
                let fields = [
                    u.scheme().map(str::to_string),
                    u.raw_authority().map(str::to_string),
                    u.raw_user_info().map(str::to_string),
                    u.host().map(str::to_string),
                ];
                let want = [opt(&l[2]), opt(&l[3]), opt(&l[4]), opt(&l[5])];
                assert_eq!(want, fields, "{input:?}: scheme, authority, user info, host");
                assert_eq!(int::<i32>(&l[6]), u.port(), "{input:?}: port");
                assert_eq!(
                    [opt(&l[7]), opt(&l[8]), opt(&l[9])],
                    [
                        u.raw_path().map(str::to_string),
                        u.raw_query().map(str::to_string),
                        u.raw_fragment().map(str::to_string),
                    ],
                    "{input:?}: path, query, fragment"
                );
                assert_eq!(text(&l[10]), u.raw_scheme_specific_part(), "{input:?}: scheme-specific part");
                assert_eq!(text(&l[11]), u.to_string(), "{input:?}: toString");
            }
            _ => {
                let e = got.map(|u| format!("{u:?}")).expect_err(&format!("{input:?}: parsed"));
                assert_eq!(
                    (text(&l[2]), text(&l[3]), int::<i32>(&l[4])),
                    (e.message(), e.reason.clone(), e.index),
                    "{input:?}"
                );
            }
        }
        cases += 1;
    }
    assert!(cases > 5000, "{cases} cases");
}
