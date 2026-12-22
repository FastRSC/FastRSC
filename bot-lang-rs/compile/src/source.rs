//! The source as TypeScript's parser reads positions in it, as the editor does: UTF-16 offsets, and the trivia it
//! skips before a token.

/// Byte offsets in the source to UTF-16 offsets.
pub struct Positions {
    /// Per byte offset, its UTF-16 offset; none when the source is ASCII, where the two are the same.
    utf16: Option<Vec<u32>>,
}

impl Positions {
    pub fn new(src: &str) -> Self {
        if src.is_ascii() {
            return Positions { utf16: None };
        }
        let mut utf16 = vec![0; src.len() + 1];
        let mut n = 0;
        for (i, c) in src.char_indices() {
            for b in 0..c.len_utf8() {
                utf16[i + b] = n;
            }
            n += c.len_utf16() as u32;
        }
        utf16[src.len()] = n;
        Positions { utf16: Some(utf16) }
    }

    pub fn utf16(&self, byte: u32) -> u32 {
        match &self.utf16 {
            Some(t) => t[byte as usize],
            None => byte,
        }
    }
}

/// The first bracket (`(`, `[`, `{`, or a template's `${`) that opens more than `most` deep, its byte offset; none
/// where none does. Strings, templates' text and comments hold none; a `/` is division, a bot having no regular
/// expressions. Linear, where the parser takes time and stack with the depth.
pub fn bracket_past(src: &str, most: usize) -> Option<usize> {
    let b = src.as_bytes();
    // What each open bracket is: b'(' etc., or b'$' for a template's expression.
    let mut open: Vec<u8> = Vec::new();
    let mut i = 0;
    // In a template's text, after its opening '`' or a '}' closing one of its expressions.
    let mut template = false;
    while i < b.len() {
        let c = b[i];
        if template {
            match c {
                b'\\' => i += 1,
                b'`' => template = false,
                b'$' if b.get(i + 1) == Some(&b'{') => {
                    open.push(b'$');
                    if open.len() > most {
                        return Some(i);
                    }
                    template = false;
                    i += 1;
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        match c {
            b'\'' | b'"' => {
                i += 1;
                while i < b.len() && b[i] != c && b[i] != b'\n' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'`' => template = true,
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = src[i + 2..].find("*/").map_or(b.len(), |e| i + 2 + e + 1);
            }
            b'(' | b'[' | b'{' => {
                open.push(c);
                if open.len() > most {
                    return Some(i);
                }
            }
            b')' | b']' | b'}' => template = open.pop() == Some(b'$'),
            _ => {}
        }
        i += 1;
    }
    None
}

/// White space and line breaks as TypeScript's scanner skips them (`isWhiteSpaceLike`).
fn is_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\u{b}' | '\u{c}' | '\n' | '\r' | '\u{a0}' | '\u{85}' | '\u{1680}' | '\u{2000}'
            ..='\u{200b}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// The byte offset of the first token at or after `pos`: white space and comments skipped.
pub fn skip_trivia(src: &str, mut pos: usize) -> usize {
    let b = src.as_bytes();
    loop {
        let rest = &src[pos..];
        if rest.starts_with("//") {
            pos += rest.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(rest.len());
        } else if let Some(comment) = rest.strip_prefix("/*") {
            pos += comment.find("*/").map_or(rest.len(), |i| i + 4);
        } else if let Some(c) = rest.chars().next()
            && is_space(c)
        {
            pos += c.len_utf8();
        } else {
            return pos.min(b.len());
        }
    }
}

/// The word (an identifier or keyword) at `pos`, ASCII only.
pub fn word_at(src: &str, pos: usize) -> &str {
    let rest = &src[pos..];
    let n = rest.bytes().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'$').count();
    &rest[..n]
}

/// The opening parentheses from `from` up to `at`, where a node TypeScript keeps parenthesised starts: how many, and
/// the offset just past the matching closing ones after `end`. None when there are none.
pub fn parens(src: &str, from: usize, at: usize, end: usize) -> Option<(usize, usize)> {
    let mut pos = from;
    let mut n = 0;
    let mut first = None;
    loop {
        pos = skip_trivia(src, pos);
        if pos >= at || src.as_bytes()[pos] != b'(' {
            break;
        }
        first.get_or_insert(pos);
        n += 1;
        pos += 1;
    }
    let first = first?;
    let mut close = end;
    for _ in 0..n {
        close = skip_trivia(src, close);
        if src.as_bytes().get(close) == Some(&b')') {
            close += 1;
        }
    }
    Some((first, close))
}
