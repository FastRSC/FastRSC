//! `java.util.regex` and `String`'s methods over it, against the JDK's.

mod common;
use common::*;
use fastrsc_java::regex::{self, Error, Pattern, PatternSyntaxError, SyntaxKind};
use fastrsc_java::string;

/// A text as `Vectors.text` writes it.
fn written(units: &[u16]) -> String {
    let mut out = String::new();
    for &u in units {
        if (0x20..0x7F).contains(&u) && u != b'\\' as u16 && u != b'|' as u16 {
            out.push(u as u8 as char);
        } else {
            out.push_str(&format!("\\u{u:04x}"));
        }
    }
    out
}

fn spans(m: &regex::Matcher) -> String {
    let span = |g| m.span(g).map_or("-1,-1".to_string(), |(s, e)| format!("{s},{e}"));
    (0..=m.group_count()).map(span).collect::<Vec<_>>().join(";")
}

fn outcome(result: Result<Vec<u16>, Error>) -> String {
    match result {
        Ok(units) => format!("={}", written(&units)),
        Err(Error::IllegalArgument(_)) => "E:IllegalArgumentException".to_string(),
        Err(Error::IndexOutOfBounds(_)) => "E:IndexOutOfBoundsException".to_string(),
        Err(e) => format!("E:{e:?}"),
    }
}

/// What the `str` form must answer where the units form answers `result`.
fn as_text(result: &Result<Vec<u16>, Error>) -> Result<String, Error> {
    match result {
        Ok(units) => String::from_utf16(units).map_err(|_| Error::LoneSurrogate),
        Err(e) => Err(e.clone()),
    }
}

fn joined(pieces: &[Vec<u16>]) -> String {
    pieces.iter().map(|p| written(p) + "|").collect()
}

struct Tally {
    patterns: usize,
    lines: usize,
    wrong: Vec<String>,
}

impl Tally {
    fn check(&mut self, got: &str, want: &str, what: impl Fn() -> String) {
        self.lines += 1;
        if got != want && self.wrong.len() < 40 {
            self.wrong.push(format!("{}: {got} for {want}", what()));
        } else if got != want {
            self.wrong.push(String::new());
        }
    }
}

const STACK: usize = 1 << 20;
const LIMITS: [i32; 5] = [-1, 0, 1, 2, 5];

/// The lines of one section of `regex.txt`, each pattern's held to the JDK's.
fn check_section(section: &str) -> Tally {
    let all = lines("regex.txt");
    let ends: Vec<usize> = all.iter().enumerate().filter(|(_, l)| l[0] == "end").map(|(i, _)| i).collect();
    let at = ends.iter().position(|&i| all[i][1] == section).unwrap_or_else(|| panic!("no section {section}"));
    let from = if at == 0 { 0 } else { ends[at - 1] + 1 };
    let mut tally = Tally { patterns: 0, lines: 0, wrong: Vec::new() };
    let mut pattern: Option<Pattern> = None;
    let mut flags = 0;
    let mut source = String::new();
    for l in &all[from..ends[at]] {
        match l[0].as_str() {
            "p" => {
                flags = int::<u32>(&l[1]);
                source = text(&l[2]);
                let compiled = Pattern::compile_with(&source, flags);
                let got = match &compiled {
                    Ok(p) => format!("ok {} 0", p.group_count()),
                    Err(PatternSyntaxError { kind: SyntaxKind::Syntax, description, index, .. }) => {
                        format!("E {} {index}", written(&description.encode_utf16().collect::<Vec<_>>()))
                    }
                    Err(e) => format!("unsupported: {}", e.description),
                };
                tally.patterns += 1;
                tally.check(&got, &format!("{} {} {}", l[3], l[4], l[5]), || format!("compile {}", l[2]));
                pattern = compiled.ok();
            }
            "q" => {
                let s = text(&l[1]);
                tally.check(&regex::quote(&s), &text(&l[2]), || format!("quote {}", l[1]));
                tally.check(&regex::quote_replacement(&s), &text(&l[3]), || format!("quoteReplacement {}", l[1]));
            }
            _ if pattern.is_none() => {}
            "m" => {
                let p = pattern.as_ref().expect("a pattern");
                let input = units(&l[1]);
                let mut m = p.matcher_utf16(&input);
                let whole = match m.matches() {
                    Ok(true) => spans(&m),
                    Ok(false) => "-".to_string(),
                    Err(e) => format!("E:{e:?}"),
                };
                tally.check(&whole, &l[2], || format!("{} matches {}", l[1], source));
                let mut m = p.matcher_utf16(&input);
                let mut found = String::new();
                loop {
                    match m.find() {
                        Ok(true) => found += &(spans(&m) + "/"),
                        Ok(false) => break,
                        Err(e) => {
                            found = format!("E:{e:?}");
                            break;
                        }
                    }
                }
                tally.check(&found, &l[3], || format!("finds of {} in {}", source, l[1]));
                if let Some(input) = try_text(&l[1]) {
                    tally.check(
                        &format!("{:?}", p.matches(&input)),
                        &format!("{:?}", Ok::<bool, Error>(l[2] != "-")),
                        || format!("{} matches {} as text", l[1], source),
                    );
                    if flags == 0 {
                        assert_eq!(regex::matches(&input, &source), p.matches(&input));
                    }
                }
            }
            "r" => {
                let p = pattern.as_ref().expect("a pattern");
                let (input, replacement) = (units(&l[1]), units(&l[2]));
                let all = p.replace_all_utf16(&input, &replacement);
                let first = p.replace_first_utf16(&input, &replacement);
                if let (Some(input), Some(replacement)) = (try_text(&l[1]), try_text(&l[2])) {
                    let (got_all, got_first) =
                        (p.replace_all(&input, &replacement), p.replace_first(&input, &replacement));
                    tally.check(&format!("{got_all:?}"), &format!("{:?}", as_text(&all)), || {
                        format!("replaceAll as text in {}", l[1])
                    });
                    tally.check(&format!("{got_first:?}"), &format!("{:?}", as_text(&first)), || {
                        format!("replaceFirst as text in {}", l[1])
                    });
                    if flags == 0 {
                        assert_eq!(regex::replace_all(&input, &source, &replacement), got_all);
                        assert_eq!(regex::replace_first(&input, &source, &replacement), got_first);
                    }
                }
                tally.check(&outcome(all), &l[3], || format!("{} replaceAll({}, {})", l[1], source, l[2]));
                tally.check(&outcome(first), &l[4], || format!("{} replaceFirst({}, {})", l[1], source, l[2]));
            }
            "s" => {
                let p = pattern.as_ref().expect("a pattern");
                let input = units(&l[1]);
                let mut want = String::new();
                for (k, &limit) in LIMITS.iter().enumerate() {
                    if l[2 + 2 * k] != "=" {
                        want = format!("{} {}", l[2 + 2 * k], l[3 + 2 * k]);
                    }
                    let pieces = p.split_utf16(&input, limit);
                    let got = match &pieces {
                        Ok(pieces) => format!("{} {}", pieces.len(), joined(pieces)),
                        Err(e) => format!("E:{e:?}"),
                    };
                    tally.check(&got, &want, || format!("{} split({}, {limit})", l[1], source));
                    let Some(input) = try_text(&l[1]) else { continue };
                    let as_text: Result<Vec<String>, Error> = pieces.and_then(|pieces| {
                        pieces.iter().map(|p| String::from_utf16(p).map_err(|_| Error::LoneSurrogate)).collect()
                    });
                    let owned =
                        |r: Result<Vec<&str>, Error>| r.map(|v| v.into_iter().map(str::to_string).collect::<Vec<_>>());
                    tally.check(&format!("{:?}", owned(p.split(&input, limit))), &format!("{as_text:?}"), || {
                        format!("{} split({}, {limit}) as text", l[1], source)
                    });
                    if flags == 0 {
                        tally.check(
                            &format!("{:?}", owned(regex::split(&input, &source, limit))),
                            &format!("{as_text:?}"),
                            || format!("{} String.split({}, {limit})", l[1], source),
                        );
                    }
                }
            }
            other => panic!("a {other} line"),
        }
    }
    let shown: Vec<&String> = tally.wrong.iter().filter(|w| !w.is_empty()).collect();
    assert!(
        tally.wrong.is_empty(),
        "{} of {} wrong:\n{}",
        tally.wrong.len(),
        tally.lines,
        shown.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")
    );
    tally
}

#[test]
fn the_servers_patterns_match_as_javas_do() {
    let tally = check_section("surveyed");
    assert!(tally.patterns > 90 && tally.lines > 100_000, "{} patterns, {} checks", tally.patterns, tally.lines);
}

#[test]
fn written_patterns_match_as_javas_do() {
    let tally = check_section("written");
    assert!(tally.patterns > 370 && tally.lines > 40_000, "{} patterns, {} checks", tally.patterns, tally.lines);
}

#[test]
fn generated_patterns_match_as_javas_do() {
    let tally = check_section("generated");
    assert!(tally.patterns == 2600 && tally.lines > 150_000, "{} patterns, {} checks", tally.patterns, tally.lines);
}

#[test]
fn what_is_no_pattern_is_refused_as_java_refuses_it() {
    let tally = check_section("soup");
    assert!(tally.patterns == 1500 && tally.lines > 5000, "{} patterns, {} checks", tally.patterns, tally.lines);
}

#[test]
fn a_literal_target_is_replaced_as_java_replaces_it() {
    let cases = of_kind("regex.txt", "lit");
    for l in &cases {
        let (s, target, with) = (text(&l[0]), text(&l[1]), text(&l[2]));
        let want = String::from_utf16(&units(&l[3])).map_err(|_| Error::LoneSurrogate);
        assert_eq!(string::replace(&s, &target, &with), want, "{} replace({}, {})", l[0], l[1], l[2]);
        if !target.is_empty() {
            assert_eq!(Ok(s.replace(&target, &with)), want, "{} str::replace({}, {})", l[0], l[1], l[2]);
        }
    }
    assert!(cases.len() >= 400);
}

#[test]
fn what_is_not_implemented_is_refused() {
    for regex in [
        "\\Ga",
        "\\X",
        "\\N{LATIN SMALL LETTER A}",
        "\\b{g}",
        "(?u)a",
        "(?x) a",
        "(?c)a",
        "(?U)\\w",
        "(?i-u)a",
        "\\p{Lu}",
        "\\p{IsLatin}",
        "\\p{InGreek}",
        "\\p{sc=Latin}",
        "\\P{Sc}",
        "[\\p{Lu}]",
        "\\uD83D",
        "[\\uDC00-\\uDFFF]",
        "\\x{D800}",
    ] {
        match Pattern::compile(regex) {
            Err(e) => assert_eq!(e.kind, SyntaxKind::Unsupported, "{regex}: {e}"),
            Ok(_) => panic!("{regex} compiled"),
        }
    }
    for flags in [0x04, 0x10, 0x40, 0x80, 0x100, 0x200] {
        assert_eq!(
            Pattern::compile_with("a", flags).map(|_| ()).map_err(|e| e.kind),
            Err(SyntaxKind::Unsupported),
            "flags {flags:#x}"
        );
    }
}

/// The JDK throws `StackOverflowError` somewhere past this depth; where is the thread's stack's to say.
#[test]
fn a_match_that_nests_too_deep_is_refused_and_not_followed() {
    let long = "ab".repeat(200_000);
    let run = move || {
        let p = Pattern::compile("(a|b)*c").expect("a pattern");
        assert_eq!(p.matches(&long), Err(Error::StackOverflow));
        assert_eq!(p.replace_all(&long, "x"), Err(Error::StackOverflow));
        assert_eq!(Pattern::compile("(?:a|b)*").expect("a pattern").matches(&"ab".repeat(500)), Ok(true));
        let nested = "(".repeat(5000) + "a" + &")".repeat(5000);
        let refused = Pattern::compile(&nested).expect_err("too deep a pattern");
        assert_eq!(refused.kind, SyntaxKind::Unsupported);
        let nested = "(?:".repeat(200) + "[a[b[c]]]" + &")".repeat(200);
        assert_eq!(
            Pattern::compile(&("[".repeat(197) + "a" + &"]".repeat(197))).expect("a pattern").matches("a"),
            Ok(true)
        );
        assert_eq!(Pattern::compile(&nested).map(|_| ()).map_err(|e| e.kind), Err(SyntaxKind::Unsupported));
    };
    // The smallest stack a thread of the server has.
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(run)
        .expect("a thread")
        .join()
        .expect("no overflow of the real stack");
}

#[test]
fn a_matcher_gives_its_groups_as_text() {
    let p = Pattern::compile("(?<word>\\p{IsAlphabetic}+)(\\d)?").expect("a pattern");
    let mut m = p.matcher("x1 \u{10400}\u{e9}");
    assert_eq!(m.find(), Ok(true));
    assert_eq!((m.group(0), m.group(1), m.group(2)), (Ok(Some("x1")), Ok(Some("x")), Ok(Some("1"))));
    assert_eq!(m.named_group("word"), Some(1));
    assert_eq!(m.find(), Ok(true));
    assert_eq!((m.start(0), m.end(0)), (Some(3), Some(6)));
    assert_eq!((m.group(1), m.group(2)), (Ok(Some("\u{10400}\u{e9}")), Ok(None)));
    assert_eq!(m.find(), Ok(false));
    assert_eq!(m.group(0), Ok(None));
    // An empty match after a code point's first unit: the JDK's pieces are its halves.
    assert_eq!(regex::split("\u{1F600}", "", 0), Err(Error::LoneSurrogate));
    assert_eq!(regex::replace_all("\u{1F600}", "x*", "-"), Err(Error::LoneSurrogate));
    assert_eq!(regex::replace_all("\u{1F600}", "x*", ""), Ok("\u{1F600}".to_string()));
}
