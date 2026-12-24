//! `Pattern`'s compiler: the JDK's recursive descent over the pattern's code points, building the JDK's
//! node graph, since which node a construct becomes decides what it matches (a quantified group that
//! `study` finds deterministic repeats as a `GroupCurly`, any other as a `Loop`; a class that is no
//! `BmpCharPredicate` makes the search step by code points).

use super::class::{self, Class, Pred};
use super::{PatternSyntaxError, SyntaxKind};

pub(super) const UNIX_LINES: i32 = 0x01;
pub(super) const CASE_INSENSITIVE: i32 = 0x02;
pub(super) const MULTILINE: i32 = 0x08;
pub(super) const DOTALL: i32 = 0x20;
const SUPPORTED_FLAGS: i32 = UNIX_LINES | CASE_INSENSITIVE | MULTILINE | DOTALL;

pub(super) const MAX_REPS: i32 = 0x7FFF_FFFF;

pub(super) const ACCEPT: u32 = 0;
pub(super) const LAST_ACCEPT: u32 = 1;
const LOOK_BEHIND_END: u32 = 2;

/// The compiler recurses as the JDK's does, which throws for a pattern that overflows its stack;
/// groups and classes nested deeper than this are refused here, well before that.
const MAX_NESTING: u32 = 200;

pub(super) const BOUND_LEFT: i32 = 1;
pub(super) const BOUND_RIGHT: i32 = 2;
const BOUND_BOTH: i32 = 3;
pub(super) const BOUND_NONE: i32 = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Qtype {
    Greedy,
    Lazy,
    Possessive,
    Independent,
}

#[derive(Debug)]
pub(super) enum Kind {
    Accept,
    LastAccept,
    LookBehindEnd,
    Start {
        min_length: i32,
        supplementary: bool,
    },
    Begin,
    End,
    Caret,
    UnixCaret,
    Dollar {
        multiline: bool,
    },
    UnixDollar {
        multiline: bool,
    },
    LineEnding,
    Char {
        class: Class,
    },
    Slice {
        buffer: Vec<i32>,
        insensitive: bool,
        supplementary: bool,
    },
    Ques {
        atom: u32,
        qtype: Qtype,
    },
    CharGreedy {
        class: Class,
        cmin: i32,
    },
    Curly {
        atom: u32,
        qtype: Qtype,
        cmin: i32,
        cmax: i32,
    },
    GroupCurly {
        atom: u32,
        qtype: Qtype,
        cmin: i32,
        cmax: i32,
        local_index: usize,
        group_index: usize,
        capture: bool,
    },
    BranchConn,
    Branch {
        atoms: Vec<Option<u32>>,
        conn: u32,
    },
    GroupHead {
        local_index: usize,
    },
    GroupTail {
        local_index: usize,
        group_index: usize,
    },
    Prolog {
        looped: u32,
    },
    Loop {
        body: u32,
        count_index: usize,
        begin_index: usize,
        cmin: i32,
        cmax: i32,
        pos_index: Option<usize>,
        lazy: bool,
    },
    BackRef {
        group_index: usize,
        insensitive: bool,
    },
    Pos {
        cond: u32,
    },
    Neg {
        cond: u32,
    },
    Behind {
        cond: u32,
        rmax: i32,
        rmin: i32,
        supplementary: bool,
        negative: bool,
    },
    Bound {
        kind: i32,
    },
}

#[derive(Debug)]
pub(super) struct Node {
    pub kind: Kind,
    pub next: u32,
}

#[derive(Debug)]
pub(super) struct Program {
    pub nodes: Vec<Node>,
    pub bits: Vec<[bool; 256]>,
    /// Where a search starts.
    pub root: u32,
    /// Where a match of the whole text starts.
    pub match_root: u32,
    /// The capturing groups and the whole match.
    pub group_count: usize,
    pub local_count: usize,
    pub local_tcn_count: usize,
    pub named: Vec<(String, usize)>,
}

struct TreeInfo {
    min_length: i32,
    max_length: i32,
    max_valid: bool,
    deterministic: bool,
}

impl TreeInfo {
    fn new() -> TreeInfo {
        TreeInfo { min_length: 0, max_length: 0, max_valid: true, deterministic: true }
    }
}

type R<T> = Result<T, PatternSyntaxError>;

struct Parser<'a> {
    pattern: &'a str,
    temp: Vec<i32>,
    pattern_length: usize,
    cursor: usize,
    flags0: i32,
    capturing_group_count: usize,
    local_count: usize,
    has_supplementary: bool,
    has_group_ref: bool,
    nodes: Vec<Node>,
    bits: Vec<[bool; 256]>,
    named: Vec<(String, usize)>,
    top_closure_nodes: Vec<u32>,
    /// The second value of a method that returns two: a sequence's or a group's tail, an escape's node.
    root: u32,
    /// An escape's class, when it is one.
    predicate: Option<Class>,
    buffer: Vec<i32>,
    nesting: u32,
}

fn is_supplementary(ch: i32) -> bool {
    ch >= 0x10000 || (0xD800..=0xDFFF).contains(&ch)
}

fn ch_of(c: char) -> i32 {
    c as i32
}

fn shown(ch: i32) -> String {
    // The JDK narrows the code point to a char.
    String::from_utf16_lossy(&[ch as u16])
}

pub(super) fn compile(pattern: &str, flags: i32) -> R<Program> {
    let mut p = Parser {
        pattern,
        temp: Vec::new(),
        pattern_length: 0,
        cursor: 0,
        flags0: flags,
        capturing_group_count: 1,
        local_count: 0,
        has_supplementary: false,
        has_group_ref: false,
        nodes: vec![
            Node { kind: Kind::Accept, next: ACCEPT },
            Node { kind: Kind::LastAccept, next: ACCEPT },
            Node { kind: Kind::LookBehindEnd, next: ACCEPT },
        ],
        bits: Vec::new(),
        named: Vec::new(),
        top_closure_nodes: Vec::new(),
        root: ACCEPT,
        predicate: None,
        buffer: Vec::new(),
        nesting: 0,
    };
    if flags & !SUPPORTED_FLAGS != 0 {
        return Err(p.unsupported(&format!("flags 0x{:x}", flags & !SUPPORTED_FLAGS)));
    }
    let match_root;
    let root;
    if pattern.is_empty() {
        match_root = LAST_ACCEPT;
        root = p.start(LAST_ACCEPT);
    } else {
        p.temp = pattern.chars().map(ch_of).collect();
        p.has_supplementary = p.temp.iter().any(|&c| is_supplementary(c));
        p.pattern_length = p.temp.len();
        p.temp.extend([0, 0]);
        p.remove_qe_quoting();
        match_root = p.expr(LAST_ACCEPT)?;
        if p.pattern_length != p.cursor {
            if p.peek() == ch_of(')') {
                return Err(p.error("Unmatched closing ')'"));
            } else if p.cursor == p.pattern_length + 1 && p.temp[p.pattern_length - 1] == ch_of('\\') {
                return Err(p.error("Unescaped trailing backslash"));
            }
            return Err(p.error("Unexpected internal error"));
        }
        // A pattern that starts with a slice the JDK searches with Boyer-Moore, which finds what
        // trying the slice at every index finds.
        root = if matches!(p.nodes[match_root as usize].kind, Kind::Begin) { match_root } else { p.start(match_root) };
        if !p.has_group_ref {
            let mut count = 0;
            for i in 0..p.top_closure_nodes.len() {
                if let Kind::Loop { pos_index, .. } = &mut p.nodes[p.top_closure_nodes[i] as usize].kind {
                    *pos_index = Some(count);
                    count += 1;
                }
            }
        }
    }
    let local_tcn_count = p.nodes.iter().filter(|n| matches!(n.kind, Kind::Loop { pos_index: Some(_), .. })).count();
    Ok(Program {
        nodes: p.nodes,
        bits: p.bits,
        root,
        match_root,
        group_count: p.capturing_group_count,
        local_count: p.local_count,
        local_tcn_count,
        named: p.named,
    })
}

impl Parser<'_> {
    fn has(&self, f: i32) -> bool {
        self.flags0 & f != 0
    }

    fn error(&self, description: &str) -> PatternSyntaxError {
        PatternSyntaxError {
            kind: SyntaxKind::Syntax,
            description: description.to_string(),
            pattern: self.pattern.to_string(),
            index: self.cursor as i32 - 1,
        }
    }

    fn unsupported(&self, what: &str) -> PatternSyntaxError {
        PatternSyntaxError {
            kind: SyntaxKind::Unsupported,
            description: format!("{what} is not supported"),
            pattern: self.pattern.to_string(),
            index: self.cursor as i32 - 1,
        }
    }

    fn node(&mut self, kind: Kind) -> u32 {
        self.nodes.push(Node { kind, next: ACCEPT });
        self.nodes.len() as u32 - 1
    }

    fn set_next(&mut self, node: u32, next: u32) {
        self.nodes[node as usize].next = next;
    }

    fn start(&mut self, node: u32) -> u32 {
        let mut info = TreeInfo::new();
        self.study(node, &mut info);
        let start = self.node(Kind::Start { min_length: info.min_length, supplementary: self.has_supplementary });
        self.set_next(start, node);
        start
    }

    // ---- the pattern's code points

    fn at(&self, i: usize) -> i32 {
        self.temp.get(i).copied().unwrap_or(0)
    }

    fn peek(&self) -> i32 {
        self.at(self.cursor)
    }

    fn read(&mut self) -> i32 {
        self.cursor += 1;
        self.at(self.cursor - 1)
    }

    fn next(&mut self) -> i32 {
        self.cursor += 1;
        self.at(self.cursor)
    }

    fn skip(&mut self) -> i32 {
        self.cursor += 2;
        self.at(self.cursor - 1)
    }

    fn unread(&mut self) {
        self.cursor -= 1;
    }

    fn accept(&mut self, ch: char, description: &str) -> R<()> {
        if self.read() != ch_of(ch) {
            return Err(self.error(description));
        }
        Ok(())
    }

    /// `RemoveQEQuoting`: what stands between `\Q` and `\E` becomes escaped characters.
    fn remove_qe_quoting(&mut self) {
        let p_len = self.pattern_length;
        let temp = &self.temp;
        let backslash = ch_of('\\');
        let mut i = 0;
        while i + 1 < p_len {
            if temp[i] != backslash {
                i += 1;
            } else if temp[i + 1] != ch_of('Q') {
                i += 2;
            } else {
                break;
            }
        }
        if i + 1 >= p_len {
            return;
        }
        let mut new_temp: Vec<i32> = temp[..i].to_vec();
        i += 2;
        let mut in_quote = true;
        let mut begin_quote = true;
        while i < p_len {
            let c = temp[i];
            i += 1;
            if !class::is_ascii(c) || class::is_type(c, class::ALPHA) {
                new_temp.push(c);
            } else if class::is_type(c, class::DIGIT) {
                if begin_quote {
                    // An escape that takes digits could stand before the quote.
                    new_temp.extend([backslash, ch_of('x'), ch_of('3')]);
                }
                new_temp.push(c);
            } else if c != backslash {
                if in_quote {
                    new_temp.push(backslash);
                }
                new_temp.push(c);
            } else if in_quote {
                if temp[i] == ch_of('E') {
                    i += 1;
                    in_quote = false;
                } else {
                    new_temp.extend([backslash, backslash]);
                }
            } else if temp[i] == ch_of('Q') {
                i += 1;
                in_quote = true;
                begin_quote = true;
                continue;
            } else {
                new_temp.push(c);
                if i != p_len {
                    new_temp.push(temp[i]);
                    i += 1;
                }
            }
            begin_quote = false;
        }
        self.pattern_length = new_temp.len();
        new_temp.extend([0, 0]);
        self.temp = new_temp;
    }

    // ---- the grammar

    fn expr(&mut self, end: u32) -> R<u32> {
        let mut prev: Option<u32> = None;
        let mut first = true;
        let mut first_tail = ACCEPT;
        let mut branch: Option<u32> = None;
        let mut branch_conn: Option<u32> = None;
        loop {
            let node = self.sequence(end)?;
            let node_tail = self.root;
            if first {
                first = false;
                prev = Some(node);
                first_tail = node_tail;
            } else {
                let conn = match branch_conn {
                    Some(conn) => conn,
                    None => {
                        let conn = self.node(Kind::BranchConn);
                        self.set_next(conn, end);
                        branch_conn = Some(conn);
                        conn
                    }
                };
                // An empty alternative goes straight on.
                let node = if node == end {
                    None
                } else {
                    self.set_next(node_tail, conn);
                    Some(node)
                };
                if let Some(b) = branch {
                    let Kind::Branch { atoms, .. } = &mut self.nodes[b as usize].kind else { unreachable!() };
                    atoms.push(node);
                } else {
                    if prev == Some(end) {
                        prev = None;
                    } else {
                        self.set_next(first_tail, conn);
                    }
                    let b = self.node(Kind::Branch { atoms: vec![prev, node], conn });
                    branch = Some(b);
                    prev = Some(b);
                }
            }
            if self.peek() != ch_of('|') {
                return Ok(prev.expect("an alternative"));
            }
            self.next();
        }
    }

    fn sequence(&mut self, end: u32) -> R<u32> {
        let mut head: Option<u32> = None;
        let mut tail = ACCEPT;
        loop {
            let ch = self.peek();
            let node = match char::from_u32(ch as u32).unwrap_or('\u{FFFD}') {
                '(' => {
                    // A group handles its own closure.
                    let Some(node) = self.group0()? else { continue };
                    match head {
                        None => head = Some(node),
                        Some(_) => self.set_next(tail, node),
                    }
                    tail = self.root;
                    continue;
                }
                '[' => {
                    let class = self.clazz(true)?;
                    self.new_char_property(class)
                }
                '\\' => {
                    let ch = self.next();
                    if ch == ch_of('p') || ch == ch_of('P') {
                        let one_letter = self.family_braces();
                        let class = self.family(one_letter, ch == ch_of('P'))?;
                        self.new_char_property(class)
                    } else {
                        self.unread();
                        self.atom()?
                    }
                }
                '^' => {
                    self.next();
                    if self.has(MULTILINE) {
                        self.node(if self.has(UNIX_LINES) { Kind::UnixCaret } else { Kind::Caret })
                    } else {
                        self.node(Kind::Begin)
                    }
                }
                '$' => {
                    self.next();
                    let multiline = self.has(MULTILINE);
                    self.node(if self.has(UNIX_LINES) {
                        Kind::UnixDollar { multiline }
                    } else {
                        Kind::Dollar { multiline }
                    })
                }
                '.' => {
                    self.next();
                    let pred = if self.has(DOTALL) {
                        Pred::All
                    } else if self.has(UNIX_LINES) {
                        Pred::UnixDot
                    } else {
                        Pred::Dot
                    };
                    self.new_char_property(Class::wide(pred))
                }
                '|' | ')' => break,
                '?' | '*' | '+' => {
                    self.next();
                    return Err(self.error(&format!("Dangling meta character '{}'", shown(ch))));
                }
                '\0' if self.cursor >= self.pattern_length => break,
                _ => self.atom()?,
            };
            let node = self.closure(node)?;
            match head {
                None => head = Some(node),
                Some(_) => self.set_next(tail, node),
            }
            tail = node;
        }
        let Some(head) = head else { return Ok(end) };
        self.set_next(tail, end);
        self.root = tail;
        Ok(head)
    }

    /// After `\p`: whether a single letter names the property, the cursor left before the name.
    fn family_braces(&mut self) -> bool {
        if self.next() != ch_of('{') {
            self.unread();
            return true;
        }
        false
    }

    fn atom(&mut self) -> R<u32> {
        let mut first = 0usize;
        let mut prev = 0usize;
        let mut has_supplementary = false;
        let mut ch = self.peek();
        loop {
            match char::from_u32(ch as u32).unwrap_or('\u{FFFD}') {
                '*' | '+' | '?' | '{' => {
                    if first > 1 {
                        // The quantifier takes the last character alone.
                        self.cursor = prev;
                        first -= 1;
                    }
                }
                '$' | '.' | '^' | '(' | '[' | '|' | ')' => {}
                '\\' => {
                    ch = self.next();
                    if ch == ch_of('p') || ch == ch_of('P') {
                        if first > 0 {
                            self.unread();
                            break;
                        }
                        let one_letter = self.family_braces();
                        let class = self.family(one_letter, ch == ch_of('P'))?;
                        return Ok(self.new_char_property(class));
                    }
                    self.unread();
                    prev = self.cursor;
                    ch = self.escape(false, first == 0, false)?;
                    if ch >= 0 {
                        self.append(ch, first);
                        first += 1;
                        has_supplementary |= is_supplementary(ch);
                        ch = self.peek();
                        continue;
                    } else if first == 0 {
                        return Ok(self.root);
                    }
                    self.cursor = prev;
                }
                '\0' if self.cursor >= self.pattern_length => {}
                _ => {
                    prev = self.cursor;
                    self.append(ch, first);
                    first += 1;
                    has_supplementary |= is_supplementary(ch);
                    ch = self.next();
                    continue;
                }
            }
            break;
        }
        if first == 1 {
            let class = self.single(self.buffer[0]);
            Ok(self.new_char_property(class))
        } else {
            Ok(self.new_slice(first, has_supplementary))
        }
    }

    fn append(&mut self, ch: i32, index: usize) {
        self.buffer.truncate(index);
        self.buffer.push(ch);
    }

    fn new_slice(&mut self, count: usize, supplementary: bool) -> u32 {
        let insensitive = self.has(CASE_INSENSITIVE);
        let buffer: Vec<i32> =
            self.buffer[..count].iter().map(|&c| if insensitive { class::to_lower(c) } else { c }).collect();
        self.node(Kind::Slice { buffer, insensitive, supplementary })
    }

    fn new_char_property(&mut self, class: Class) -> u32 {
        if !class.bmp {
            self.has_supplementary = true;
        }
        self.node(Kind::Char { class })
    }

    fn single(&self, ch: i32) -> Class {
        if self.has(CASE_INSENSITIVE) && class::is_ascii(ch) {
            let (lower, upper) = (class::to_lower(ch), class::to_upper(ch));
            if lower != upper {
                return Class::bmp(Pred::SingleI(lower, upper));
            }
        }
        Class { pred: Pred::Single(ch), bmp: !is_supplementary(ch) }
    }

    fn back_ref(&mut self, group: usize) -> u32 {
        self.has_group_ref = true;
        self.node(Kind::BackRef { group_index: group * 2, insensitive: self.has(CASE_INSENSITIVE) })
    }

    fn reference(&mut self, mut ref_num: usize) -> u32 {
        loop {
            let ch = self.peek();
            if !(ch_of('0')..=ch_of('9')).contains(&ch) {
                break;
            }
            // Another digit joins the number unless that names a group that does not exist.
            let new_ref_num = ref_num * 10 + (ch - ch_of('0')) as usize;
            if self.capturing_group_count - 1 < new_ref_num {
                break;
            }
            ref_num = new_ref_num;
            self.read();
        }
        self.back_ref(ref_num)
    }

    /// An escape: the code point it stands for, or -1 with its node in `root` (when `create` and not
    /// in a class) or its class in `predicate`.
    fn escape(&mut self, inclass: bool, create: bool, isrange: bool) -> R<i32> {
        let ch = self.skip();
        let ascii = |mask: u32| Class::bmp(Pred::Ctype(mask));
        let class = match char::from_u32(ch as u32).unwrap_or('\u{FFFD}') {
            '0' => return self.o(),
            '1'..='9' if !inclass => {
                if create {
                    self.root = self.reference((ch - ch_of('0')) as usize);
                }
                return Ok(-1);
            }
            'A' if !inclass => return self.anchor(create, Kind::Begin),
            'B' if !inclass => return self.anchor(create, Kind::Bound { kind: BOUND_NONE }),
            'D' => ascii(class::DIGIT).negate(),
            'G' if !inclass => return Err(self.unsupported("\\G")),
            'H' => Class::bmp(Pred::HorizWs).negate(),
            'N' => return Err(self.unsupported("\\N")),
            'R' if !inclass => return self.anchor(create, Kind::LineEnding),
            'S' => ascii(class::SPACE).negate(),
            'V' => Class::bmp(Pred::VertWs).negate(),
            'W' => ascii(class::WORD).negate(),
            'X' if !inclass => return Err(self.unsupported("\\X")),
            'Z' if !inclass => {
                let kind = if self.has(UNIX_LINES) {
                    Kind::UnixDollar { multiline: false }
                } else {
                    Kind::Dollar { multiline: false }
                };
                return self.anchor(create, kind);
            }
            'a' => return Ok(0x07),
            'b' if !inclass => {
                if create && self.peek() == ch_of('{') {
                    if self.skip() == ch_of('g') {
                        if self.read() == ch_of('}') {
                            return Err(self.unsupported("\\b{g}"));
                        }
                        return Err(self.error("Illegal/unsupported escape sequence"));
                    }
                    self.unread();
                    self.unread();
                }
                return self.anchor(create, Kind::Bound { kind: BOUND_BOTH });
            }
            'c' => {
                if self.cursor < self.pattern_length {
                    return Ok(self.read() ^ 64);
                }
                return Err(self.error("Illegal control escape sequence"));
            }
            'd' => ascii(class::DIGIT),
            'e' => return Ok(0x1B),
            'f' => return Ok(0x0C),
            'h' => Class::bmp(Pred::HorizWs),
            'k' if !inclass => {
                if self.read() != ch_of('<') {
                    return Err(self.error("\\k is not followed by '<' for named capturing group"));
                }
                let first = self.read();
                let name = self.groupname(first)?;
                let Some(&(_, number)) = self.named.iter().find(|(n, _)| *n == name) else {
                    return Err(self.error(&format!("named capturing group <{name}> does not exist")));
                };
                if create {
                    self.root = self.back_ref(number);
                }
                return Ok(-1);
            }
            'n' => return Ok(0x0A),
            'r' => return Ok(0x0D),
            's' => ascii(class::SPACE),
            't' => return Ok(0x09),
            'u' => return self.u(),
            // Between `\v` and a `-`, the vertical tab.
            'v' if isrange => return Ok(0x0B),
            'v' => Class::bmp(Pred::VertWs),
            'w' => ascii(class::WORD),
            'x' => return self.x(),
            'z' if !inclass => return self.anchor(create, Kind::End),
            'A'..='Z' | 'a'..='z' | '1'..='9' => return Err(self.error("Illegal/unsupported escape sequence")),
            _ => return Ok(ch),
        };
        if create {
            if !inclass {
                self.root = self.new_char_property(class.clone());
            }
            self.predicate = Some(class);
        }
        Ok(-1)
    }

    fn anchor(&mut self, create: bool, kind: Kind) -> R<i32> {
        if create {
            self.root = self.node(kind);
        }
        Ok(-1)
    }

    fn enter(&mut self) -> R<()> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return Err(self.unsupported(&format!("nesting deeper than {MAX_NESTING}")));
        }
        Ok(())
    }

    fn clazz(&mut self, consume: bool) -> R<Class> {
        self.enter()?;
        let class = self.clazz0(consume);
        self.nesting -= 1;
        class
    }

    fn clazz0(&mut self, consume: bool) -> R<Class> {
        let mut prev: Option<Class> = None;
        let mut curr: Option<Class> = None;
        let bits = self.bits.len();
        self.bits.push([false; 256]);
        let bit_class = || Class::bmp(Pred::Bits(bits));
        let union = |prev: Option<Class>, with: Class| match prev {
            None => with,
            Some(prev) => prev.union(with),
        };
        let mut is_neg = false;
        let mut has_bits = false;
        let mut ch = self.next();
        if ch == ch_of('^') && self.at(self.cursor - 1) == ch_of('[') {
            ch = self.next();
            is_neg = true;
        }
        loop {
            match char::from_u32(ch as u32).unwrap_or('\u{FFFD}') {
                '[' => {
                    let nested = self.clazz(true)?;
                    curr = Some(nested.clone());
                    prev = Some(union(prev, nested));
                    ch = self.peek();
                    continue;
                }
                '&' => {
                    ch = self.next();
                    if ch == ch_of('&') {
                        ch = self.next();
                        let mut right: Option<Class> = None;
                        while ch != ch_of(']') && ch != ch_of('&') {
                            if ch == ch_of('[') {
                                let nested = self.clazz(true)?;
                                right = Some(union(right, nested));
                            } else {
                                self.unread();
                                let rest = self.clazz(false)?;
                                right = Some(union(right, rest));
                            }
                            ch = self.peek();
                        }
                        if has_bits {
                            // The characters seen so far join before the intersection.
                            if prev.is_none() {
                                curr = Some(bit_class());
                            }
                            prev = Some(union(prev, bit_class()));
                            has_bits = false;
                        }
                        if right.is_some() {
                            curr = right.clone();
                        }
                        prev = Some(match prev {
                            None => match right {
                                None => return Err(self.error("Bad class syntax")),
                                Some(right) => right,
                            },
                            Some(prev) => match curr.clone() {
                                None => return Err(self.error("Bad intersection syntax")),
                                Some(curr) => prev.and(curr),
                            },
                        });
                        continue;
                    }
                    // A literal `&`.
                    self.unread();
                }
                '\0' if self.cursor >= self.pattern_length => return Err(self.error("Unclosed character class")),
                ']' if prev.is_some() || has_bits => {
                    if consume {
                        self.next();
                    }
                    let class = if has_bits { union(prev, bit_class()) } else { prev.expect("a class") };
                    return Ok(if is_neg { class.negate() } else { class });
                }
                _ => {}
            }
            curr = self.range(bits)?;
            match &curr {
                None => has_bits = true,
                Some(c) => prev = Some(union(prev, c.clone())),
            }
            ch = self.peek();
        }
    }

    fn bits_or_single(&mut self, bits: usize, ch: i32) -> Option<Class> {
        if ch < 256 {
            let set = &mut self.bits[bits];
            if self.flags0 & CASE_INSENSITIVE != 0 && class::is_ascii(ch) {
                set[class::to_upper(ch) as usize] = true;
                set[class::to_lower(ch) as usize] = true;
            }
            set[ch as usize] = true;
            return None;
        }
        Some(self.single(ch))
    }

    /// One member of a class: `None` when it went into the class's bits.
    fn range(&mut self, bits: usize) -> R<Option<Class>> {
        let mut ch = self.peek();
        if ch == ch_of('\\') {
            ch = self.next();
            if ch == ch_of('p') || ch == ch_of('P') {
                let one_letter = self.family_braces();
                return self.family(one_letter, ch == ch_of('P')).map(Some);
            }
            let isrange = self.at(self.cursor + 1) == ch_of('-');
            self.unread();
            ch = self.escape(true, true, isrange)?;
            if ch == -1 {
                return Ok(self.predicate.clone());
            }
        } else {
            self.next();
        }
        if ch >= 0 {
            if self.peek() == ch_of('-') {
                let end_range = self.at(self.cursor + 1);
                if end_range == ch_of('[') {
                    return Ok(self.bits_or_single(bits, ch));
                }
                if end_range != ch_of(']') {
                    self.next();
                    let mut m = self.peek();
                    if m == ch_of('\\') {
                        m = self.escape(true, false, true)?;
                    } else {
                        self.next();
                    }
                    if m < ch {
                        return Err(self.error("Illegal character range"));
                    }
                    return Ok(Some(if self.has(CASE_INSENSITIVE) {
                        Class::wide(Pred::CiRange(ch, m))
                    } else {
                        Class::range(ch, m)
                    }));
                }
            }
            return Ok(self.bits_or_single(bits, ch));
        }
        Err(self.error(&format!("Unexpected character '{}'", shown(ch))))
    }

    fn family(&mut self, single_letter: bool, is_complement: bool) -> R<Class> {
        self.next();
        let name: String;
        if single_letter {
            name = char::from_u32(self.peek() as u32).unwrap_or('\u{FFFD}').to_string();
            self.read();
        } else {
            let i = self.cursor;
            self.temp[self.pattern_length] = ch_of('}');
            while self.read() != ch_of('}') {}
            self.temp[self.pattern_length] = 0;
            let j = self.cursor;
            if j > self.pattern_length {
                return Err(self.error("Unclosed character family"));
            }
            if i + 1 >= j {
                return Err(self.error("Empty character family"));
            }
            name = self.temp[i..j - 1].iter().map(|&c| char::from_u32(c as u32).unwrap_or('\u{FFFD}')).collect();
        }
        let case_insensitive = self.has(CASE_INSENSITIVE);
        let found = if name.contains('=') || name.starts_with("In") {
            None
        } else if let Some(short) = name.strip_prefix("Is") {
            class::unicode_property(short, case_insensitive).or_else(|| class::property(short, case_insensitive))
        } else {
            class::property(&name, case_insensitive)
        };
        if single_letter && self.cursor > self.pattern_length {
            return Err(self.error(&format!("Unknown character property name {{{name}}}")));
        }
        // The JDK knows more names than these, so one not found here is not known to be an error there.
        let Some(class) = found else { return Err(self.unsupported(&format!("the character property {name}"))) };
        if is_complement {
            self.has_supplementary = true;
            return Ok(class.negate());
        }
        Ok(class)
    }

    fn groupname(&mut self, mut ch: i32) -> R<String> {
        if !class::is_type(ch, class::ALPHA) {
            return Err(self.error("capturing group name does not start with a Latin letter"));
        }
        let mut name = String::new();
        loop {
            name.push(ch as u8 as char);
            ch = self.read();
            if !class::is_type(ch, class::ALNUM) {
                break;
            }
        }
        if ch != ch_of('>') {
            return Err(self.error("named capturing group is missing trailing '>'"));
        }
        Ok(name)
    }

    fn group0(&mut self) -> R<Option<u32>> {
        self.enter()?;
        let group = self.group1();
        self.nesting -= 1;
        group
    }

    /// A group and its closure: the group's first node, its last in `root`. `None` for flags alone.
    fn group1(&mut self) -> R<Option<u32>> {
        let mut capturing_group = false;
        let mut head;
        let tail;
        let save = self.flags0;
        let save_tcn_count = self.top_closure_nodes.len();
        let ch = self.next();
        if ch == ch_of('?') {
            let ch = self.skip();
            match char::from_u32(ch as u32).unwrap_or('\u{FFFD}') {
                ':' => {
                    (head, tail) = self.group_body(true)?;
                }
                '=' | '!' => {
                    let (cond, _) = self.group_body(true)?;
                    head = self.node(if ch == ch_of('=') { Kind::Pos { cond } } else { Kind::Neg { cond } });
                    tail = head;
                }
                '>' => {
                    let (atom, _) = self.group_body(true)?;
                    head = self.node(Kind::Ques { atom, qtype: Qtype::Independent });
                    tail = head;
                }
                '<' => {
                    let ch = self.read();
                    if ch != ch_of('=') && ch != ch_of('!') {
                        let name = self.groupname(ch)?;
                        if self.named.iter().any(|(n, _)| *n == name) {
                            return Err(self.error(&format!("Named capturing group <{name}> is already defined")));
                        }
                        capturing_group = true;
                        head = self.create_group(false);
                        tail = self.root;
                        self.named.push((name, self.capturing_group_count - 1));
                        let body = self.expr(tail)?;
                        self.set_next(head, body);
                    } else {
                        let start = self.cursor;
                        let (cond, cond_tail) = self.group_body(true)?;
                        self.set_next(cond_tail, LOOK_BEHIND_END);
                        let mut info = TreeInfo::new();
                        self.study(cond, &mut info);
                        if !info.max_valid {
                            return Err(self.error("Look-behind group does not have an obvious maximum length"));
                        }
                        // The JDK looks through the rest of the pattern, not the group alone.
                        let supplementary = self.temp[start.min(self.pattern_length)..self.pattern_length]
                            .iter()
                            .any(|&c| is_supplementary(c));
                        head = self.node(Kind::Behind {
                            cond,
                            rmax: info.max_length,
                            rmin: info.min_length,
                            supplementary,
                            negative: ch == ch_of('!'),
                        });
                        tail = head;
                        self.top_closure_nodes.truncate(save_tcn_count);
                    }
                }
                '$' | '@' => return Err(self.error("Unknown group type")),
                _ => {
                    self.unread();
                    self.add_flag()?;
                    let ch = self.read();
                    if ch == ch_of(')') {
                        return Ok(None);
                    }
                    if ch != ch_of(':') {
                        return Err(self.error("Unknown inline modifier"));
                    }
                    (head, tail) = self.group_body(true)?;
                }
            }
        } else {
            capturing_group = true;
            (head, tail) = self.group_body(false)?;
        }
        self.accept(')', "Unclosed group")?;
        self.flags0 = save;

        let node = self.closure(head)?;
        if node == head {
            self.root = tail;
            return Ok(Some(node));
        }
        if head == tail {
            // A zero-length assertion.
            self.root = node;
            return Ok(Some(node));
        }
        self.top_closure_nodes.truncate(save_tcn_count);
        match self.nodes[node as usize].kind {
            Kind::Ques { qtype, .. } => {
                if qtype == Qtype::Possessive {
                    self.root = node;
                    return Ok(Some(node));
                }
                let conn = self.node(Kind::BranchConn);
                self.set_next(tail, conn);
                let atoms = if qtype == Qtype::Greedy { vec![Some(head), None] } else { vec![None, Some(head)] };
                head = self.node(Kind::Branch { atoms, conn });
                self.root = conn;
                Ok(Some(head))
            }
            Kind::Curly { qtype, cmin, cmax, .. } => {
                if qtype == Qtype::Possessive {
                    self.root = node;
                    return Ok(Some(node));
                }
                let mut info = TreeInfo::new();
                let Kind::GroupTail { local_index, group_index } = self.nodes[tail as usize].kind else {
                    unreachable!()
                };
                if self.study(head, &mut info) {
                    let atom = self.nodes[head as usize].next;
                    head = self.node(Kind::GroupCurly {
                        atom,
                        qtype,
                        cmin,
                        cmax,
                        local_index,
                        group_index,
                        capture: capturing_group,
                    });
                    self.root = head;
                    Ok(Some(head))
                } else {
                    let lazy = qtype != Qtype::Greedy;
                    let looped = self.node(Kind::Loop {
                        body: head,
                        count_index: self.local_count,
                        begin_index: local_index,
                        cmin,
                        cmax,
                        pos_index: None,
                        lazy,
                    });
                    if !lazy && cmax == MAX_REPS {
                        self.top_closure_nodes.push(looped);
                    }
                    self.local_count += 1;
                    self.set_next(tail, looped);
                    self.root = looped;
                    Ok(Some(self.node(Kind::Prolog { looped })))
                }
            }
            _ => Err(self.error("Internal logic error")),
        }
    }

    /// A group's head and tail around its expression.
    fn group_body(&mut self, anonymous: bool) -> R<(u32, u32)> {
        let head = self.create_group(anonymous);
        let tail = self.root;
        let body = self.expr(tail)?;
        self.set_next(head, body);
        Ok((head, tail))
    }

    fn create_group(&mut self, anonymous: bool) -> u32 {
        let local_index = self.local_count;
        self.local_count += 1;
        let mut group_index = 0;
        if !anonymous {
            group_index = self.capturing_group_count;
            self.capturing_group_count += 1;
        }
        let head = self.node(Kind::GroupHead { local_index });
        self.root = self.node(Kind::GroupTail { local_index, group_index: group_index * 2 });
        head
    }

    fn flag(&self, ch: i32) -> R<Option<i32>> {
        Ok(Some(match char::from_u32(ch as u32).unwrap_or('\u{FFFD}') {
            'i' => CASE_INSENSITIVE,
            'm' => MULTILINE,
            's' => DOTALL,
            'd' => UNIX_LINES,
            'u' | 'c' | 'x' | 'U' => return Err(self.unsupported(&format!("the flag {}", shown(ch)))),
            _ => return Ok(None),
        }))
    }

    fn add_flag(&mut self) -> R<()> {
        let mut ch = self.peek();
        loop {
            if ch == ch_of('-') {
                ch = self.next();
                while let Some(f) = self.flag(ch)? {
                    self.flags0 &= !f;
                    ch = self.next();
                }
                return Ok(());
            }
            let Some(f) = self.flag(ch)? else { return Ok(()) };
            self.flags0 |= f;
            ch = self.next();
        }
    }

    fn qtype(&mut self) -> Qtype {
        let ch = self.next();
        if ch == ch_of('?') {
            self.next();
            Qtype::Lazy
        } else if ch == ch_of('+') {
            self.next();
            Qtype::Possessive
        } else {
            Qtype::Greedy
        }
    }

    fn curly(&mut self, prev: u32, cmin: i32) -> u32 {
        let qtype = self.qtype();
        if qtype == Qtype::Greedy
            && let Kind::Char { class } = &self.nodes[prev as usize].kind
        {
            let class = class.clone();
            return self.node(Kind::CharGreedy { class, cmin });
        }
        self.node(Kind::Curly { atom: prev, qtype, cmin, cmax: MAX_REPS })
    }

    fn closure(&mut self, prev: u32) -> R<u32> {
        let digit = |ch: i32| (ch_of('0')..=ch_of('9')).contains(&ch);
        match char::from_u32(self.peek() as u32).unwrap_or('\u{FFFD}') {
            '?' => {
                let qtype = self.qtype();
                Ok(self.node(Kind::Ques { atom: prev, qtype }))
            }
            '*' => Ok(self.curly(prev, 0)),
            '+' => Ok(self.curly(prev, 1)),
            '{' => {
                let mut ch = self.skip();
                if !digit(ch) {
                    return Err(self.error("Illegal repetition"));
                }
                let overflow = |p: &Parser| p.error("Illegal repetition range");
                let mut cmin: i32 = 0;
                // Assigned in each branch, as `Pattern.closure` assigns it.
                #[allow(clippy::needless_late_init)]
                let cmax;
                loop {
                    cmin = cmin
                        .checked_mul(10)
                        .and_then(|n| n.checked_add(ch - ch_of('0')))
                        .ok_or_else(|| overflow(self))?;
                    ch = self.read();
                    if !digit(ch) {
                        break;
                    }
                }
                if ch == ch_of(',') {
                    ch = self.read();
                    if ch == ch_of('}') {
                        self.unread();
                        return Ok(self.curly(prev, cmin));
                    }
                    let mut n: i32 = 0;
                    while digit(ch) {
                        n = n
                            .checked_mul(10)
                            .and_then(|n| n.checked_add(ch - ch_of('0')))
                            .ok_or_else(|| overflow(self))?;
                        ch = self.read();
                    }
                    cmax = n;
                } else {
                    cmax = cmin;
                }
                if ch != ch_of('}') {
                    return Err(self.error("Unclosed counted closure"));
                }
                if cmax < cmin {
                    return Err(self.error("Illegal repetition range"));
                }
                self.unread();
                let qtype = self.qtype();
                Ok(self.node(if cmin == 0 && cmax == 1 {
                    Kind::Ques { atom: prev, qtype }
                } else {
                    Kind::Curly { atom: prev, qtype, cmin, cmax }
                }))
            }
            _ => Ok(prev),
        }
    }

    /// A code point an escape spells. One that is a surrogate is refused: a pattern is a `str`, so only
    /// an escape can put one in it, and the JDK then searches with a different node than this does.
    fn spelled(&self, ch: i32) -> R<i32> {
        if (0xD800..=0xDFFF).contains(&ch) {
            return Err(self.unsupported("an escaped surrogate"));
        }
        Ok(ch)
    }

    fn o(&mut self) -> R<i32> {
        let octal = |c: i32| (ch_of('0')..=ch_of('7')).contains(&c);
        let n = self.read();
        if octal(n) {
            let m = self.read();
            if octal(m) {
                let o = self.read();
                if octal(o) && n <= ch_of('3') {
                    return Ok((n - 48) * 64 + (m - 48) * 8 + (o - 48));
                }
                self.unread();
                return Ok((n - 48) * 8 + (m - 48));
            }
            self.unread();
            return Ok(n - 48);
        }
        Err(self.error("Illegal octal escape sequence"))
    }

    fn x(&mut self) -> R<i32> {
        let hex = |c: i32| class::is_type(c, class::HEX);
        let mut n = self.read();
        if hex(n) {
            let m = self.read();
            if hex(m) {
                return Ok(class::to_digit(n) * 16 + class::to_digit(m));
            }
        } else if n == ch_of('{') && hex(self.peek()) {
            let mut ch = 0;
            loop {
                n = self.read();
                if !hex(n) {
                    break;
                }
                ch = (ch << 4) + class::to_digit(n);
                if ch > 0x10FFFF {
                    return Err(self.error("Hexadecimal codepoint is too big"));
                }
            }
            if n != ch_of('}') {
                return Err(self.error("Unclosed hexadecimal escape sequence"));
            }
            return self.spelled(ch);
        }
        Err(self.error("Illegal hexadecimal escape sequence"))
    }

    fn uxxxx(&mut self) -> R<i32> {
        let mut n = 0;
        for _ in 0..4 {
            let ch = self.read();
            if !class::is_type(ch, class::HEX) {
                return Err(self.error("Illegal Unicode escape sequence"));
            }
            n = n * 16 + class::to_digit(ch);
        }
        Ok(n)
    }

    fn u(&mut self) -> R<i32> {
        let n = self.uxxxx()?;
        if (0xD800..0xDC00).contains(&n) {
            let cur = self.cursor;
            if self.read() == ch_of('\\') && self.read() == ch_of('u') {
                let n2 = self.uxxxx()?;
                if (0xDC00..0xE000).contains(&n2) {
                    return Ok(0x10000 + ((n - 0xD800) << 10) + (n2 - 0xDC00));
                }
            }
            self.cursor = cur;
        }
        self.spelled(n)
    }

    // ---- `Node.study`

    /// What `study` finds of the nodes from `n` on: the shortest and longest text they match, and
    /// whether they match in one way only. Returns as the JDK's does, which is not always the
    /// `deterministic` it leaves in `info`.
    fn study(&self, mut n: u32, info: &mut TreeInfo) -> bool {
        loop {
            let node = &self.nodes[n as usize];
            match &node.kind {
                Kind::Accept => return info.deterministic,
                Kind::Start { .. } => {
                    self.study(node.next, info);
                    info.max_valid = false;
                    info.deterministic = false;
                    return false;
                }
                Kind::Dollar { .. } | Kind::UnixDollar { .. } => {
                    self.study(node.next, info);
                    return info.deterministic;
                }
                Kind::LineEnding => {
                    info.min_length = info.min_length.wrapping_add(1);
                    info.max_length = info.max_length.wrapping_add(2);
                }
                Kind::Char { .. } => {
                    info.min_length = info.min_length.wrapping_add(1);
                    info.max_length = info.max_length.wrapping_add(1);
                }
                Kind::Slice { buffer, .. } => {
                    info.min_length = info.min_length.wrapping_add(buffer.len() as i32);
                    info.max_length = info.max_length.wrapping_add(buffer.len() as i32);
                }
                Kind::Ques { atom, qtype } => {
                    if *qtype != Qtype::Independent {
                        let min_l = info.min_length;
                        self.study(*atom, info);
                        info.min_length = min_l;
                        info.deterministic = false;
                    } else {
                        self.study(*atom, info);
                    }
                }
                Kind::CharGreedy { cmin, .. } => {
                    info.min_length = info.min_length.wrapping_add(*cmin);
                    if info.max_valid {
                        info.max_length = info.max_length.wrapping_add(MAX_REPS);
                    }
                    info.deterministic = false;
                }
                Kind::Curly { atom, cmin, cmax, .. } | Kind::GroupCurly { atom, cmin, cmax, .. } => {
                    let (min_l, max_l, max_v, detm) =
                        (info.min_length, info.max_length, info.max_valid, info.deterministic);
                    *info = TreeInfo::new();
                    self.study(*atom, info);
                    let mut temp = info.min_length.wrapping_mul(*cmin).wrapping_add(min_l);
                    if temp < min_l {
                        temp = 0xFFF_FFFF;
                    }
                    info.min_length = temp;
                    if max_v & info.max_valid {
                        temp = info.max_length.wrapping_mul(*cmax).wrapping_add(max_l);
                        info.max_length = temp;
                        if temp < max_l {
                            info.max_valid = false;
                        }
                    } else {
                        info.max_valid = false;
                    }
                    info.deterministic = if info.deterministic && cmin == cmax { detm } else { false };
                }
                Kind::BranchConn => return info.deterministic,
                Kind::Branch { atoms, conn } => {
                    let mut min_l = info.min_length;
                    let mut max_l = info.max_length;
                    let mut max_v = info.max_valid;
                    let mut min_l2 = i32::MAX;
                    let mut max_l2 = -1;
                    for atom in atoms {
                        *info = TreeInfo::new();
                        if let Some(atom) = atom {
                            self.study(*atom, info);
                        }
                        min_l2 = min_l2.min(info.min_length);
                        max_l2 = max_l2.max(info.max_length);
                        max_v &= info.max_valid;
                    }
                    min_l = min_l.wrapping_add(min_l2);
                    max_l = max_l.wrapping_add(max_l2);
                    *info = TreeInfo::new();
                    self.study(self.nodes[*conn as usize].next, info);
                    info.min_length = info.min_length.wrapping_add(min_l);
                    info.max_length = info.max_length.wrapping_add(max_l);
                    info.max_valid &= max_v;
                    info.deterministic = false;
                    return false;
                }
                Kind::Prolog { .. } | Kind::Loop { .. } => {
                    info.max_valid = false;
                    info.deterministic = false;
                    return false;
                }
                Kind::BackRef { .. } => info.max_valid = false,
                Kind::LastAccept
                | Kind::LookBehindEnd
                | Kind::Begin
                | Kind::End
                | Kind::Caret
                | Kind::UnixCaret
                | Kind::GroupHead { .. }
                | Kind::GroupTail { .. }
                | Kind::Pos { .. }
                | Kind::Neg { .. }
                | Kind::Behind { .. }
                | Kind::Bound { .. } => {}
            }
            n = node.next;
        }
    }
}
