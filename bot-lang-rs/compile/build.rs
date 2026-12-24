//! The names a script may use, read from the lab's `lang/api.ts`, the one list the lab's compiler, its runtime and this
//! compiler share: each table there is written to `$OUT_DIR/api.rs` as a constant of the same name. A table is a
//! `Record<string, [number, number]>` of argument counts or a `new Set([...])` of names; any other form fails the build.
//!
//! The defs a script names, from the lab's `gamedata/defs.ts` (gamedata/make.ts writes it, a row a line): each kind's
//! names, commands, facts and constants, both realms', as `$OUT_DIR/defs.rs`'s `DEF_TABLES`.

use std::env;
use std::fs;
use std::path::PathBuf;

const API: &str = "../../web/frontend/src/lab/bots/lang/api.ts";
const DEFS: &str = "../../web/frontend/src/lab/bots/gamedata/defs.ts";

/// The tables the compiler reads, by the form each has.
const ARITIES: &[&str] = &[
    "COMMANDS",
    "ENDS",
    "BUILTINS",
    "BOT_METHODS",
    "CPU_METHODS",
    "PACKETS",
    "MEMBER_METHODS",
    "MATH",
    "OBJECT_FNS",
    "ARRAY_FNS",
    "DEF_LOOKUPS",
    "COLLECTIONS",
];
const SETS: &[&str] = &["BOT_PROPS", "MEMBER_PROPS", "TYPES", "ONE_OR_MANY", "DONE_TYPES", "CONSTANTS", "DEFS"];

/// Each kind of def, in api.ts's `DEF_KINDS` order: its rows, Kimchi's rows of the stock ones it changes, its
/// constants, whether its commands are a row's list (an item's) or its two slots, and its key in `STOCK`, where Kimchi
/// has defs of the kind Radium has not.
const KINDS: &[(&str, &str, &str, &str, bool, &str)] = &[
    ("item", "ITEM_ROWS", "KIMCHI_ITEM_ROWS", "ITEM_CONSTANTS", true, "items"),
    ("npc", "NPC_ROWS", "KIMCHI_NPC_ROWS", "NPC_CONSTANTS", false, "npcs"),
    ("scenery", "SCENERY_ROWS", "KIMCHI_SCENERY_ROWS", "SCENERY_CONSTANTS", false, "scenery"),
    ("wall", "WALL_ROWS", "KIMCHI_WALL_ROWS", "WALL_CONSTANTS", false, "walls"),
    ("prayer", "PRAYER_ROWS", "", "PRAYER_CONSTANTS", false, ""),
    ("spell", "SPELL_ROWS", "", "SPELL_CONSTANTS", false, ""),
];

/// A table of defs.ts: its rows, each a line of JSON.
fn rows(src: &str, table: &str) -> Vec<serde_json::Value> {
    let head = format!("export const {table}: ");
    let at = src.find(&head).unwrap_or_else(|| panic!("defs.ts has no {table}"));
    let body = &src[at..];
    let start = body.find("= [\n").unwrap_or_else(|| panic!("{table} in defs.ts: no `= [`")) + 4;
    let end = body[start..].find("\n];").unwrap_or_else(|| panic!("{table} in defs.ts: no `];`")) + start;
    body[start..end]
        .lines()
        .map(|l| {
            let l = l.trim().trim_end_matches(',');
            serde_json::from_str(l).unwrap_or_else(|e| panic!("{table} in defs.ts: {e}: {l}"))
        })
        .collect()
}

/// A row's commands: an item's list, or the two slots of the rest, empty where a slot has none.
fn commands(row: &serde_json::Value, list: bool) -> Vec<String> {
    let text = |v: &serde_json::Value| v.as_str().expect("a command").to_owned();
    if list {
        row[1].as_array().expect("an item's commands").iter().map(text).collect()
    } else if row.get(2).is_some_and(|c| c.is_string()) {
        vec![text(&row[1]), text(&row[2])]
    } else {
        Vec::new()
    }
}

/// defs.ts's `STOCK`: of each kind, the stock game's count of defs, past which Kimchi's own are.
fn stock(src: &str) -> serde_json::Value {
    let line = src.lines().find_map(|l| l.strip_prefix("export const STOCK = ")).expect("defs.ts has no STOCK");
    serde_json::from_str(line.trim_end_matches(';')).expect("defs.ts's STOCK, as JSON")
}

/// A row's facts the compiler answers in place of the host (`DefTable::known`), as the engine's data.rs reads them: an
/// item's flags, price, heals and, of one worn, its wield level and skill; an NPC's stats but its max hit, which the
/// host works out; scenery's size; a prayer's or a spell's level; and every def's name.
fn facts(kind: &str, row: &serde_json::Value) -> String {
    let num = |i: usize| format!("Fact::Num({:?})", row[i].as_f64().expect("a number"));
    let flag = |i: usize| format!("Fact::Bool({})", row[i].as_bool().expect("a flag"));
    let mut out: Vec<(&str, String)> = match kind {
        "item" => {
            let mut f = vec![("stackable", flag(2)), ("members", flag(3)), ("wearable", flag(4)), ("value", num(5))];
            if row[4].as_bool().expect("wearable") {
                f.push(("wieldLevel", num(6)));
                f.push(("wieldSkill", format!("Fact::Skill({})", row[7].as_u64().expect("a skill"))));
            } else {
                f.push(("wieldSkill", "Fact::Text(\"\")".to_owned()));
            }
            f.push(("heals", num(8)));
            f
        }
        "npc" => vec![
            ("attack", num(3)),
            ("strength", num(4)),
            ("defense", num(5)),
            ("hits", num(6)),
            ("combatLevel", num(7)),
        ],
        "scenery" => vec![("width", num(3)), ("height", num(4))],
        "wall" => vec![],
        _ => vec![("level", num(1))],
    };
    out.push(("name", format!("Fact::Text({:?})", row[0].as_str().expect("a name"))));
    out.iter().map(|(n, f)| format!("({n:?}, {f}),")).collect()
}

fn defs(src: &str) -> String {
    let stocks = stock(src);
    let mut out = String::from("pub const DEF_TABLES: &[DefTable] = &[\n");
    for &(kind, table, kimchi, constants, list, key) in KINDS {
        let all = rows(src, table);
        let stock = if key.is_empty() {
            u32::MAX
        } else {
            stocks[key].as_u64().unwrap_or_else(|| panic!("defs.ts's STOCK has no {key}")) as u32
        };
        out += &format!("    DefTable {{\n        kind: {kind:?},\n        stock: {stock},\n        names: &[");
        for r in &all {
            out += &format!("{:?},", r[0].as_str().expect("a name"));
        }
        out += "],\n        commands: &[";
        for r in &all {
            out += &format!("&{:?},", commands(r, list));
        }
        out += "],\n        kimchi: &[";
        if !kimchi.is_empty() {
            for r in rows(src, kimchi) {
                out += &format!("({}, &{:?}),", r[0], commands(&r[1], list));
            }
        }
        out += "],\n        facts: &[";
        for r in &all {
            out += &format!("&[{}],", facts(kind, r));
        }
        out += "],\n        kimchi_facts: &[";
        if !kimchi.is_empty() {
            for r in rows(src, kimchi) {
                out += &format!("({}, &[{}]),", r[0], facts(kind, &r[1]));
            }
        }
        out += "],\n        constants: &[";
        for c in rows(src, constants) {
            out += &format!("({:?}, {}),", c[0].as_str().expect("a constant"), c[1]);
        }
        out += "],\n    },\n";
    }
    out + "];\n"
}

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
    let defs_ts = dir.join(DEFS);
    println!("cargo::rerun-if-changed={}", defs_ts.display());
    let src = fs::read_to_string(&defs_ts).unwrap_or_else(|e| panic!("{}: {e}", defs_ts.display()));
    let to = PathBuf::from(env::var("OUT_DIR").unwrap()).join("defs.rs");
    fs::write(&to, defs(&src)).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
}
