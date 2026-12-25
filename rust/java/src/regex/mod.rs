//! `java.util.regex`, as much of it as the server's patterns use, and `String`'s methods built on it.
//!
//! A pattern compiles to the JDK's own node graph and matches as the JDK's nodes do, over UTF-16
//! units: the JDK may start a match between the two units of a code point outside the BMP (after an
//! empty match, in a look-behind), so its results can hold half of one. The `_utf16` forms give those
//! as they are; the `str` forms answer [`Error::LoneSurrogate`] for a result `str` cannot hold.
//!
//! Supported: literals, `\Q…\E`, the escapes `\0 \x \u \t \n \r \f \a \e \c`, `.`, classes with
//! ranges, negation, union and `&&`, `\d \D \s \S \w \W \h \H \v \V`, the POSIX and `java…`
//! properties and `IsAlphabetic`, `IsLetter`, `IsDigit`, `IsUppercase`, `IsLowercase`, `IsTitlecase`,
//! `IsWhite_Space` (the names are in `class.rs`), groups (capturing, named, `(?:)`, `(?>)`),
//! alternation, the greedy, reluctant and possessive quantifiers, `^ $ \A \z \Z \b \B \R`,
//! back-references, look-ahead and look-behind, and the flags `i m s d`, inline or given; `i` folds
//! ASCII letters alone, as the JDK does without `UNICODE_CASE`. Anything else
//! ([`SyntaxKind::Unsupported`]) is refused at compile: `\G`, `\X`, `\N{…}`, `\b{g}`, the flags
//! `u c x U` and `LITERAL`, the general categories but `L`, `Nd` and `Mn`, scripts and blocks, an escape
//! that spells a surrogate, and groups nested deeper than 200.
//!
//! A match recurses as the JDK's does and is refused ([`Error::StackOverflow`]) at 6000 nested
//! attempts, which take about 700 KB of stack: a group repeated over some 1500 pieces of the text.
//! The JDK throws `StackOverflowError` a few times deeper, where its thread's stack ends.

mod class;
mod exec;
mod parse;

use std::fmt;

use exec::{Abort, Exec, State};
use parse::Program;

pub const UNIX_LINES: u32 = 0x01;
pub const CASE_INSENSITIVE: u32 = 0x02;
pub const MULTILINE: u32 = 0x08;
pub const DOTALL: u32 = 0x20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SyntaxKind {
    /// The JDK throws `PatternSyntaxException`.
    Syntax,
    /// A construct this module does not implement; the JDK may compile it.
    Unsupported,
}

/// `PatternSyntaxException`: `description` and `index` are its `getDescription()` and `getIndex()`
/// where `kind` is [`SyntaxKind::Syntax`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PatternSyntaxError {
    pub kind: SyntaxKind,
    pub description: String,
    pub pattern: String,
    pub index: i32,
}

impl fmt::Display for PatternSyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.description)?;
        if self.index >= 0 {
            write!(f, " near index {}", self.index)?;
        }
        write!(f, ": {}", self.pattern)
    }
}

impl std::error::Error for PatternSyntaxError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    Syntax(PatternSyntaxError),
    /// `IllegalArgumentException` from a replacement string, with its message.
    IllegalArgument(String),
    /// `IndexOutOfBoundsException`: from a replacement string that names a group the pattern has not,
    /// or from a node that reads outside the text where the JDK's does.
    IndexOutOfBounds(String),
    /// The match nests deeper than this module follows it; the JDK throws `StackOverflowError`
    /// somewhere near.
    StackOverflow,
    /// The result holds half of a code point outside the BMP.
    LoneSurrogate,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Syntax(e) => e.fmt(f),
            Error::IllegalArgument(m) | Error::IndexOutOfBounds(m) => f.write_str(m),
            Error::StackOverflow => f.write_str("the match nests too deep"),
            Error::LoneSurrogate => f.write_str("the result holds a lone surrogate"),
        }
    }
}

impl std::error::Error for Error {}

impl From<PatternSyntaxError> for Error {
    fn from(e: PatternSyntaxError) -> Error {
        Error::Syntax(e)
    }
}

/// `java.util.regex.Pattern`.
#[derive(Debug)]
pub struct Pattern {
    prog: Program,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(units: &[u16]) -> Result<String, Error> {
    String::from_utf16(units).map_err(|_| Error::LoneSurrogate)
}

impl Pattern {
    /// `Pattern.compile(regex)`.
    pub fn compile(regex: &str) -> Result<Pattern, PatternSyntaxError> {
        Pattern::compile_with(regex, 0)
    }

    /// `Pattern.compile(regex, flags)`, the flags the JDK's constants: [`CASE_INSENSITIVE`],
    /// [`MULTILINE`], [`DOTALL`], [`UNIX_LINES`].
    pub fn compile_with(regex: &str, flags: u32) -> Result<Pattern, PatternSyntaxError> {
        Ok(Pattern { prog: parse::compile(regex, flags as i32)? })
    }

    /// `Matcher.groupCount()`: the capturing groups.
    pub fn group_count(&self) -> usize {
        self.prog.group_count - 1
    }

    /// `Pattern.matcher(input)`.
    pub fn matcher<'p, 't>(&'p self, input: &'t str) -> Matcher<'p, 't> {
        let mut m = self.matcher_utf16(&units(input));
        m.source = Some(input);
        m
    }

    pub fn matcher_utf16(&self, input: &[u16]) -> Matcher<'_, 'static> {
        i32::try_from(input.len()).expect("a text of under 2^31 units");
        Matcher {
            pattern: self,
            text: input.to_vec(),
            source: None,
            offsets: None,
            st: State {
                first: -1,
                last: 0,
                groups: vec![-1; self.prog.group_count * 2],
                locals: vec![-1; self.prog.local_count],
                locals_pos: vec![None; self.prog.local_tcn_count],
            },
            append_position: 0,
        }
    }

    /// `Matcher.matches()`: whether the whole input matches.
    pub fn matches(&self, input: &str) -> Result<bool, Error> {
        self.matcher(input).matches()
    }

    /// `Matcher.replaceAll(replacement)`.
    pub fn replace_all(&self, input: &str, replacement: &str) -> Result<String, Error> {
        text(&self.replace_all_utf16(&units(input), &units(replacement))?)
    }

    /// `Matcher.replaceFirst(replacement)`.
    pub fn replace_first(&self, input: &str, replacement: &str) -> Result<String, Error> {
        text(&self.replace_first_utf16(&units(input), &units(replacement))?)
    }

    pub fn replace_all_utf16(&self, input: &[u16], replacement: &[u16]) -> Result<Vec<u16>, Error> {
        self.replace(input, replacement, true)
    }

    pub fn replace_first_utf16(&self, input: &[u16], replacement: &[u16]) -> Result<Vec<u16>, Error> {
        self.replace(input, replacement, false)
    }

    fn replace(&self, input: &[u16], replacement: &[u16], all: bool) -> Result<Vec<u16>, Error> {
        let mut m = self.matcher_utf16(input);
        let mut out = Vec::with_capacity(input.len());
        while m.find()? {
            m.append_replacement(&mut out, replacement)?;
            if !all {
                break;
            }
        }
        out.extend_from_slice(&m.text[m.append_position..]);
        Ok(out)
    }

    /// `Pattern.split(input, limit)`.
    pub fn split<'t>(&self, input: &'t str, limit: i32) -> Result<Vec<&'t str>, Error> {
        let mut m = self.matcher(input);
        let spans = split_spans(m.text.len(), limit, || m.next_span())?;
        spans.into_iter().map(|(from, to)| m.slice(from, to)).collect()
    }

    pub fn split_utf16(&self, input: &[u16], limit: i32) -> Result<Vec<Vec<u16>>, Error> {
        let mut m = self.matcher_utf16(input);
        let spans = split_spans(input.len(), limit, || m.next_span())?;
        Ok(spans.into_iter().map(|(from, to)| input[from..to].to_vec()).collect())
    }
}

/// `Pattern.split` and `String.split`'s fastpath, which are one rule over where the delimiters are:
/// the pieces of a text of `len`, as spans. `limit` above zero is the most pieces, the last the rest
/// of the text; at zero the trailing empty pieces are dropped; an empty match at the start gives no
/// empty first piece; a text with no delimiter is its one piece.
fn split_spans<E>(
    len: usize,
    limit: i32,
    mut next_match: impl FnMut() -> Result<Option<(usize, usize)>, E>,
) -> Result<Vec<(usize, usize)>, E> {
    let limited = limit > 0;
    let most = limit.max(0) as usize;
    let mut index = 0;
    let mut pieces = Vec::new();
    while let Some((start, end)) = next_match()? {
        if !limited || pieces.len() < most - 1 {
            if index == 0 && start == 0 && end == 0 {
                continue;
            }
            pieces.push((index, start));
            index = end;
        } else if pieces.len() == most - 1 {
            pieces.push((index, len));
            index = end;
            break;
        }
    }
    if index == 0 {
        return Ok(vec![(0, len)]);
    }
    if !limited || pieces.len() < most {
        pieces.push((index, len));
    }
    if limit == 0 {
        while pieces.last().is_some_and(|&(from, to)| from == to) {
            pieces.pop();
        }
    }
    Ok(pieces)
}

/// `String.split(regex, limit)` where the regex is the one character `delimiter`, which is what the
/// JDK's fastpath does for a one-character regex that is no metacharacter.
pub fn split_char(s: &str, delimiter: char, limit: i32) -> Vec<&str> {
    let mut found = s.match_indices(delimiter).map(|(at, d)| (at, at + d.len()));
    let spans =
        split_spans::<std::convert::Infallible>(s.len(), limit, || Ok(found.next())).unwrap_or_else(|e| match e {});
    spans.into_iter().map(|(from, to)| &s[from..to]).collect()
}

/// The character `String.split` takes its fastpath for: a regex of one character that is none of
/// `.$|()[{^?*+\`, or of a backslash and a character that is no ASCII letter or digit.
fn fastpath_delimiter(regex: &str) -> Option<char> {
    let mut chars = regex.chars();
    let (first, second, third) = (chars.next()?, chars.next(), chars.next());
    match (first, second, third) {
        (c, None, _) if !".$|()[{^?*+\\".contains(c) && (c as u32) < 0x10000 => Some(c),
        ('\\', Some(c), None) if !c.is_ascii_alphanumeric() && (c as u32) < 0x10000 => Some(c),
        _ => None,
    }
}

/// `String.split(regex, limit)`; `String.split(regex)` is a limit of zero.
pub fn split<'t>(s: &'t str, regex: &str, limit: i32) -> Result<Vec<&'t str>, Error> {
    match fastpath_delimiter(regex) {
        Some(delimiter) => Ok(split_char(s, delimiter, limit)),
        None => compiled(regex)?.split(s, limit),
    }
}

/// The most patterns a thread keeps compiled for the `String` methods below.
const KEPT: usize = 64;

thread_local! {
    /// The patterns this thread's `String` methods compiled, by their text: a pattern is compiled once, not once a
    /// call. Emptied when full.
    static COMPILED: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<Pattern>>> =
        std::cell::RefCell::default();
}

/// `Pattern.compile(regex)`, from this thread's patterns where it compiled it before.
fn compiled(regex: &str) -> Result<std::rc::Rc<Pattern>, PatternSyntaxError> {
    if let Some(p) = COMPILED.with_borrow(|c| c.get(regex).cloned()) {
        return Ok(p);
    }
    let p = std::rc::Rc::new(Pattern::compile(regex)?);
    COMPILED.with_borrow_mut(|c| {
        if c.len() >= KEPT {
            c.clear();
        }
        c.insert(regex.to_string(), p.clone());
    });
    Ok(p)
}

/// `String.replaceAll(regex, replacement)`.
pub fn replace_all(s: &str, regex: &str, replacement: &str) -> Result<String, Error> {
    compiled(regex)?.replace_all(s, replacement)
}

/// `String.replaceFirst(regex, replacement)`.
pub fn replace_first(s: &str, regex: &str, replacement: &str) -> Result<String, Error> {
    compiled(regex)?.replace_first(s, replacement)
}

/// `String.matches(regex)`.
pub fn matches(s: &str, regex: &str) -> Result<bool, Error> {
    compiled(regex)?.matches(s)
}

/// `Pattern.quote(s)`.
pub fn quote(s: &str) -> String {
    format!("\\Q{}\\E", s.replace("\\E", "\\E\\\\E\\Q"))
}

/// `Matcher.quoteReplacement(s)`.
pub fn quote_replacement(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\\' || c == '$' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `java.util.regex.Matcher` over the whole input. Indices are UTF-16 units, as the JDK's are.
pub struct Matcher<'p, 't> {
    pattern: &'p Pattern,
    text: Vec<u16>,
    source: Option<&'t str>,
    /// The byte in `source` each unit starts at, and the text's length; a low surrogate has none.
    offsets: Option<Vec<usize>>,
    st: State,
    append_position: usize,
}

const NO_OFFSET: usize = usize::MAX;

impl<'t> Matcher<'_, 't> {
    fn search(&mut self, from: i32, root: u32, end_anchor: bool) -> Result<bool, Error> {
        self.st.first = from;
        self.st.groups.fill(-1);
        for set in self.st.locals_pos.iter_mut().flatten() {
            set.clear();
        }
        let mut exec = Exec {
            prog: &self.pattern.prog,
            text: &self.text,
            st: &mut self.st,
            to: self.text.len() as i32,
            end_anchor,
            lookbehind_to: 0,
            depth: 0,
            abort: None,
        };
        let result = exec.m(root, from);
        match exec.abort {
            Some(Abort::StackOverflow) => {
                self.st.first = -1;
                return Err(Error::StackOverflow);
            }
            Some(Abort::IndexOutOfBounds) => {
                self.st.first = -1;
                return Err(Error::IndexOutOfBounds("a node read outside the text".to_string()));
            }
            None => {}
        }
        if !result {
            self.st.first = -1;
        }
        Ok(result)
    }

    /// `Matcher.find()`: the next match, from the end of the last one, or one unit on after an empty
    /// one.
    pub fn find(&mut self) -> Result<bool, Error> {
        let mut next = self.st.last;
        if next == self.st.first {
            next += 1;
        }
        next = next.max(0);
        if next > self.text.len() as i32 {
            self.st.groups.fill(-1);
            return Ok(false);
        }
        self.search(next, self.pattern.prog.root, false)
    }

    fn next_span(&mut self) -> Result<Option<(usize, usize)>, Error> {
        Ok(if self.find()? { self.span(0) } else { None })
    }

    /// `Matcher.matches()`.
    pub fn matches(&mut self) -> Result<bool, Error> {
        self.search(0, self.pattern.prog.match_root, true)
    }

    /// `Matcher.groupCount()`.
    pub fn group_count(&self) -> usize {
        self.pattern.group_count()
    }

    /// `Matcher.start(group)` and `end(group)`, group 0 the whole match: `None` with no match, and for
    /// a group that took no part in it. Panics for a group the pattern has not.
    pub fn span(&self, group: usize) -> Option<(usize, usize)> {
        assert!(group <= self.group_count(), "No group {group}");
        let (start, end) = (self.st.groups[group * 2], self.st.groups[group * 2 + 1]);
        (self.st.first >= 0 && start != -1 && end != -1).then_some((start as usize, end as usize))
    }

    pub fn start(&self, group: usize) -> Option<usize> {
        self.span(group).map(|s| s.0)
    }

    pub fn end(&self, group: usize) -> Option<usize> {
        self.span(group).map(|s| s.1)
    }

    /// `Matcher.group(group)` as units.
    pub fn group_utf16(&self, group: usize) -> Option<&[u16]> {
        self.span(group).map(|(start, end)| &self.text[start..end])
    }

    /// `Matcher.group(group)`, of a matcher made over a `str`.
    pub fn group(&mut self, group: usize) -> Result<Option<&'t str>, Error> {
        match self.span(group) {
            Some((start, end)) => self.slice(start, end).map(Some),
            None => Ok(None),
        }
    }

    /// The group a name stands for, as `Matcher.namedGroups()` has it.
    pub fn named_group(&self, name: &str) -> Option<usize> {
        self.pattern.prog.named.iter().find(|(n, _)| n == name).map(|&(_, number)| number)
    }

    /// The units `from..to` of the source.
    fn slice(&mut self, from: usize, to: usize) -> Result<&'t str, Error> {
        let source = self.source.expect("a matcher over a str");
        if from == to {
            return Ok("");
        }
        if source.len() == self.text.len() {
            return Ok(&source[from..to]);
        }
        let offsets = self.offsets.get_or_insert_with(|| {
            let mut offsets = Vec::with_capacity(self.text.len() + 1);
            for (at, c) in source.char_indices() {
                offsets.push(at);
                if c.len_utf16() == 2 {
                    offsets.push(NO_OFFSET);
                }
            }
            offsets.push(source.len());
            offsets
        });
        let (from, to) = (offsets[from], offsets[to]);
        if from == NO_OFFSET || to == NO_OFFSET {
            return Err(Error::LoneSurrogate);
        }
        Ok(&source[from..to])
    }

    /// `Matcher.appendReplacement`: the text since the last match, then the replacement, in which
    /// `$n` and `${name}` are groups and a backslash takes the next unit as it is.
    fn append_replacement(&mut self, out: &mut Vec<u16>, replacement: &[u16]) -> Result<(), Error> {
        let illegal = |message: &str| Err(Error::IllegalArgument(message.to_string()));
        let is = |u: u16, c: char| u == c as u16;
        let digit = |u: u16| (u as i32) - ('0' as i32);
        let mut expanded: Vec<u16> = Vec::new();
        let mut cursor = 0;
        while cursor < replacement.len() {
            let mut next_char = replacement[cursor];
            if is(next_char, '\\') {
                cursor += 1;
                if cursor == replacement.len() {
                    return illegal("character to be escaped is missing");
                }
                expanded.push(replacement[cursor]);
                cursor += 1;
            } else if is(next_char, '$') {
                cursor += 1;
                if cursor == replacement.len() {
                    return illegal("Illegal group reference: group index is missing");
                }
                next_char = replacement[cursor];
                let mut ref_num;
                if is(next_char, '{') {
                    cursor += 1;
                    let begin = cursor;
                    while cursor < replacement.len() {
                        next_char = replacement[cursor];
                        if next_char < 128 && (next_char as u8).is_ascii_alphanumeric() {
                            cursor += 1;
                        } else {
                            break;
                        }
                    }
                    if begin == cursor {
                        return illegal("named capturing group has 0 length name");
                    }
                    if !is(next_char, '}') {
                        return illegal("named capturing group is missing trailing '}'");
                    }
                    let name = String::from_utf16_lossy(&replacement[begin..cursor]);
                    if name.as_bytes()[0].is_ascii_digit() {
                        return illegal(&format!("capturing group name {{{name}}} starts with digit character"));
                    }
                    let Some(number) = self.named_group(&name) else {
                        return illegal(&format!("No group with name {{{name}}}"));
                    };
                    ref_num = number;
                    cursor += 1;
                } else {
                    if !(0..=9).contains(&digit(next_char)) {
                        return illegal("Illegal group reference");
                    }
                    ref_num = digit(next_char) as usize;
                    cursor += 1;
                    // As many digits as still name a group.
                    while cursor < replacement.len() {
                        let next_digit = digit(replacement[cursor]);
                        if !(0..=9).contains(&next_digit) {
                            break;
                        }
                        let new_ref_num = ref_num * 10 + next_digit as usize;
                        if self.group_count() < new_ref_num {
                            break;
                        }
                        ref_num = new_ref_num;
                        cursor += 1;
                    }
                }
                if ref_num > self.group_count() {
                    return Err(Error::IndexOutOfBounds(format!("No group {ref_num}")));
                }
                if let Some(group) = self.group_utf16(ref_num) {
                    expanded.extend_from_slice(group);
                }
            } else {
                expanded.push(next_char);
                cursor += 1;
            }
        }
        out.extend_from_slice(&self.text[self.append_position..self.st.first as usize]);
        out.append(&mut expanded);
        self.append_position = self.st.last as usize;
        Ok(())
    }
}
