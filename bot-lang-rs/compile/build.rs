//! The names a script may use, read from the lab's `lang/api.ts`, the one list the lab's compiler, its runtime and this
//! compiler share: each table there is written to `$OUT_DIR/api.rs` as a constant of the same name. A table is a
//! `Record<string, [number, number]>` of argument counts or a `new Set([...])` of names; any other form fails the build.

use std::env;
use std::fs;
use std::path::PathBuf;

const API: &str = "../../web/frontend/src/lab/bots/lang/api.ts";

/// The tables the compiler reads, by the form each has.
const ARITIES: &[&str] = &["COMMANDS", "ENDS", "BUILTINS", "BOT_METHODS", "MEMBER_METHODS", "MATH"];
const SETS: &[&str] = &["BOT_PROPS", "MEMBER_PROPS", "TYPES", "ONE_OR_MANY", "DONE_TYPES"];

#[derive(Debug, PartialEq)]
enum Token {
    Word(String),
    Text(String),
    Number(u32),
    Punct(char),
}

fn tokens(src: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = src.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '/' if src[i..].starts_with("//") => while chars.next_if(|&(_, c)| c != '\n').is_some() {},
            '/' if src[i..].starts_with("/*") => {
                let end = src[i + 2..].find("*/").expect("an unclosed comment in api.ts") + i + 4;
                while chars.next_if(|&(j, _)| j < end).is_some() {}
            }
            '"' | '\'' => {
                let mut text = String::new();
                loop {
                    match chars.next().expect("an unclosed string in api.ts").1 {
                        q if q == c => break,
                        '\\' => panic!("an escape in a string of api.ts"),
                        ch => text.push(ch),
                    }
                }
                out.push(Token::Text(text));
            }
            c if c.is_ascii_digit() => {
                let mut n = c.to_digit(10).unwrap();
                while let Some((_, d)) = chars.next_if(|(_, d)| d.is_ascii_digit()) {
                    n = n * 10 + d.to_digit(10).unwrap();
                }
                out.push(Token::Number(n));
            }
            c if c.is_alphabetic() || c == '_' || c == '$' => {
                let mut word = c.to_string();
                while let Some((_, d)) = chars.next_if(|(_, d)| d.is_alphanumeric() || *d == '_' || *d == '$') {
                    word.push(d);
                }
                out.push(Token::Word(word));
            }
            c => out.push(Token::Punct(c)),
        }
    }
    out
}

struct Reader<'t> {
    tokens: &'t [Token],
    at: usize,
    table: &'t str,
}

impl Reader<'_> {
    fn next(&mut self) -> &Token {
        let t = self.tokens.get(self.at).unwrap_or_else(|| panic!("api.ts ends inside {}", self.table));
        self.at += 1;
        t
    }

    fn punct(&mut self, p: char) {
        let table = self.table;
        let t = self.next();
        assert_eq!(*t, Token::Punct(p), "{table} in api.ts: `{p}` expected");
    }

    fn word(&mut self, w: &str) {
        let table = self.table;
        let t = self.next();
        assert_eq!(*t, Token::Word(w.to_owned()), "{table} in api.ts: `{w}` expected");
    }

    /// Past the closing `}` or `]` of the bracket just read, as `close`.
    fn skip_to(&mut self, close: char) {
        let open = match close {
            '}' => '{',
            ']' => '[',
            '>' => '<',
            _ => unreachable!(),
        };
        let mut depth = 1;
        while depth > 0 {
            match self.next() {
                Token::Punct(c) if *c == open => depth += 1,
                Token::Punct(c) if *c == close => depth -= 1,
                _ => {}
            }
        }
    }

    fn name(&mut self) -> String {
        let table = self.table;
        match self.next() {
            Token::Word(w) | Token::Text(w) => w.clone(),
            t => panic!("{table} in api.ts: a name expected, not {t:?}"),
        }
    }

    fn number(&mut self) -> u32 {
        let table = self.table;
        match self.next() {
            Token::Number(n) => *n,
            t => panic!("{table} in api.ts: a number expected, not {t:?}"),
        }
    }

    /// `{name: [fewest, most], ...}`
    fn arities(&mut self) -> Vec<(String, u32, u32)> {
        self.punct('{');
        let mut out = Vec::new();
        while self.tokens.get(self.at) != Some(&Token::Punct('}')) {
            let name = self.name();
            self.punct(':');
            self.punct('[');
            let fewest = self.number();
            self.punct(',');
            let most = self.number();
            self.punct(']');
            out.push((name, fewest, most));
            if self.tokens.get(self.at) == Some(&Token::Punct(',')) {
                self.at += 1;
            }
        }
        self.at += 1;
        out
    }

    /// `new Set([name, ...])`, the set's type argument aside.
    fn set(&mut self) -> Vec<String> {
        self.word("new");
        self.word("Set");
        if self.tokens.get(self.at) == Some(&Token::Punct('<')) {
            self.at += 1;
            self.skip_to('>');
        }
        self.punct('(');
        self.punct('[');
        let mut out = Vec::new();
        while self.tokens.get(self.at) != Some(&Token::Punct(']')) {
            out.push(self.name());
            if self.tokens.get(self.at) == Some(&Token::Punct(',')) {
                self.at += 1;
            }
        }
        self.at += 1;
        self.punct(')');
        out
    }
}

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let api = dir.join(API);
    println!("cargo::rerun-if-changed={}", api.display());
    let src = fs::read_to_string(&api).unwrap_or_else(|e| panic!("{}: {e}", api.display()));
    let tokens = tokens(&src);
    let mut out = String::from("// Written by build.rs from lang/api.ts.\n\n");
    for &table in ARITIES.iter().chain(SETS) {
        let at = tokens
            .windows(3)
            .position(|w| {
                w[0] == Token::Word("export".into())
                    && w[1] == Token::Word("const".into())
                    && w[2] == Token::Word(table.into())
            })
            .unwrap_or_else(|| panic!("api.ts has no `export const {table}`"));
        let mut r = Reader { tokens: &tokens, at: at + 3, table };
        if r.tokens.get(r.at) == Some(&Token::Punct(':')) {
            r.at += 1;
            while r.tokens.get(r.at) != Some(&Token::Punct('=')) {
                if let Token::Punct('<') = r.next() {
                    r.skip_to('>');
                }
            }
        }
        r.punct('=');
        if ARITIES.contains(&table) {
            out += &format!("pub const {table}: &[(&str, Arity)] = &[\n");
            for (name, fewest, most) in r.arities() {
                out += &format!("    ({name:?}, ({fewest}, {most})),\n");
            }
        } else {
            out += &format!("pub const {table}: &[&str] = &[\n");
            for name in r.set() {
                out += &format!("    {name:?},\n");
            }
        }
        out += "];\n\n";
    }
    let to = PathBuf::from(env::var("OUT_DIR").unwrap()).join("api.rs");
    fs::write(&to, out).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
}
