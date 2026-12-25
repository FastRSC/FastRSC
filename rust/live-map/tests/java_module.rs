//! live-map's Java tests, translated: `SameOriginTest`; and `BakedFiles.takesGzip` against vectors frozen from Java.

mod same_origin_test {
    use fastrsc_live_map::same_origin::allowed;

    #[test]
    fn a_page_of_the_gui_itself_may_open_the_socket() {
        assert!(allowed("https://gui.example.com", Some("gui.example.com")));
        assert!(allowed("https://GUI.example.com", Some("gui.example.com")));
        assert!(allowed("http://localhost:5173", Some("localhost:5173")));
    }

    #[test]
    fn a_page_of_any_other_origin_may_not() {
        assert!(!allowed("https://evil.example.com", Some("gui.example.com")));
        assert!(!allowed("https://gui.example.com.evil.net", Some("gui.example.com")));
        assert!(!allowed("http://localhost:5173", Some("localhost:8765")));
        assert!(!allowed("null", Some("gui.example.com")), "a sandboxed frame");
        assert!(!allowed("https://gui.example.com", None));
    }
}

/// `BakedFiles.takesGzip` over the cases `tests/java/TakesGzipVectors.java` ran through the Java method's body.
mod takes_gzip_vectors {
    use fastrsc_live_map::assets::baked_files::{Unreadable, takes_gzip};

    fn unescape(s: &str) -> String {
        s.replace("\\u0660", "\u{0660}").replace("\\u00a0", "\u{00a0}").replace("\\t", "\t").replace("\\\\", "\\")
    }

    #[test]
    fn every_case_answers_as_java_did() {
        let mut lines = include_str!("vectors/takes_gzip.txt").split('\n');
        let mut cases = 0;
        while let Some(head) = lines.next().filter(|l| !l.is_empty()) {
            let n: usize = head.strip_prefix("case ").expect(head).parse().expect(head);
            let values: Vec<String> = (0..n).map(|_| unescape(lines.next().expect("a value"))).collect();
            let want = lines.next().expect("the answer");
            let got = match takes_gzip(values.iter().map(String::as_str)) {
                Ok(b) => b.to_string(),
                Err(Unreadable::Number) => "NumberFormatException".to_string(),
                Err(Unreadable::Coding) => "ArrayIndexOutOfBoundsException".to_string(),
            };
            assert_eq!(want, got, "{values:?}");
            cases += 1;
        }
        assert_eq!(47, cases);
    }
}
