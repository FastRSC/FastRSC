//! `Pattern`'s nodes matching, each as the JDK's `match` method does it: the order alternatives are
//! tried in, what a failed attempt restores and what it leaves, are the JDK's, so a match's groups are.
//! Indices are UTF-16 units and `i32`, as there: a look-behind's bounds can be negative.

use std::collections::HashSet;

use super::class::{self, Class};
use super::parse::{BOUND_LEFT, BOUND_NONE, BOUND_RIGHT, Kind, Program, Qtype};
use crate::character;

/// The JDK matches by recursion and throws `StackOverflowError` where a text needs more of it than
/// the thread's stack holds; a match is refused here at this many nested attempts.
pub(super) const MAX_DEPTH: u32 = 6000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Abort {
    StackOverflow,
    IndexOutOfBounds,
}

/// A `Matcher`'s state, which outlives a search: a `find` starts from the last one's.
pub(super) struct State {
    pub first: i32,
    pub last: i32,
    pub groups: Vec<i32>,
    pub locals: Vec<i32>,
    pub locals_pos: Vec<Option<HashSet<i32>>>,
}

pub(super) struct Exec<'a> {
    pub prog: &'a Program,
    pub text: &'a [u16],
    pub st: &'a mut State,
    pub to: i32,
    /// `Matcher.ENDANCHOR`: the match ends where the text does.
    pub end_anchor: bool,
    pub lookbehind_to: i32,
    pub depth: u32,
    pub abort: Option<Abort>,
}

fn is_high(u: u16) -> bool {
    (0xD800..0xDC00).contains(&u)
}

fn is_low(u: u16) -> bool {
    (0xDC00..0xE000).contains(&u)
}

fn pair(high: u16, low: u16) -> i32 {
    0x10000 + ((high as i32 - 0xD800) << 10) + (low as i32 - 0xDC00)
}

fn char_count(cp: i32) -> i32 {
    if cp >= 0x10000 { 2 } else { 1 }
}

impl Exec<'_> {
    fn at(&mut self, i: i32) -> u16 {
        match self.text.get(i as usize) {
            Some(&u) if i >= 0 => u,
            _ => {
                self.abort = Some(Abort::IndexOutOfBounds);
                0
            }
        }
    }

    /// `Character.codePointAt`: a surrogate with no partner is its own code point.
    fn code_point_at(&mut self, i: i32) -> i32 {
        let c1 = self.at(i);
        if is_high(c1)
            && let Some(&c2) = self.text.get(i as usize + 1)
            && is_low(c2)
        {
            return pair(c1, c2);
        }
        c1 as i32
    }

    fn code_point_before(&mut self, i: i32) -> i32 {
        let c2 = self.at(i - 1);
        if is_low(c2) && i > 1 {
            let c1 = self.at(i - 2);
            if is_high(c1) {
                return pair(c1, c2);
            }
        }
        c2 as i32
    }

    /// `Pattern.countChars`: the units `n` code points take from `index` on, or before it for `-n`.
    fn count_chars(&mut self, index: i32, n: i32) -> i32 {
        let length = self.text.len() as i32;
        if n == 1 && index >= 0 && index < length && !is_high(self.at(index)) {
            return 1;
        }
        let mut x = index;
        if n >= 0 {
            let mut i = 0;
            while x < length && i < n {
                x += 1;
                if is_high(self.at(x - 1)) && x < length && is_low(self.at(x)) {
                    x += 1;
                }
                i += 1;
            }
            return x - index;
        }
        if index == 0 {
            return 0;
        }
        let len = n.wrapping_neg();
        let mut i = 0;
        while x > 0 && i < len {
            x -= 1;
            if is_low(self.at(x)) && x > 0 && is_high(self.at(x - 1)) {
                x -= 1;
            }
            i += 1;
        }
        index - x
    }

    fn is(&self, class: &Class, ch: i32) -> bool {
        class.pred.is(ch, &self.prog.bits)
    }

    fn enter(&mut self) -> bool {
        if self.abort.is_some() {
            return false;
        }
        if self.depth >= MAX_DEPTH {
            self.abort = Some(Abort::StackOverflow);
            return false;
        }
        self.depth += 1;
        true
    }

    /// `node.match(matcher, i, seq)`.
    pub fn m(&mut self, node: u32, i: i32) -> bool {
        if !self.enter() {
            return false;
        }
        let matched = self.run(node, i);
        self.depth -= 1;
        matched
    }

    fn accept(&mut self, i: i32) -> bool {
        self.st.last = i;
        self.st.groups[0] = self.st.first;
        self.st.groups[1] = i;
        true
    }

    /// A node that goes on to its `next` and returns what that returns loops here instead.
    fn run(&mut self, mut n: u32, mut i: i32) -> bool {
        let prog = self.prog;
        loop {
            let node = &prog.nodes[n as usize];
            let next = node.next;
            match &node.kind {
                Kind::Accept => return self.accept(i),
                Kind::LastAccept => return !(self.end_anchor && i != self.to) && self.accept(i),
                Kind::LookBehindEnd => return i == self.lookbehind_to,
                Kind::Start { min_length, supplementary } => return self.start(next, *min_length, *supplementary, i),
                Kind::Begin => {
                    if i == 0 && self.m(next, i) {
                        self.st.first = i;
                        self.st.groups[0] = i;
                        self.st.groups[1] = self.st.last;
                        return true;
                    }
                    return false;
                }
                Kind::End => {
                    if i != self.to {
                        return false;
                    }
                }
                Kind::Caret => {
                    // Not at the end of the text, even after a line terminator.
                    if i == self.to {
                        return false;
                    }
                    if i > 0 {
                        let ch = self.at(i - 1);
                        if !class::is_line_terminator(ch as i32) || (ch == 0x0D && self.at(i) == 0x0A) {
                            return false;
                        }
                    }
                }
                Kind::UnixCaret => {
                    if i == self.to || (i > 0 && self.at(i - 1) != 0x0A) {
                        return false;
                    }
                }
                Kind::Dollar { multiline } => {
                    let end = self.to;
                    if !multiline {
                        if i < end - 2 {
                            return false;
                        }
                        if i == end - 2 && (self.at(i) != 0x0D || self.at(i + 1) != 0x0A) {
                            return false;
                        }
                    }
                    if i < end {
                        let ch = self.at(i);
                        if ch == 0x0A {
                            // Not between a carriage return and its line feed.
                            if i > 0 && self.at(i - 1) == 0x0D {
                                return false;
                            }
                        } else if !class::is_line_terminator(ch as i32) {
                            return false;
                        }
                    }
                }
                Kind::UnixDollar { multiline } => {
                    if i < self.to && (self.at(i) != 0x0A || (!multiline && i != self.to - 1)) {
                        return false;
                    }
                }
                Kind::LineEnding => {
                    if i >= self.to {
                        return false;
                    }
                    let ch = self.at(i);
                    if matches!(ch, 0x0A | 0x0B | 0x0C | 0x85 | 0x2028 | 0x2029) {
                        i += 1;
                    } else if ch == 0x0D {
                        i += 1;
                        if i < self.to && self.at(i) == 0x0A && self.m(next, i + 1) {
                            return true;
                        }
                    } else {
                        return false;
                    }
                }
                Kind::Char { class } => {
                    if i >= self.to {
                        return false;
                    }
                    if class.bmp {
                        if !self.is(class, self.text[i as usize] as i32) {
                            return false;
                        }
                        i += 1;
                    } else {
                        let ch = self.code_point_at(i);
                        i += char_count(ch);
                        if i > self.to || !self.is(class, ch) {
                            return false;
                        }
                    }
                }
                Kind::Slice { buffer, insensitive, supplementary } => {
                    for &want in buffer {
                        if i >= self.to {
                            return false;
                        }
                        let c = if *supplementary { self.code_point_at(i) } else { self.at(i) as i32 };
                        if want != c && !(*insensitive && want == class::to_lower(c)) {
                            return false;
                        }
                        i += if *supplementary { char_count(c) } else { 1 };
                        if i > self.to {
                            return false;
                        }
                    }
                }
                Kind::Ques { atom, qtype } => match qtype {
                    Qtype::Greedy => {
                        if self.m(*atom, i) && self.m(next, self.st.last) {
                            return true;
                        }
                    }
                    Qtype::Lazy => {
                        if self.m(next, i) {
                            return true;
                        }
                        if !self.m(*atom, i) {
                            return false;
                        }
                        i = self.st.last;
                    }
                    Qtype::Possessive => {
                        if self.m(*atom, i) {
                            i = self.st.last;
                        }
                    }
                    Qtype::Independent => {
                        if !self.m(*atom, i) {
                            return false;
                        }
                        i = self.st.last;
                    }
                },
                Kind::CharGreedy { class, cmin } => return self.char_greedy(class, *cmin, next, i),
                Kind::Curly { atom, qtype, cmin, cmax } => {
                    for _ in 0..*cmin {
                        if !self.m(*atom, i) {
                            return false;
                        }
                        i = self.st.last;
                    }
                    match qtype {
                        Qtype::Greedy => return self.curly0(*atom, next, *cmax, i, *cmin),
                        Qtype::Lazy => {
                            let mut j = *cmin;
                            loop {
                                if self.m(next, i) {
                                    return true;
                                }
                                if j >= *cmax || !self.m(*atom, i) || i == self.st.last {
                                    return false;
                                }
                                i = self.st.last;
                                j += 1;
                            }
                        }
                        _ => {
                            let mut j = *cmin;
                            while j < *cmax {
                                if !self.m(*atom, i) || i == self.st.last {
                                    break;
                                }
                                i = self.st.last;
                                j += 1;
                            }
                        }
                    }
                }
                Kind::GroupCurly { .. } => return self.group_curly(n, i),
                Kind::BranchConn => {}
                Kind::Branch { atoms, conn } => {
                    for atom in atoms {
                        let matched = match atom {
                            None => self.m(prog.nodes[*conn as usize].next, i),
                            Some(atom) => self.m(*atom, i),
                        };
                        if matched {
                            return true;
                        }
                    }
                    return false;
                }
                Kind::GroupHead { local_index } => {
                    let save = self.st.locals[*local_index];
                    self.st.locals[*local_index] = i;
                    let ret = self.m(next, i);
                    self.st.locals[*local_index] = save;
                    return ret;
                }
                Kind::GroupTail { local_index, group_index } => {
                    let tmp = self.st.locals[*local_index];
                    if tmp < 0 {
                        // The body of a `GroupCurly`, which sets the group itself.
                        self.st.last = i;
                        return true;
                    }
                    let (start, end) = (self.st.groups[*group_index], self.st.groups[*group_index + 1]);
                    self.st.groups[*group_index] = tmp;
                    self.st.groups[*group_index + 1] = i;
                    if self.m(next, i) {
                        return true;
                    }
                    self.st.groups[*group_index] = start;
                    self.st.groups[*group_index + 1] = end;
                    return false;
                }
                Kind::Prolog { looped } => return self.loop_init(*looped, i),
                Kind::Loop { .. } => return self.looped(n, i),
                Kind::BackRef { group_index, insensitive } => {
                    if *group_index >= self.st.groups.len() {
                        return false;
                    }
                    let j = self.st.groups[*group_index];
                    let size = self.st.groups[*group_index + 1] - j;
                    if j < 0 || i + size > self.to {
                        return false;
                    }
                    if *insensitive {
                        if !self.back_ref_insensitive(i, j, size) {
                            return false;
                        }
                    } else {
                        for index in 0..size {
                            if self.at(i + index) != self.at(j + index) {
                                return false;
                            }
                        }
                    }
                    i += size;
                }
                Kind::Pos { cond } => {
                    if !self.m(*cond, i) {
                        return false;
                    }
                }
                Kind::Neg { cond } => {
                    if self.m(*cond, i) {
                        return false;
                    }
                }
                Kind::Behind { cond, rmax, rmin, supplementary, negative } => {
                    let (rmax, rmin) = if *supplementary {
                        (self.count_chars(i, rmax.wrapping_neg()), self.count_chars(i, rmin.wrapping_neg()))
                    } else {
                        (*rmax, *rmin)
                    };
                    let from = i.wrapping_sub(rmax).max(0);
                    let saved = self.lookbehind_to;
                    self.lookbehind_to = i;
                    let mut matched = false;
                    let mut j = i.wrapping_sub(rmin);
                    while !matched && j >= from {
                        matched = self.m(*cond, j);
                        j -= if *supplementary && j > from { self.count_chars(j, -1) } else { 1 };
                    }
                    self.lookbehind_to = saved;
                    if matched == *negative {
                        return false;
                    }
                }
                Kind::Bound { kind } => {
                    if self.bound(i) & kind == 0 {
                        return false;
                    }
                }
            }
            n = next;
        }
    }

    fn start(&mut self, next: u32, min_length: i32, supplementary: bool, mut i: i32) -> bool {
        let guard = self.to - min_length;
        while i <= guard {
            if self.m(next, i) {
                self.st.first = i;
                self.st.groups[0] = i;
                self.st.groups[1] = self.st.last;
                return true;
            }
            if self.abort.is_some() || i == guard {
                break;
            }
            i += 1;
            if supplementary && is_high(self.at(i - 1)) && (i as usize) < self.text.len() && is_low(self.at(i)) {
                i += 1;
            }
        }
        false
    }

    fn char_greedy(&mut self, class: &Class, cmin: i32, next: u32, mut i: i32) -> bool {
        let starti = i;
        let mut n = 0;
        let to = self.to;
        if class.bmp {
            while i < to && self.is(class, self.text[i as usize] as i32) {
                i += 1;
                n += 1;
            }
            while n >= cmin {
                if self.m(next, i) {
                    return true;
                }
                i -= 1;
                n -= 1;
            }
            return false;
        }
        while i < to {
            let mut ch = self.code_point_at(i);
            let mut len = char_count(ch);
            if i + len > to {
                ch = self.at(i) as i32;
                len = 1;
            }
            if !self.is(class, ch) {
                break;
            }
            i += len;
            n += 1;
        }
        while n >= cmin {
            if self.m(next, i) {
                return true;
            }
            if n == cmin {
                return false;
            }
            let ch = self.code_point_before(i);
            i = starti.max(i - char_count(ch));
            n -= 1;
        }
        false
    }

    /// `Curly.match0`: greedy, backing off by the length of the atom's first match where every match
    /// had that length.
    fn curly0(&mut self, atom: u32, next: u32, cmax: i32, mut i: i32, mut j: i32) -> bool {
        if !self.enter() {
            return false;
        }
        let matched = 'matched: {
            if j >= cmax {
                break 'matched self.m(next, i);
            }
            let back_limit = j;
            if self.m(atom, i) {
                let k = self.st.last - i;
                if k != 0 {
                    i = self.st.last;
                    j += 1;
                    while j < cmax {
                        if !self.m(atom, i) {
                            break;
                        }
                        if i + k != self.st.last {
                            if self.curly0(atom, next, cmax, self.st.last, j + 1) {
                                break 'matched true;
                            }
                            break;
                        }
                        i += k;
                        j += 1;
                    }
                    while j >= back_limit {
                        if self.m(next, i) {
                            break 'matched true;
                        }
                        i -= k;
                        j -= 1;
                    }
                    break 'matched false;
                }
            }
            self.m(next, i)
        };
        self.depth -= 1;
        matched
    }

    fn group_curly(&mut self, n: u32, mut i: i32) -> bool {
        let prog = self.prog;
        let node = &prog.nodes[n as usize];
        let Kind::GroupCurly { atom, qtype, cmin, cmax, local_index, group_index, capture } = &node.kind else {
            unreachable!()
        };
        let (atom, cmin, cmax, g, capture, next) = (*atom, *cmin, *cmax, *group_index, *capture, node.next);
        let save0 = self.st.locals[*local_index];
        let (mut save1, mut save2) = (0, 0);
        if capture {
            save1 = self.st.groups[g];
            save2 = self.st.groups[g + 1];
        }
        // The group's tail leaves the group to this node.
        self.st.locals[*local_index] = -1;
        let mut ret = true;
        for _ in 0..cmin {
            if self.m(atom, i) {
                if capture {
                    self.st.groups[g] = i;
                    self.st.groups[g + 1] = self.st.last;
                }
                i = self.st.last;
            } else {
                ret = false;
                break;
            }
        }
        if ret {
            ret = match qtype {
                Qtype::Greedy => self.group_curly0(atom, next, cmax, g, capture, i, cmin),
                Qtype::Lazy => {
                    let mut j = cmin;
                    loop {
                        if self.m(next, i) {
                            break true;
                        }
                        if j >= cmax || !self.m(atom, i) || i == self.st.last {
                            break false;
                        }
                        if capture {
                            self.st.groups[g] = i;
                            self.st.groups[g + 1] = self.st.last;
                        }
                        i = self.st.last;
                        j += 1;
                    }
                }
                _ => {
                    let mut j = cmin;
                    while j < cmax {
                        if !self.m(atom, i) {
                            break;
                        }
                        if capture {
                            self.st.groups[g] = i;
                            self.st.groups[g + 1] = self.st.last;
                        }
                        if i == self.st.last {
                            break;
                        }
                        i = self.st.last;
                        j += 1;
                    }
                    self.m(next, i)
                }
            };
        }
        if !ret {
            self.st.locals[*local_index] = save0;
            if capture {
                self.st.groups[g] = save1;
                self.st.groups[g + 1] = save2;
            }
        }
        ret
    }

    /// `GroupCurly.match0`.
    #[allow(clippy::too_many_arguments)]
    fn group_curly0(
        &mut self,
        atom: u32,
        next: u32,
        cmax: i32,
        g: usize,
        capture: bool,
        mut i: i32,
        mut j: i32,
    ) -> bool {
        if !self.enter() {
            return false;
        }
        let min = j;
        let (mut save0, mut save1) = (0, 0);
        if capture {
            save0 = self.st.groups[g];
            save1 = self.st.groups[g + 1];
        }
        let matched = 'matched: {
            'once: {
                if j >= cmax || !self.m(atom, i) {
                    break 'once;
                }
                let k = self.st.last - i;
                if k <= 0 {
                    if capture {
                        self.st.groups[g] = i;
                        self.st.groups[g + 1] = i + k;
                    }
                    i += k;
                    break 'once;
                }
                loop {
                    if capture {
                        self.st.groups[g] = i;
                        self.st.groups[g + 1] = i + k;
                    }
                    i += k;
                    j += 1;
                    if j >= cmax || !self.m(atom, i) {
                        break;
                    }
                    if i + k != self.st.last {
                        if self.group_curly0(atom, next, cmax, g, capture, i, j) {
                            break 'matched true;
                        }
                        break;
                    }
                }
                while j > min {
                    if self.m(next, i) {
                        if capture {
                            self.st.groups[g + 1] = i;
                            self.st.groups[g] = i - k;
                        }
                        break 'matched true;
                    }
                    i -= k;
                    if capture {
                        self.st.groups[g + 1] = i;
                        self.st.groups[g] = i - k;
                    }
                    j -= 1;
                }
            }
            if capture {
                self.st.groups[g] = save0;
                self.st.groups[g + 1] = save1;
            }
            self.m(next, i)
        };
        self.depth -= 1;
        matched
    }

    /// `Loop.matchInit` and `LazyLoop.matchInit`.
    fn loop_init(&mut self, looped: u32, i: i32) -> bool {
        let node = &self.prog.nodes[looped as usize];
        let Kind::Loop { body, count_index, cmin, cmax, pos_index, lazy, .. } = &node.kind else { unreachable!() };
        let save = self.st.locals[*count_index];
        if let Some(p) = pos_index
            && self.st.locals_pos[*p].is_none()
        {
            self.st.locals_pos[*p] = Some(HashSet::new());
        }
        let ret;
        if 0 < *cmin {
            self.st.locals[*count_index] = 1;
            ret = self.m(*body, i);
        } else if *lazy {
            if self.m(node.next, i) {
                ret = true;
            } else if 0 < *cmax {
                self.st.locals[*count_index] = 1;
                ret = self.m(*body, i);
            } else {
                ret = false;
            }
        } else if 0 < *cmax {
            self.st.locals[*count_index] = 1;
            ret = self.m(*body, i) || self.m(node.next, i);
        } else {
            ret = self.m(node.next, i);
        }
        self.st.locals[*count_index] = save;
        ret
    }

    /// `Loop.match` and `LazyLoop.match`, reached from the group's tail after each pass of the body.
    fn looped(&mut self, n: u32, i: i32) -> bool {
        let node = &self.prog.nodes[n as usize];
        let Kind::Loop { body, count_index, begin_index, cmin, cmax, pos_index, lazy } = &node.kind else {
            unreachable!()
        };
        let (body, c, next) = (*body, *count_index, node.next);
        // A pass that matched nothing does not repeat.
        if i > self.st.locals[*begin_index] {
            let count = self.st.locals[c];
            if count < *cmin {
                self.st.locals[c] = count + 1;
                let b = self.m(body, i);
                if !b {
                    self.st.locals[c] = count;
                }
                return b;
            }
            if *lazy {
                if self.m(next, i) {
                    return true;
                }
                if count < *cmax {
                    self.st.locals[c] = count + 1;
                    let b = self.m(body, i);
                    if !b {
                        self.st.locals[c] = count;
                    }
                    return b;
                }
                return false;
            }
            if count < *cmax {
                // A pass that failed from this index before fails again.
                let failed_here = |st: &State| match pos_index {
                    Some(p) => st.locals_pos[*p].as_ref().is_some_and(|set| set.contains(&i)),
                    None => false,
                };
                if failed_here(self.st) {
                    return self.m(next, i);
                }
                self.st.locals[c] = count + 1;
                if self.m(body, i) {
                    return true;
                }
                self.st.locals[c] = count;
                if let Some(p) = pos_index
                    && let Some(set) = &mut self.st.locals_pos[*p]
                {
                    set.insert(i);
                }
            }
        }
        self.m(next, i)
    }

    /// `CIBackRef.match` without `UNICODE_CASE`, over the group's `size` units from `j`.
    fn back_ref_insensitive(&mut self, i: i32, mut j: i32, size: i32) -> bool {
        let mut x = i;
        let mut code_points = size;
        let mut index = 0;
        while index < code_points {
            let c1 = self.code_point_at(x);
            let c2 = self.code_point_at(j);
            if c1 != c2 && class::to_lower(c1) != class::to_lower(c2) {
                return false;
            }
            x += char_count(c1);
            j += char_count(c2);
            if c1 >= 0x10000 {
                code_points -= 1;
            }
            index += 1;
        }
        true
    }

    fn word_at(&mut self, ch: i32, i: i32) -> bool {
        class::is_type(ch, class::WORD) || (character::is_non_spacing_mark(ch as u32) && self.has_base_character(i))
    }

    /// `Bound.check`: which side of `i`, if one alone, is a word character. A non-spacing mark is one
    /// when only such marks stand between it and a letter or a digit before it.
    fn bound(&mut self, i: i32) -> i32 {
        let mut left = false;
        if i > 0 {
            let ch = self.code_point_before(i);
            left = self.word_at(ch, i - 1);
        }
        let mut right = false;
        if i < self.to {
            let ch = self.code_point_at(i);
            right = self.word_at(ch, i);
        }
        if left ^ right { if right { BOUND_LEFT } else { BOUND_RIGHT } } else { BOUND_NONE }
    }

    fn has_base_character(&mut self, i: i32) -> bool {
        let mut x = i;
        while x >= 0 {
            let ch = self.code_point_at(x) as u32;
            if character::is_letter_or_digit(ch) {
                return true;
            }
            if !character::is_non_spacing_mark(ch) {
                return false;
            }
            x -= 1;
        }
        false
    }
}
