//! Runs a program one tick at a time, as lang/run.ts does (its comments are the spec; this follows it step for step):
//! `onTick` from the top, and what it returns is sent. The trace (marks) is made only when asked for: the interpreter
//! is compiled twice, with and without it, so a tick that is not watched pays nothing for it. What the trace's words
//! need evaluated (a warning's condition, read with its values) is evaluated either way, since it counts as work and asks
//! the host, as in the lab.

use crate::api::{BUDGET, Command, CompareOp, DEF_KINDS, MAX_CALLS, MAX_COMMANDS, MathFn, Name};
use crate::host::{Host, Made};
use crate::program::{ArithOp, AssignOp, NONE, Program, S, Side, Span, X};
use crate::text::{self, js_num, json_str, utf16_cmp, utf16_index_of, utf16_len, words};
use crate::value::{
    CmdRec, Cx, Frame, Heap, Site, Stack, Value, cmd_of, frames_of, kept_bytes, list_item, list_len, same, str_of,
    truthy,
};

/// Text of a tick's result: in `Outcome::text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TextSpan {
    pub off: u32,
    pub len: u32,
}

/// What a call came to: met (done), run (commands sent), wait (idle), warn (nothing could be done).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalState {
    Met,
    Run,
    Wait,
    Warn,
}

impl GoalState {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalState::Met => "met",
            GoalState::Run => "run",
            GoalState::Wait => "wait",
            GoalState::Warn => "warn",
        }
    }
}

/// What the trace marks at a place in the code (run.ts's `Mark`).
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub site: Site,
    pub kind: MarkKind,
}

#[derive(Clone, Copy, Debug)]
pub enum MarkKind {
    If {
        holds: bool,
        parts: bool,
    },
    Test {
        holds: bool,
    },
    Loop {
        n: u32,
    },
    Case {
        value: TextSpan,
    },
    Ran,
    /// `fun` is a name of the program's: `Outcome::name`.
    Step {
        fun: u32,
        state: GoalState,
        why: TextSpan,
        source: bool,
    },
}

/// A packet the tick sends, and the command that made it.
#[derive(Clone, Debug)]
pub struct Sent<P> {
    pub packet: P,
    pub cmd: Command,
    pub why: TextSpan,
    pub site: Site,
}

/// A function running when the first command sent was made, or the command itself.
#[derive(Clone, Copy, Debug)]
pub struct Running {
    pub fun: u32,
    pub imported: bool,
    pub site: Site,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub site: Site,
    pub message: String,
}

/// A bot's state between ticks: its top-level variables, by the program's order, and its count of objects made.
pub struct Bot<P> {
    globals: Box<[Value<P>]>,
    serial: u32,
}

impl<P> Clone for Bot<P> {
    fn clone(&self) -> Self {
        Bot { globals: self.globals.clone(), serial: self.serial }
    }
}

impl<P> Bot<P> {
    pub fn globals(&self) -> &[Value<P>] {
        &self.globals
    }

    /// The bytes the bot takes: its own, its variables', and what they keep.
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.globals.len() * std::mem::size_of::<Value<P>>()
            + self.globals.iter().map(kept_bytes).sum::<usize>()
    }
}

/// A done with a note or a warning, as the tick says why: its text, and for a warning the condition that led to it,
/// once known.
#[derive(Clone, Copy)]
struct Note {
    /// Its mark; NONE without the trace.
    mark: u32,
    warning: bool,
    text: Option<TextSpan>,
    cond: Option<TextSpan>,
    /// The calls running when it was made: only that function's own conditions explain it. NONE for a command's.
    depth: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NullFrom {
    None,
    Done,
    /// A done with a note or a warning: its note.
    Note(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sig {
    Normal,
    Break,
    Continue,
    Return,
}

/// Why evaluation stopped: a fault, its error the machine's; or a `?.` on undefined, unwinding to its chain.
enum Stop {
    Fault,
    Short,
}

type R<T> = Result<T, Stop>;

/// What runs ticks: the scratch every tick reuses, for any bot of any program. One a thread.
pub struct Machine<P> {
    heap: Heap<P>,
    vals: Vec<Value<P>>,
    marks: Vec<Mark>,
    out: String,
    scratch: String,
    notes: Vec<Note>,
    sent: Vec<Sent<P>>,
    chain: Vec<Running>,
    flat: Vec<Value<P>>,
    frames: Vec<Frame>,
    error: Option<Error>,
}

impl<P: Clone> Default for Machine<P> {
    fn default() -> Self {
        Self::new()
    }
}

/// A tick's result (run.ts's `TickResult`), read from the machine until its next tick.
pub struct Outcome<'a, P> {
    m: &'a Machine<P>,
    prog: &'a Program,
    /// A top-level variable changed.
    pub wrote: bool,
    /// How much work the tick took, in nodes.
    pub work: u32,
}

impl<'a, P> Outcome<'a, P> {
    /// The packets the tick sends, in order; idle sends none but is one.
    pub fn sent(&self) -> &'a [Sent<P>] {
        &self.m.sent
    }

    /// In order, everything this tick's run decided; empty without the trace.
    pub fn marks(&self) -> &'a [Mark] {
        &self.m.marks
    }

    /// Where the first command sent was made: the functions running, outermost first, and the command.
    pub fn chain(&self) -> &'a [Running] {
        &self.m.chain
    }

    pub fn error(&self) -> Option<&'a Error> {
        self.m.error.as_ref()
    }

    pub fn text(&self, t: TextSpan) -> &'a str {
        &self.m.out[t.off as usize..(t.off + t.len) as usize]
    }

    pub fn name(&self, id: u32) -> &'a str {
        self.prog.str(id)
    }
}

impl<P: Clone> Machine<P> {
    pub fn new() -> Self {
        Machine {
            heap: Heap::default(),
            vals: Vec::new(),
            marks: Vec::new(),
            out: String::new(),
            scratch: String::new(),
            notes: Vec::new(),
            sent: Vec::new(),
            chain: Vec::new(),
            flat: Vec::new(),
            frames: Vec::new(),
            error: None,
        }
    }

    fn clear(&mut self) {
        self.heap.clear();
        self.vals.clear();
        self.marks.clear();
        self.out.clear();
        self.notes.clear();
        self.sent.clear();
        self.chain.clear();
        self.flat.clear();
        self.error = None;
    }

    /// A host's context outside a run, and a list for arguments: for asking the host again what a run asked.
    pub(crate) fn with_cx<R>(&mut self, prog: &Program, f: impl FnOnce(&mut Cx<P>, &mut Vec<Value<P>>) -> R) -> R {
        self.clear();
        f(&mut Cx { heap: &mut self.heap, prog }, &mut self.vals)
    }

    /// Runs the top level once: the variables' first values, the bot's state, and the constants.
    pub fn start<H: Host<Packet = P>>(&mut self, p: &Program, host: &mut H) -> Result<Bot<P>, Error> {
        self.clear();
        self.heap.serial = 0;
        let mut globals: Box<[Value<P>]> = (0..p.globals.len()).map(|_| Value::Undef).collect();
        let mut r = Run::<H, false>::new(p, self, &mut globals, host);
        for (i, g) in p.globals.iter().enumerate() {
            match r.expr(g.init) {
                Ok(v) => r.g[i] = r.m.heap.keep(&v),
                Err(_) => return Err(r.m.error.take().expect("a fault's error")),
            }
        }
        Ok(Bot { globals, serial: self.heap.serial })
    }

    /// One tick: `onTick` from the top; what it returns is sent. `bot` is updated in place. With `trace`, the marks.
    pub fn tick<'a, H: Host<Packet = P>>(
        &'a mut self,
        p: &'a Program,
        bot: &mut Bot<P>,
        host: &mut H,
        trace: bool,
    ) -> Outcome<'a, P> {
        self.clear();
        self.heap.serial = bot.serial;
        let (wrote, work) = if trace {
            Run::<H, true>::new(p, self, &mut bot.globals, host).tick()
        } else {
            Run::<H, false>::new(p, self, &mut bot.globals, host).tick()
        };
        bot.serial = self.heap.serial;
        Outcome { m: self, prog: p, wrote, work }
    }
}

struct Run<'a, H: Host, const T: bool> {
    p: &'a Program,
    m: &'a mut Machine<H::Packet>,
    g: &'a mut [Value<H::Packet>],
    host: &'a mut H,
    /// Where the running function's locals start in `m.vals`.
    base: usize,
    /// The running function is the library's: whose source the spans are in.
    lib: bool,
    /// The calls running, onTick aside.
    depth: u32,
    /// The innermost call running, in the heap's frames; NONE for onTick's code.
    frame: u32,
    /// Where the null last returned came from: a done() with a note or a warning, or a bare done().
    null_from: NullFrom,
    /// The return statement that ended the last call; None when it fell off its end.
    returned_at: Option<Span>,
    /// What the last return returned.
    ret: Value<H::Packet>,
    wrote: bool,
    work: u32,
}

/// A value as a template shows it.
fn show<P, H: Host<Packet = P>>(p: &Program, heap: &Heap<P>, host: &H, out: &mut String, v: &Value<P>) {
    match v {
        Value::Undef => out.push_str("undefined"),
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => js_num(out, *n),
        Value::Lit(_) | Value::Text { .. } | Value::Kept(_) => out.push_str(str_of(p, heap, v).unwrap_or("")),
        Value::Handle { kind, .. } => {
            out.push('[');
            out.push_str(host.kind_name(*kind));
            out.push(']');
        }
        Value::Cmd(_) | Value::KeptCmd(_) => {
            out.push('[');
            out.push_str(cmd_of(heap, v).map_or("", |c| c.cmd.as_str()));
            out.push(']');
        }
        Value::Def { kind, .. } => {
            out.push('[');
            out.push_str(DEF_KINDS[*kind as usize]);
            out.push(']');
        }
        _ => {
            let n = list_len(v).unwrap_or(0);
            for i in 0..n {
                if i > 0 {
                    out.push(',');
                }
                show(p, heap, host, out, &list_item(p, heap, v, i));
            }
        }
    }
}

/// A value as code writes it: lists in brackets, text quoted.
fn literal<P, H: Host<Packet = P>>(p: &Program, heap: &Heap<P>, host: &H, out: &mut String, v: &Value<P>) {
    if let Some(n) = list_len(v) {
        out.push('[');
        for i in 0..n {
            if i > 0 {
                out.push_str(", ");
            }
            literal(p, heap, host, out, &list_item(p, heap, v, i));
        }
        out.push(']');
    } else if let Some(s) = str_of(p, heap, v) {
        json_str(out, s);
    } else {
        show(p, heap, host, out, v);
    }
}

/// A value in words: a list as "a, b or c".
fn value_text<P, H: Host<Packet = P>>(p: &Program, heap: &Heap<P>, host: &H, v: &Value<P>) -> String {
    let mut out = String::new();
    match list_len(v) {
        Some(n) if n > 1 => {
            for i in 0..n - 1 {
                if i > 0 {
                    out.push_str(", ");
                }
                show(p, heap, host, &mut out, &list_item(p, heap, v, i));
            }
            out.push_str(" or ");
            show(p, heap, host, &mut out, &list_item(p, heap, v, n - 1));
        }
        Some(n) => show(p, heap, host, &mut out, &if n == 1 { list_item(p, heap, v, 0) } else { Value::Undef }),
        None => show(p, heap, host, &mut out, v),
    }
    out
}

/// `Math.min` and `Math.max`, NaN and the signed zeros as JavaScript has them.
fn min_max(xs: impl Iterator<Item = f64>, max: bool) -> f64 {
    let mut r = if max { f64::NEG_INFINITY } else { f64::INFINITY };
    let mut nan = false;
    for x in xs {
        if x.is_nan() {
            nan = true;
        } else if (max && (x > r || (x == 0.0 && r == 0.0 && r.is_sign_negative())))
            || (!max && (x < r || (x == 0.0 && r == 0.0 && x.is_sign_negative())))
        {
            r = x;
        }
    }
    if nan { f64::NAN } else { r }
}

/// `Math.round`: the nearest integer, halves up; -0 for -0.5 up to 0.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if (-0.5..0.0).contains(&x) {
        return -0.0;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// Words, then more words when there are any.
fn spaced(mut a: String, b: &str) -> String {
    if !b.is_empty() {
        a.push(' ');
        a.push_str(b);
    }
    a
}

const OPS: [(&str, &str); 7] = [("<=", "≤"), (">=", "≥"), ("==", "="), ("!=", "≠"), ("*", "×"), ("/", "÷"), ("-", "−")];

fn op_text(op: &str) -> &str {
    OPS.iter().find(|(k, _)| *k == op).map_or(op, |(_, v)| v)
}

fn arith_str(op: ArithOp) -> &'static str {
    match op {
        ArithOp::Add => "+",
        ArithOp::Sub => "-",
        ArithOp::Mul => "*",
        ArithOp::Div => "/",
        ArithOp::Rem => "%",
    }
}

fn negated(op: CompareOp) -> CompareOp {
    match op {
        CompareOp::Lt => CompareOp::Ge,
        CompareOp::Le => CompareOp::Gt,
        CompareOp::Gt => CompareOp::Le,
        CompareOp::Ge => CompareOp::Lt,
        CompareOp::Eq => CompareOp::Ne,
        CompareOp::Ne => CompareOp::Eq,
    }
}

impl<'a, H: Host, const T: bool> Run<'a, H, T>
where
    H::Packet: Clone,
{
    fn new(p: &'a Program, m: &'a mut Machine<H::Packet>, g: &'a mut [Value<H::Packet>], host: &'a mut H) -> Self {
        Run {
            p,
            m,
            g,
            host,
            base: 0,
            lib: false,
            depth: 0,
            frame: NONE,
            null_from: NullFrom::None,
            returned_at: None,
            ret: Value::Undef,
            wrote: false,
            work: 0,
        }
    }

    fn tick(mut self) -> (bool, u32) {
        let main = self.p.main;
        let span = self.p.fns[main as usize].span;
        let base = self.m.vals.len();
        if let Ok(v) = self.call(main, base, 0, span) {
            let _ = self.finish(v);
        }
        if self.m.error.is_some() {
            self.m.sent.clear();
            self.m.chain.clear();
        }
        (self.wrote, self.work)
    }

    /// What onTick returned, sent: its commands in order, lists flattened, done() dropped.
    fn finish(&mut self, v: Value<H::Packet>) -> R<()> {
        // Fallen off its end: at its closing brace.
        let at = self.returned_at.unwrap_or_else(|| {
            let end = self.p.fns[self.p.main as usize].span.end;
            Span { at: end - 1, end }
        });
        if matches!(v, Value::Undef) {
            return Err(self.fault(at, "onTick returned no action.".into()));
        }
        let mut flat = std::mem::take(&mut self.m.flat);
        let ok = self.flatten(&v, &mut flat);
        if !ok {
            self.m.flat = flat;
            let mut msg = String::from("Not an action: ");
            literal(self.p, &self.m.heap, &*self.host, &mut msg, &v);
            msg.push('.');
            return Err(self.fault(at, msg));
        }
        let busy = flat.iter().filter(|c| cmd_of(&self.m.heap, c).is_some_and(|c| !c.idle)).count();
        if busy > MAX_COMMANDS {
            self.m.flat = flat;
            return Err(self.fault(at, format!("More than {MAX_COMMANDS} commands in one tick.")));
        }
        for (i, c) in flat.iter().enumerate() {
            let rec = cmd_of(&self.m.heap, c).expect("flattened to commands");
            let why = Self::text_of(self.p, &self.m.heap, &mut self.m.out, &rec.why);
            self.m.sent.push(Sent { packet: rec.packet.clone(), cmd: rec.cmd, why, site: rec.site });
            if T {
                let state = if rec.idle { GoalState::Wait } else { GoalState::Run };
                let fun = self.p.cmd_names[rec.cmd as usize];
                self.m.marks.push(Mark { site: rec.site, kind: MarkKind::Step { fun, state, why, source: true } });
            }
            if i == 0 {
                match &rec.stack {
                    Stack::Frame(f) => frames_of(&self.m.heap.frames, *f, &mut self.m.frames),
                    Stack::Kept(s) => self.m.frames.extend_from_slice(s),
                }
                for fr in self.m.frames.drain(..) {
                    let X::Call { f, imported, .. } = self.p.x[fr.call as usize] else {
                        unreachable!("a frame's call")
                    };
                    let s = self.p.xspan[fr.call as usize];
                    let site = Site { at: s.at, end: s.end, lib: fr.lib };
                    self.m.chain.push(Running { fun: self.p.fns[f as usize].name, imported, site });
                }
                let fun = self.p.cmd_names[rec.cmd as usize];
                self.m.chain.push(Running { fun, imported: false, site: rec.site });
            }
        }
        flat.clear();
        self.m.flat = flat;
        Ok(())
    }

    fn flatten(&self, v: &Value<H::Packet>, out: &mut Vec<Value<H::Packet>>) -> bool {
        match v {
            Value::Null => true,
            Value::Cmd(_) | Value::KeptCmd(_) => {
                out.push(v.clone());
                true
            }
            _ => match list_len(v) {
                Some(n) => (0..n).all(|i| self.flatten(&list_item(self.p, &self.m.heap, v, i), out)),
                None => false,
            },
        }
    }

    /// A text value, copied into the result's text.
    fn text_of(p: &Program, heap: &Heap<H::Packet>, out: &mut String, v: &Value<H::Packet>) -> TextSpan {
        let off = out.len();
        out.push_str(str_of(p, heap, v).unwrap_or(""));
        TextSpan { off: off as u32, len: (out.len() - off) as u32 }
    }

    #[cold]
    fn fault(&mut self, at: Span, message: String) -> Stop {
        self.m.error = Some(Error { site: Site { at: at.at, end: at.end, lib: self.lib }, message });
        Stop::Fault
    }

    /// A fault whose message is a host's text.
    #[cold]
    fn fault_text(&mut self, at: Span, text: &Value<H::Packet>) -> Stop {
        let message = str_of(self.p, &self.m.heap, text).unwrap_or("").to_owned();
        self.fault(at, message)
    }

    /// Faults on an argument, from `base` on the value stack, that the realm running cannot use: a def, or for `bot`'s
    /// facts a skill's name, of another realm's alone. A list's items are its arguments too.
    fn usable(&mut self, e: u32, base: usize, bot: bool) -> R<()> {
        for i in base..self.m.vals.len() {
            let a = self.m.vals[i].clone();
            match list_len(&a) {
                Some(n) => {
                    for j in 0..n {
                        let x = list_item(self.p, &self.m.heap, &a, j);
                        self.usable_one(e, &x, bot)?;
                    }
                }
                None => self.usable_one(e, &a, bot)?,
            }
        }
        Ok(())
    }

    #[inline]
    fn usable_one(&mut self, e: u32, x: &Value<H::Packet>, bot: bool) -> R<()> {
        if !matches!(x, Value::Def { .. }) && !(bot && str_of(self.p, &self.m.heap, x).is_some()) {
            return Ok(());
        }
        let m = &mut *self.m;
        if let Some(why) = self.host.lacks(&mut Cx { heap: &mut m.heap, prog: self.p }, x) {
            return Err(self.fault_text(self.xspan(e), &why));
        }
        Ok(())
    }

    #[inline]
    fn xspan(&self, e: u32) -> Span {
        self.p.xspan[e as usize]
    }

    #[inline]
    fn count(&mut self, at: impl FnOnce(&Self) -> Span) -> R<()> {
        self.work += 1;
        if self.work > BUDGET {
            let at = at(self);
            return Err(
                self.fault(at, format!("More than {BUDGET} steps of work in one tick: a loop that never ends?"))
            );
        }
        Ok(())
    }

    #[inline]
    fn mark(&mut self, at: Span, kind: MarkKind) {
        self.m.marks.push(Mark { site: Site { at: at.at, end: at.end, lib: self.lib }, kind });
    }

    #[inline]
    fn num(&mut self, at: Span, v: &Value<H::Packet>) -> R<f64> {
        match v {
            Value::Num(n) => Ok(*n),
            _ => Err(self.fault(at, "Not a number.".into())),
        }
    }

    #[inline]
    fn truthy(&self, v: &Value<H::Packet>) -> bool {
        truthy(self.p, v)
    }

    #[inline]
    fn same(&self, a: &Value<H::Packet>, b: &Value<H::Packet>, zero: bool) -> bool {
        same(self.p, &self.m.heap, a, b, zero)
    }

    fn is_join(&self, e: u32) -> bool {
        matches!(self.p.x[e as usize], X::And(..) | X::Or(..))
    }

    /// Runs a function whose arguments are on the value stack from `base`.
    fn call(&mut self, f: u32, base: usize, nargs: u32, at: Span) -> R<Value<H::Packet>> {
        if self.depth > MAX_CALLS {
            return Err(self.fault(at, "Functions call each other too deep.".into()));
        }
        let func = &self.p.fns[f as usize];
        self.m.vals.truncate(base + nargs.min(func.params) as usize);
        self.m.vals.resize(base + func.slots as usize, Value::Undef);
        let (body, n, library) = (func.body, func.n, func.library);
        let outer = self.base;
        self.base = base;
        let caller = self.lib;
        self.lib = library;
        let s = self.block(body, n)?;
        self.lib = caller;
        self.base = outer;
        self.m.vals.truncate(base);
        if s == Sig::Return {
            return Ok(std::mem::replace(&mut self.ret, Value::Undef));
        }
        self.returned_at = None;
        Ok(Value::Undef)
    }

    fn block(&mut self, start: u32, n: u32) -> R<Sig> {
        for s in start..start + n {
            let r = self.stmt(s)?;
            if r != Sig::Normal {
                return Ok(r);
            }
        }
        Ok(Sig::Normal)
    }

    fn stmt(&mut self, s: u32) -> R<Sig> {
        self.count(|r| r.p.sspan[s as usize])?;
        let span = self.p.sspan[s as usize];
        if T {
            self.mark(span, MarkKind::Ran);
        }
        match self.p.s[s as usize] {
            S::Let { slot, e } => {
                let v = self.expr(e)?;
                self.m.vals[self.base + slot as usize] = v;
                Ok(Sig::Normal)
            }
            S::SetLocal { slot, op, e } => {
                let i = self.base + slot as usize;
                let next = match op {
                    AssignOp::Set => self.expr(e)?,
                    AssignOp::Arith(op) => {
                        let old = self.m.vals[i].clone();
                        let v = self.expr(e)?;
                        self.arith(span, op, &old, &v)?
                    }
                };
                self.m.vals[i] = next;
                Ok(Sig::Normal)
            }
            S::SetGlobal { slot, op, e } => {
                let i = slot as usize;
                let next = match op {
                    AssignOp::Set => self.expr(e)?,
                    AssignOp::Arith(op) => {
                        let old = self.g[i].clone();
                        let v = self.expr(e)?;
                        self.arith(span, op, &old, &v)?
                    }
                };
                if !self.same(&self.g[i], &next, false) {
                    self.g[i] = self.m.heap.keep(&next);
                    self.wrote = true;
                }
                Ok(Sig::Normal)
            }
            S::Expr(e) => {
                self.expr(e)?;
                Ok(Sig::Normal)
            }
            S::If { c, then, nthen, els, nels } => {
                let v = self.expr(c)?;
                let holds = self.truthy(&v);
                if T {
                    let parts = self.is_join(c);
                    self.mark(self.xspan(c), MarkKind::If { holds, parts });
                }
                let r = if holds {
                    self.block(then, nthen)?
                } else if els != NONE {
                    self.block(els, nels)?
                } else {
                    Sig::Normal
                };
                if r == Sig::Return && matches!(self.ret, Value::Null) {
                    let ret = std::mem::replace(&mut self.ret, Value::Undef);
                    self.explain(c, holds)?;
                    self.ret = ret;
                }
                Ok(r)
            }
            S::While { c, body, n } => {
                let mut k = 0;
                let mark = self.m.marks.len();
                if T {
                    self.mark(self.xspan(c), MarkKind::Loop { n: 0 });
                }
                loop {
                    let v = self.expr(c)?;
                    if !self.truthy(&v) {
                        break;
                    }
                    self.count(|r| r.p.sspan[s as usize])?;
                    k += 1;
                    if T {
                        self.m.marks[mark].kind = MarkKind::Loop { n: k };
                    }
                    match self.block(body, n)? {
                        Sig::Break => break,
                        Sig::Return => return Ok(Sig::Return),
                        _ => {}
                    }
                }
                Ok(Sig::Normal)
            }
            S::For { slot, of, body, n } => {
                let list = self.expr(of)?;
                let Some(len) = list_len(&list) else {
                    return Err(self.fault(self.xspan(of), "for…of needs a list.".into()));
                };
                let mark = self.m.marks.len();
                if T {
                    self.mark(self.xspan(of), MarkKind::Loop { n: 0 });
                }
                for i in 0..len {
                    self.count(|r| r.p.sspan[s as usize])?;
                    if T {
                        self.m.marks[mark].kind = MarkKind::Loop { n: i as u32 + 1 };
                    }
                    self.m.vals[self.base + slot as usize] = list_item(self.p, &self.m.heap, &list, i);
                    match self.block(body, n)? {
                        Sig::Break => break,
                        Sig::Return => return Ok(Sig::Return),
                        _ => {}
                    }
                }
                Ok(Sig::Normal)
            }
            S::Switch { e, cases, n } => {
                let v = self.expr(e)?;
                if T {
                    let off = self.m.out.len();
                    literal(self.p, &self.m.heap, &*self.host, &mut self.m.out, &v);
                    let value = TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 };
                    self.mark(self.xspan(e), MarkKind::Case { value });
                }
                let mut at = None;
                for k in 0..n {
                    let c = self.p.cases[(cases + k) as usize];
                    if c.test != NONE {
                        let t = self.expr(c.test)?;
                        if self.same(&t, &v, false) {
                            at = Some(k);
                            break;
                        }
                    }
                }
                if at.is_none() {
                    at = (0..n).find(|&k| self.p.cases[(cases + k) as usize].test == NONE);
                }
                let Some(at) = at else { return Ok(Sig::Normal) };
                for k in at..n {
                    let c = self.p.cases[(cases + k) as usize];
                    match self.block(c.body, c.n)? {
                        Sig::Break => return Ok(Sig::Normal),
                        Sig::Normal => {}
                        r => return Ok(r),
                    }
                }
                Ok(Sig::Normal)
            }
            S::Break => Ok(Sig::Break),
            S::Continue => Ok(Sig::Continue),
            S::Return(e) => {
                self.null_from = NullFrom::None;
                let v = if e != NONE { self.expr(e)? } else { Value::Undef };
                self.returned_at = Some(span);
                // A function that answers yes or no is a condition: what it returned is marked as one.
                if T && e != NONE
                    && let Value::Bool(holds) = v
                    && !self.is_join(e)
                {
                    self.mark(self.xspan(e), MarkKind::Test { holds });
                }
                self.ret = v;
                Ok(Sig::Return)
            }
        }
    }

    /// A condition's value, marked held or not; an `&&` or `||` is marked by its operands instead.
    #[inline]
    fn test(&mut self, c: u32) -> R<Value<H::Packet>> {
        let v = self.expr(c)?;
        if T && !self.is_join(c) {
            let holds = self.truthy(&v);
            self.mark(self.xspan(c), MarkKind::Test { holds });
        }
        Ok(v)
    }

    #[inline]
    fn ran(&mut self, e: u32) {
        if T {
            self.mark(self.xspan(e), MarkKind::Ran);
        }
    }

    /// Evaluates `n` nodes from `start` onto the value stack; returns where they start.
    #[inline]
    fn push_args(&mut self, start: u32, n: u32) -> R<usize> {
        let base = self.m.vals.len();
        for a in start..start + n {
            let v = self.expr(a)?;
            self.m.vals.push(v);
        }
        Ok(base)
    }

    fn expr(&mut self, e: u32) -> R<Value<H::Packet>> {
        self.count(|r| r.xspan(e))?;
        match self.p.x[e as usize] {
            X::Undef => Ok(Value::Undef),
            X::Num(n) => Ok(Value::Num(n)),
            X::Str(s) => Ok(Value::Lit(s)),
            X::Bool(b) => Ok(Value::Bool(b)),
            X::ConstList { start, len, items } => {
                // Each item is a node evaluated, as the lab counts it.
                if self.work + len <= BUDGET {
                    self.work += len;
                } else {
                    for i in items..items + len {
                        self.count(|r| r.xspan(i))?;
                    }
                }
                Ok(Value::ConstList { start, len, serial: self.m.heap.next_serial() })
            }
            X::List { start, len } => {
                let base = self.m.vals.len();
                for it in start..start + len {
                    if let X::Spread(inner) = self.p.x[it as usize] {
                        let v = self.expr(inner)?;
                        let Some(n) = list_len(&v) else {
                            return Err(self.fault(self.xspan(it), "Only a list is spread.".into()));
                        };
                        for j in 0..n {
                            let x = list_item(self.p, &self.m.heap, &v, j);
                            self.m.vals.push(x);
                        }
                    } else {
                        let v = self.expr(it)?;
                        self.m.vals.push(v);
                    }
                }
                let off = self.m.heap.lists.len();
                let n = self.m.vals.len() - base;
                self.m.heap.lists.extend(self.m.vals.drain(base..));
                Ok(Value::List { off: off as u32, len: n as u32, serial: self.m.heap.next_serial() })
            }
            X::Spread(_) => Err(self.fault(self.xspan(e), "Spread is only in a list.".into())),
            X::Tmpl { head, parts, len } => {
                let base = self.m.vals.len();
                for k in parts..parts + len {
                    let v = self.expr(self.p.parts[k as usize].0)?;
                    self.m.vals.push(v);
                }
                let m = &mut *self.m;
                m.scratch.clear();
                m.scratch.push_str(self.p.str(head));
                for k in 0..len {
                    show(self.p, &m.heap, &*self.host, &mut m.scratch, &m.vals[base + k as usize]);
                    m.scratch.push_str(self.p.str(self.p.parts[(parts + k) as usize].1));
                }
                m.vals.truncate(base);
                let off = m.heap.text.len();
                m.heap.text.push_str(&m.scratch);
                Ok(m.heap.text_from(off))
            }
            X::Local { slot, .. } => Ok(self.m.vals[self.base + slot as usize].clone()),
            X::Global(g) => Ok(self.g[g as usize].clone()),
            X::Not(a) => {
                let v = self.expr(a)?;
                Ok(Value::Bool(!self.truthy(&v)))
            }
            X::Neg(a) => {
                let v = self.expr(a)?;
                Ok(Value::Num(-self.num(self.xspan(e), &v)?))
            }
            X::Pos(a) => {
                let v = self.expr(a)?;
                Ok(Value::Num(self.num(self.xspan(e), &v)?))
            }
            X::And(l, r) | X::Or(l, r) => {
                let or = matches!(self.p.x[e as usize], X::Or(..));
                let lv = self.test(l)?;
                if self.truthy(&lv) == or {
                    return Ok(lv);
                }
                self.ran(r);
                self.test(r)
            }
            X::Nullish(l, r) => {
                let lv = self.expr(l)?;
                if !matches!(lv, Value::Null | Value::Undef) {
                    return Ok(lv);
                }
                self.ran(r);
                self.expr(r)
            }
            X::Cmp { op, side, l, r } => {
                let tested = match side {
                    Side::Left => self.fact_test(l, op, r)?,
                    Side::Right => self.fact_test(r, op.flip(), l)?,
                    Side::None => None,
                };
                if let Some(b) = tested {
                    return Ok(Value::Bool(b));
                }
                let lv = self.expr(l)?;
                let rv = self.expr(r)?;
                // `==` and `===` are one operator here: the one pair they part on is refused.
                if matches!((&lv, &rv), (Value::Null, Value::Undef) | (Value::Undef, Value::Null))
                    && matches!(op, CompareOp::Eq | CompareOp::Ne)
                {
                    return Err(self.fault(self.xspan(e), "An action is never undefined: test it with ??.".into()));
                }
                match op {
                    CompareOp::Eq => Ok(Value::Bool(self.same(&lv, &rv, false))),
                    CompareOp::Ne => Ok(Value::Bool(!self.same(&lv, &rv, false))),
                    _ => self.compare(self.xspan(e), op, &lv, &rv).map(Value::Bool),
                }
            }
            X::Arith { op, l, r } => {
                let lv = self.expr(l)?;
                let rv = self.expr(r)?;
                self.arith(self.xspan(e), op, &lv, &rv)
            }
            X::Cond { c, t, f } => {
                let cv = self.test(c)?;
                let holds = self.truthy(&cv);
                let branch = if holds { t } else { f };
                self.ran(branch);
                let v = self.expr(branch)?;
                if matches!(v, Value::Null) {
                    self.explain(c, holds)?;
                }
                Ok(v)
            }
            X::Call { f, args, n, .. } => self.call_fn(e, f, args, n),
            X::Cmd { cmd, args, n } => self.command(e, cmd, args, n),
            X::Done { warning: false, msg: NONE } => {
                self.null_from = NullFrom::Done;
                Ok(Value::Null)
            }
            X::Done { warning, msg } => self.done(e, warning, msg),
            X::Bot { name, args, n, has } => {
                let base = self.push_args(args, n)?;
                if has {
                    self.usable(e, base, true)?;
                }
                let m = &mut *self.m;
                let a = if has { Some(&m.vals[base..]) } else { None };
                let v = self.host.bot(&mut Cx { heap: &mut m.heap, prog: self.p }, name, a);
                m.vals.truncate(base);
                Ok(v)
            }
            X::Member { e: on, name, args, n, has, opt } => self.member(e, on, name, args, n, has, opt),
            X::Chain(x) => {
                let base = self.m.vals.len();
                match self.expr(x) {
                    Err(Stop::Short) => {
                        self.m.vals.truncate(base);
                        Ok(Value::Undef)
                    }
                    r => r,
                }
            }
            X::Def { kind, id, .. } => Ok(Value::Def { kind, id }),
            X::DefOf { kind, by_name, e: x } => {
                let key = self.expr(x)?;
                let m = &mut *self.m;
                match self.host.lookup(&mut Cx { heap: &mut m.heap, prog: self.p }, kind, by_name, &key) {
                    Ok(d) => Ok(d),
                    Err(why) => Err(self.fault_text(self.xspan(e), &why)),
                }
            }
            X::Math { f: MathFn::List, args, .. } => {
                let v = self.expr(args)?;
                if list_len(&v).is_some() {
                    return Ok(v);
                }
                let off = self.m.heap.lists.len();
                self.m.heap.lists.push(v);
                Ok(Value::List { off: off as u32, len: 1, serial: self.m.heap.next_serial() })
            }
            X::Math { f, args, n } => {
                let base = self.m.vals.len();
                for a in args..args + n {
                    let v = self.expr(a)?;
                    let x = self.num(self.xspan(e), &v)?;
                    self.m.vals.push(Value::Num(x));
                }
                let xs = self.m.vals[base..].iter().map(|v| if let Value::Num(x) = v { *x } else { f64::NAN });
                let first =
                    self.m.vals.get(base).map_or(f64::NAN, |v| if let Value::Num(x) = v { *x } else { f64::NAN });
                let r = match f {
                    MathFn::Min => min_max(xs, false),
                    MathFn::Max => min_max(xs, true),
                    MathFn::Abs => first.abs(),
                    MathFn::Floor => first.floor(),
                    MathFn::Ceil => first.ceil(),
                    MathFn::Round => js_round(first),
                    MathFn::Sqrt => first.sqrt(),
                    MathFn::List => unreachable!("list is no number's"),
                };
                self.m.vals.truncate(base);
                Ok(Value::Num(r))
            }
            X::Index { e: on, i } => {
                let lv = self.expr(on)?;
                let iv = self.expr(i)?;
                let i = self.num(self.xspan(i), &iv)?;
                let Some(len) = list_len(&lv) else {
                    return Err(self.fault(self.xspan(e), "Only a list is indexed.".into()));
                };
                Ok(if i.fract() == 0.0 && i >= 0.0 && i < len as f64 {
                    list_item(self.p, &self.m.heap, &lv, i as usize)
                } else {
                    Value::Undef
                })
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn member(&mut self, e: u32, on: u32, name: Name, args: u32, n: u32, has: bool, opt: bool) -> R<Value<H::Packet>> {
        let ov = self.expr(on)?;
        if opt && matches!(ov, Value::Undef) {
            return Err(Stop::Short);
        }
        let base = self.push_args(args, n)?;
        if has {
            self.usable(e, base, false)?;
        }
        let arg0 = if has { self.m.vals.get(base).cloned().unwrap_or(Value::Undef) } else { Value::Undef };
        let r = if let Some(len) = list_len(&ov) {
            match name {
                Name::Length => Value::Num(len as f64),
                Name::Includes if has => {
                    Value::Bool((0..len).any(|i| self.same(&list_item(self.p, &self.m.heap, &ov, i), &arg0, true)))
                }
                Name::IndexOf if has => Value::Num(
                    (0..len)
                        .position(|i| self.same(&list_item(self.p, &self.m.heap, &ov, i), &arg0, false))
                        .map_or(-1.0, |i| i as f64),
                ),
                Name::At if has => {
                    let x = self.num(self.xspan(e), &arg0)?;
                    let rel = if x.is_nan() { 0.0 } else { x.trunc() };
                    let k = if rel >= 0.0 { rel } else { len as f64 + rel };
                    if k >= 0.0 && k < len as f64 {
                        list_item(self.p, &self.m.heap, &ov, k as usize)
                    } else {
                        Value::Undef
                    }
                }
                _ => return Err(self.fault(self.xspan(e), format!("A list has no {}.", name.as_str()))),
            }
        } else if let Some(s) = str_of(self.p, &self.m.heap, &ov) {
            let t = if has { str_of(self.p, &self.m.heap, &arg0).unwrap_or("") } else { "" };
            match name {
                Name::Length => Value::Num(utf16_len(s) as f64),
                Name::Includes => Value::Bool(s.contains(t)),
                Name::IndexOf => Value::Num(utf16_index_of(s, t)),
                _ => return Err(self.fault(self.xspan(e), format!("A string has no {}.", name.as_str()))),
            }
        } else if let Value::Handle { kind, id, .. } = ov {
            let m = &mut *self.m;
            let a = if has { Some(&m.vals[base..]) } else { None };
            self.host.member(&mut Cx { heap: &mut m.heap, prog: self.p }, kind, id, name, a)
        } else if matches!(ov, Value::Undef) {
            let message = format!("undefined has no {}: test for undefined first.", name.as_str());
            return Err(self.fault(self.xspan(e), message));
        } else if let Value::Def { kind, id } = ov {
            if has {
                return Err(self.fault(self.xspan(e), format!("A def has no {}.", name.as_str())));
            }
            let m = &mut *self.m;
            self.host.def(&mut Cx { heap: &mut m.heap, prog: self.p }, kind, id, name)
        } else {
            return Err(self.fault(self.xspan(e), format!("Not something with a {}.", name.as_str())));
        };
        self.m.vals.truncate(base);
        Ok(r)
    }

    /// `fact op x`, with x a number, as the host's test; None when `fact` is not a fact the host tests.
    fn fact_test(&mut self, fact: u32, op: CompareOp, other: u32) -> R<Option<bool>> {
        let (name, args, n, on) = match self.p.x[fact as usize] {
            X::Bot { name, args, n, .. } => (name, args, n, NONE),
            X::Member { e, name, args, n, .. } => (name, args, n, e),
            _ => return Ok(None),
        };
        let mut handle = None;
        if on != NONE {
            match self.expr(on)? {
                Value::Null => {}
                Value::Handle { kind, id, .. } => handle = Some((kind, id)),
                _ => return Ok(None),
            }
        }
        let base = self.push_args(args, n)?;
        self.usable(fact, base, on == NONE)?;
        let rhs = self.expr(other)?;
        let Value::Num(rhs) = rhs else {
            self.m.vals.truncate(base);
            return Ok(None);
        };
        self.count(|r| r.xspan(fact))?;
        let m = &mut *self.m;
        let r = self.host.compare(&mut Cx { heap: &mut m.heap, prog: self.p }, handle, name, &m.vals[base..], op, rhs);
        m.vals.truncate(base);
        Ok(r)
    }

    fn compare(&mut self, at: Span, op: CompareOp, l: &Value<H::Packet>, r: &Value<H::Packet>) -> R<bool> {
        if let (Some(a), Some(b)) = (str_of(self.p, &self.m.heap, l), str_of(self.p, &self.m.heap, r)) {
            let o = utf16_cmp(a, b);
            return Ok(match op {
                CompareOp::Lt => o.is_lt(),
                CompareOp::Le => o.is_le(),
                CompareOp::Gt => o.is_gt(),
                _ => o.is_ge(),
            });
        }
        let a = self.num(at, l)?;
        let b = self.num(at, r)?;
        Ok(op.test(a, b))
    }

    fn arith(&mut self, at: Span, op: ArithOp, l: &Value<H::Packet>, r: &Value<H::Packet>) -> R<Value<H::Packet>> {
        if op == ArithOp::Add
            && (str_of(self.p, &self.m.heap, l).is_some() || str_of(self.p, &self.m.heap, r).is_some())
        {
            let m = &mut *self.m;
            m.scratch.clear();
            show(self.p, &m.heap, &*self.host, &mut m.scratch, l);
            show(self.p, &m.heap, &*self.host, &mut m.scratch, r);
            let off = m.heap.text.len();
            m.heap.text.push_str(&m.scratch);
            return Ok(m.heap.text_from(off));
        }
        let a = self.num(at, l)?;
        let b = self.num(at, r)?;
        Ok(Value::Num(match op {
            ArithOp::Add => a + b,
            ArithOp::Sub => a - b,
            ArithOp::Mul => a * b,
            ArithOp::Div => a / b,
            ArithOp::Rem => a % b,
        }))
    }

    /// The function the code running is in.
    fn running(&self) -> u32 {
        if self.frame == NONE {
            return self.p.main_name;
        }
        let call = self.m.heap.frames[self.frame as usize].call;
        let X::Call { f, .. } = self.p.x[call as usize] else { unreachable!("a frame's call") };
        self.p.fns[f as usize].name
    }

    /// A call of the script's or the library's: one that acts is marked with what it returned.
    fn call_fn(&mut self, e: u32, f: u32, args: u32, n: u32) -> R<Value<H::Packet>> {
        let base = self.push_args(args, n)?;
        let lib = self.lib;
        let parent = self.frame;
        self.m.heap.frames.push(Frame { call: e, lib, parent });
        self.frame = (self.m.heap.frames.len() - 1) as u32;
        self.depth += 1;
        let v = self.call(f, base, n, self.xspan(e))?;
        self.depth -= 1;
        self.frame = parent;
        let func = &self.p.fns[f as usize];
        if !func.acts {
            return Ok(v);
        }
        let fun = func.name;
        if matches!(v, Value::Null) {
            if T {
                let (state, why) = match self.null_from {
                    NullFrom::Note(ni) => {
                        let note = self.m.notes[ni as usize];
                        let MarkKind::Step { why, .. } = self.m.marks[note.mark as usize].kind else {
                            unreachable!("a note's mark")
                        };
                        (if note.warning { GoalState::Warn } else { GoalState::Met }, why)
                    }
                    _ => (GoalState::Met, TextSpan::default()),
                };
                let s = self.xspan(e);
                let site = Site { at: s.at, end: s.end, lib };
                self.m.marks.push(Mark { site, kind: MarkKind::Step { fun, state, why, source: false } });
            }
        } else {
            if T {
                let (mut count, mut idle, mut first) = (0, true, None);
                self.collect(&v, &mut count, &mut idle, &mut first);
                let state = if count > 0 && idle { GoalState::Wait } else { GoalState::Run };
                let why = match first {
                    Some(w) => Self::text_of(self.p, &self.m.heap, &mut self.m.out, &w),
                    None => TextSpan::default(),
                };
                let s = self.xspan(e);
                let site = Site { at: s.at, end: s.end, lib };
                self.m.marks.push(Mark { site, kind: MarkKind::Step { fun, state, why, source: false } });
            }
            self.null_from = NullFrom::None;
        }
        Ok(v)
    }

    /// The commands in a value, as `flatten` finds them, without judging the rest.
    fn collect(&self, v: &Value<H::Packet>, count: &mut u32, idle: &mut bool, first: &mut Option<Value<H::Packet>>) {
        if let Some(c) = cmd_of(&self.m.heap, v) {
            *count += 1;
            *idle &= c.idle;
            if first.is_none() {
                *first = Some(c.why.clone());
            }
        } else if let Some(n) = list_len(v) {
            for i in 0..n {
                self.collect(&list_item(self.p, &self.m.heap, v, i), count, idle, first);
            }
        }
    }

    /// A command: its packet, made now and sent if the tick returns it; null, a warning, when its target is not there.
    fn command(&mut self, e: u32, cmd: Command, args: u32, n: u32) -> R<Value<H::Packet>> {
        let base = self.push_args(args, n)?;
        self.usable(e, base, false)?;
        let s = self.xspan(e);
        let site = Site { at: s.at, end: s.end, lib: self.lib };
        let m = &mut *self.m;
        let made = self.host.command(&mut Cx { heap: &mut m.heap, prog: self.p }, cmd, &m.vals[base..]);
        m.vals.truncate(base);
        match made {
            Made::Fault(why) => Err(self.fault_text(s, &why)),
            Made::Warn(text) => {
                let mut note = Note { mark: NONE, warning: true, text: None, cond: None, depth: NONE };
                if T {
                    let why = Self::text_of(self.p, &self.m.heap, &mut self.m.out, &text);
                    note.mark = self.m.marks.len() as u32;
                    note.text = Some(why);
                    let fun = self.p.cmd_names[cmd as usize];
                    self.m
                        .marks
                        .push(Mark { site, kind: MarkKind::Step { fun, state: GoalState::Warn, why, source: true } });
                }
                self.m.notes.push(note);
                self.null_from = NullFrom::Note((self.m.notes.len() - 1) as u32);
                Ok(Value::Null)
            }
            Made::Packet { packet, why, idle } => {
                let heap = &mut self.m.heap;
                let serial = heap.next_serial();
                heap.cmds.push(CmdRec { serial, cmd, idle, packet, why, site, stack: Stack::Frame(self.frame) });
                Ok(Value::Cmd((heap.cmds.len() - 1) as u32))
            }
        }
    }

    /// A done with a note or a warning: marked met with its note, or warn with its why, where it is.
    fn done(&mut self, e: u32, warning: bool, msg: u32) -> R<Value<H::Packet>> {
        let mut text = None;
        if msg != NONE {
            let v = self.expr(msg)?;
            if T {
                let off = self.m.out.len();
                show(self.p, &self.m.heap, &*self.host, &mut self.m.out, &v);
                text = Some(TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 });
            }
        }
        let mut note = Note { mark: NONE, warning, text, cond: None, depth: self.depth };
        if T {
            let (state, why) = if warning {
                (GoalState::Warn, self.warning_text(&note))
            } else {
                (GoalState::Met, text.unwrap_or_default())
            };
            note.mark = self.m.marks.len() as u32;
            let fun = self.running();
            self.mark(self.xspan(e), MarkKind::Step { fun, state, why, source: true });
        }
        self.m.notes.push(note);
        self.null_from = NullFrom::Note((self.m.notes.len() - 1) as u32);
        Ok(Value::Null)
    }

    /// A warning's why: its text, then the condition that led to it; either alone; "no reason given" with neither.
    fn warning_text(&mut self, n: &Note) -> TextSpan {
        let out = &mut self.m.out;
        match (n.text, n.cond) {
            (Some(t), Some(c)) => {
                let off = out.len();
                let (t, c) = ((t.off as usize, (t.off + t.len) as usize), (c.off as usize, (c.off + c.len) as usize));
                // SAFETY: both are spans of text written to `out` before, whole characters.
                unsafe {
                    let v = out.as_mut_vec();
                    v.extend_from_within(t.0..t.1);
                    v.extend_from_slice(b" (");
                    v.extend_from_within(c.0..c.1);
                    v.push(b')');
                }
                TextSpan { off: off as u32, len: (out.len() - off) as u32 }
            }
            (Some(t), None) | (None, Some(t)) => t,
            (None, None) => {
                let off = out.len();
                out.push_str("no reason given");
                TextSpan { off: off as u32, len: (out.len() - off) as u32 }
            }
        }
    }

    /// A warning just returned through a condition of its own function: the condition, as it read, is its why.
    fn explain(&mut self, c: u32, holds: bool) -> R<()> {
        let NullFrom::Note(ni) = self.null_from else { return Ok(()) };
        let n = self.m.notes[ni as usize];
        if !n.warning || n.cond.is_some() || n.depth != self.depth {
            return Ok(());
        }
        let text = if holds { self.et(c, true)? } else { self.et_not(c, true)? };
        let mut cond = TextSpan::default();
        if T {
            let off = self.m.out.len();
            text::cap_into(&mut self.m.out, &text);
            cond = TextSpan { off: off as u32, len: (self.m.out.len() - off) as u32 };
        }
        self.m.notes[ni as usize].cond = Some(cond);
        if T {
            let note = self.m.notes[ni as usize];
            let why = self.warning_text(&note);
            if let MarkKind::Step { why: w, .. } = &mut self.m.marks[note.mark as usize].kind {
                *w = why;
            }
        }
        Ok(())
    }

    // A condition in words (view.ts's exprText), its variables as their values when `vals`: a thing the script holds
    // reads as its name, a fact of one as the fact's value. Reading those evaluates, so it is done with or without
    // the trace; the words are made only with it.

    fn et_list(&mut self, start: u32, n: u32, vals: bool, sep: &str) -> R<String> {
        let mut out = String::new();
        for (k, a) in (start..start + n).enumerate() {
            let t = self.et(a, vals)?;
            if T {
                if k > 0 {
                    out.push_str(sep);
                }
                out.push_str(&t);
            }
        }
        Ok(out)
    }

    fn et(&mut self, e: u32, vals: bool) -> R<String> {
        if !T && !vals {
            return Ok(String::new());
        }
        let p = self.p;
        Ok(match p.x[e as usize] {
            X::Undef => {
                if T {
                    "undefined".to_owned()
                } else {
                    String::new()
                }
            }
            X::Num(n) => {
                let mut s = String::new();
                if T {
                    js_num(&mut s, n);
                }
                s
            }
            X::Str(s) => {
                if T {
                    p.str(s).to_owned()
                } else {
                    String::new()
                }
            }
            X::Bool(b) => {
                if T {
                    (if b { "yes" } else { "no" }).to_owned()
                } else {
                    String::new()
                }
            }
            X::ConstList { items: start, len, .. } | X::List { start, len } => self.et_list(start, len, vals, ", ")?,
            X::Spread(x) => self.et(x, vals)?,
            X::Local { name, .. } => match self.values(e, vals)? {
                Some(s) => s,
                None => {
                    if T {
                        words(p.str(name)).to_lowercase()
                    } else {
                        String::new()
                    }
                }
            },
            X::Global(g) => match self.values(e, vals)? {
                Some(s) => s,
                None => {
                    if T {
                        words(p.str(p.globals[g as usize].name)).to_lowercase()
                    } else {
                        String::new()
                    }
                }
            },
            X::Not(x) => self.et_not(x, vals)?,
            X::Neg(x) => {
                let t = self.et(x, vals)?;
                if T { format!("−{t}") } else { t }
            }
            X::Pos(x) => self.et(x, vals)?,
            X::And(l, r) => self.et_bin(e, "&&", l, r, vals)?,
            X::Or(l, r) => self.et_bin(e, "||", l, r, vals)?,
            X::Nullish(l, r) => self.et_bin(e, "??", l, r, vals)?,
            X::Cmp { op, l, r, .. } => self.et_bin(e, op.as_str(), l, r, vals)?,
            X::Arith { op, l, r } => self.et_bin(e, arith_str(op), l, r, vals)?,
            X::Bot { name, args, n, has } => self.bot_text(name, args, if has { n } else { 0 }, vals, false)?,
            X::Chain(x) | X::DefOf { e: x, .. } => self.et(x, vals)?,
            X::Def { text, .. } => {
                if T {
                    p.str(text).to_owned()
                } else {
                    String::new()
                }
            }
            X::Member { e: on, name, has, .. } => {
                // A thing's def reads as the thing: `tree.def.level` is "tree's level".
                if name == Name::Def && !has {
                    return self.et(on, vals);
                }
                if let Some(v) = self.values(e, vals)? {
                    return Ok(v);
                }
                let t = self.et(on, vals)?;
                if !T {
                    String::new()
                } else if name == Name::Distance {
                    format!("distance to {t}")
                } else {
                    format!("{t}'s {}", words(name.as_str()).to_lowercase())
                }
            }
            X::Call { f, args, n, .. } => {
                let a = self.et_list(args, n, vals, ", ")?;
                if T { spaced(words(p.str(p.fns[f as usize].name)).to_lowercase(), &a) } else { a }
            }
            X::Math { f, args, n } => {
                let a = self.et_list(args, n, vals, ", ")?;
                if T { format!("{}({a})", f.as_str()) } else { a }
            }
            X::Cmd { cmd, args, n } => self.step_text(cmd, args, n)?,
            X::Done { warning, .. } => {
                if T {
                    (if warning { "warning" } else { "done" }).to_owned()
                } else {
                    String::new()
                }
            }
            X::Tmpl { head, parts, len } => {
                let mut out = String::new();
                if T {
                    out.push_str(p.str(head));
                }
                for k in parts..parts + len {
                    let (x, text) = p.parts[k as usize];
                    let t = self.et(x, vals)?;
                    if T {
                        out.push_str(&t);
                        out.push_str(p.str(text));
                    }
                }
                out
            }
            X::Cond { c, t, f } => {
                let a = self.et(t, vals)?;
                let b = self.et(c, vals)?;
                let d = self.et(f, vals)?;
                if T { format!("{a} if {b}, else {d}") } else { String::new() }
            }
            X::Index { e: on, i } => {
                let a = self.et(on, vals)?;
                let b = self.et(i, vals)?;
                if T { format!("{a}[{b}]") } else { String::new() }
            }
        })
    }

    /// `!x` in words: "not wearing", "no tree", `!(a > b)` as `a ≤ b`.
    fn et_not(&mut self, x: u32, vals: bool) -> R<String> {
        match self.p.x[x as usize] {
            X::Bot { name, args, n, has } => self.bot_text(name, args, if has { n } else { 0 }, vals, true),
            // A variable of nothing found, or not there yet: `!tree` is "no tree".
            X::Local { .. } | X::Global(_) if self.values(x, vals)?.is_none() => {
                let t = self.et(x, false)?;
                Ok(if T { format!("no {t}") } else { t })
            }
            X::Cmp { op, l, r, .. } => self.et_bin(x, negated(op).as_str(), l, r, vals),
            _ => {
                let t = self.et(x, vals)?;
                Ok(if T { format!("not {t}") } else { t })
            }
        }
    }

    fn et_bin(&mut self, e: u32, op: &str, l: u32, r: u32, vals: bool) -> R<String> {
        if let Some(t) = self.none_text(e, op, l, r, vals)? {
            return Ok(t);
        }
        if let Some(t) = self.undef_text(op, l, r, vals)? {
            return Ok(t);
        }
        let a = self.et(l, vals)?;
        let b = self.et(r, vals)?;
        Ok(if T { format!("{a} {} {b}", op_text(op)) } else { String::new() })
    }

    /// `x == undefined` as "no x", by its name; `x != undefined` as "x there"; None for any other comparison.
    fn undef_text(&mut self, op: &str, l: u32, r: u32, vals: bool) -> R<Option<String>> {
        if op != "==" && op != "!=" {
            return Ok(None);
        }
        let other = match (self.p.x[l as usize], self.p.x[r as usize]) {
            (_, X::Undef) => l,
            (X::Undef, _) => r,
            _ => return Ok(None),
        };
        Ok(Some(if op == "==" {
            let t = self.et(other, false)?;
            if T { format!("no {t}") } else { String::new() }
        } else {
            let t = self.et(other, vals)?;
            if T { format!("{t} there") } else { String::new() }
        }))
    }

    /// `count == 0` as "no $ carried", `count > 0` and `count != 0` as "carrying $"; None for any other comparison.
    fn none_text(&mut self, _e: u32, op: &str, l: u32, r: u32, vals: bool) -> R<Option<String>> {
        let X::Bot { name, args, n, has } = self.p.x[l as usize] else { return Ok(None) };
        let some = match name {
            Name::Banked => ["$ in the bank", "no $ in the bank"],
            Name::Count => ["carrying $", "no $ carried"],
            Name::ShopStock => ["the shop has $", "the shop has no $"],
            _ => return Ok(None),
        };
        if !matches!(self.p.x[r as usize], X::Num(z) if z == 0.0) {
            return Ok(None);
        }
        let a = self.et(if has && n > 0 { args } else { r }, vals)?;
        Ok(match op {
            "==" => Some(if T { text::replace_dollar(some[1], &a) } else { String::new() }),
            "!=" | ">" => Some(if T { text::replace_dollar(some[0], &a) } else { String::new() }),
            _ => None,
        })
    }

    fn bot_text(&mut self, name: Name, args: u32, n: u32, vals: bool, not: bool) -> R<String> {
        if !T {
            for x in args..args + n {
                self.et(x, vals)?;
            }
            return Ok(String::new());
        }
        let mut a = Vec::with_capacity(n as usize);
        for x in args..args + n {
            a.push(self.et(x, vals)?);
        }
        if name == Name::Wearing {
            let says = if not { "not wearing $" } else { "wearing $" };
            return Ok(text::replace_dollar(says, a.first().map_or("", |s| s.as_str())));
        }
        let no = if not { "not " } else { "" };
        let s = name.as_str();
        if let Some(rest) = s.strip_prefix("nearest") {
            let what = if a.is_empty() { words(rest).to_lowercase() } else { a.join(", ") };
            return Ok(spaced(format!("{no}nearest"), &what));
        }
        if name == Name::Count {
            let first = a.first().map_or("undefined", |s| s.as_str());
            let more = a.get(1).map_or("", |s| s.as_str());
            return Ok(spaced(spaced(format!("{no}how many"), first), more));
        }
        let t = spaced(format!("{no}{}", words(s).to_lowercase()), &a.join(", "));
        Ok(text::replace_word(&text::replace_word(&t, "hp", "HP"), "in wilderness", "in the wilderness"))
    }

    /// A command in words, its arguments as their code reads (view.ts's stepText).
    fn step_text(&mut self, cmd: Command, args: u32, n: u32) -> R<String> {
        if !T {
            return Ok(String::new());
        }
        let name = words(cmd.as_str());
        if cmd == Command::Stop {
            return Ok(format!("Stop: {}", self.et_list(args, n, false, ", ")?));
        }
        let mut parts = Vec::new();
        for a in args..args + n {
            let t = match self.p.x[a as usize] {
                X::Bool(b) => (if b { "yes" } else { "" }).to_owned(),
                _ => self.et(a, false)?,
            };
            if !t.is_empty() {
                parts.push(t);
            }
        }
        Ok(text::cap(text::js_trim(&format!("{name} {}", parts.join(", ")))))
    }

    /// What a variable, or a fact of one, reads as in words: its value; a thing as its name. None for anything else,
    /// and for a thing without a name.
    fn values(&mut self, e: u32, vals: bool) -> R<Option<String>> {
        if !vals {
            return Ok(None);
        }
        let v = match self.p.x[e as usize] {
            X::Local { slot, .. } => self.m.vals[self.base + slot as usize].clone(),
            X::Global(g) => self.g[g as usize].clone(),
            X::Member { e: on, .. } if matches!(self.p.x[on as usize], X::Local { .. } | X::Global(_)) => {
                match self.expr(e) {
                    Err(Stop::Short) => Value::Undef,
                    r => r?,
                }
            }
            _ => return Ok(None),
        };
        // A def reads as its name; a list of defs as their names, "a, b or c".
        if let Value::Def { kind, id } = v {
            let name = self.def_name(kind, id);
            return Ok(Some(name));
        }
        if let Some(n) = list_len(&v)
            && n > 0
            && (0..n).all(|i| matches!(list_item(self.p, &self.m.heap, &v, i), Value::Def { .. }))
        {
            let mut names = Vec::with_capacity(n);
            for i in 0..n {
                let Value::Def { kind, id } = list_item(self.p, &self.m.heap, &v, i) else { unreachable!("a def") };
                names.push(self.def_name(kind, id));
            }
            if !T {
                return Ok(Some(String::new()));
            }
            return Ok(Some(match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
                _ => names.pop().unwrap_or_default(),
            }));
        }
        let Value::Handle { kind, id, .. } = v else {
            if matches!(v, Value::Undef) {
                return Ok(None);
            }
            return Ok(Some(if T { value_text(self.p, &self.m.heap, &*self.host, &v) } else { String::new() }));
        };
        let m = &mut *self.m;
        let name = if self.host.kind_name(kind) == "player" {
            self.host.member(&mut Cx { heap: &mut m.heap, prog: self.p }, kind, id, Name::Name, None)
        } else {
            match self.host.member(&mut Cx { heap: &mut m.heap, prog: self.p }, kind, id, Name::Def, None) {
                Value::Def { kind, id } => {
                    let s = self.def_name(kind, id);
                    return Ok(if s.is_empty() { None } else { Some(s) });
                }
                _ => return Ok(None),
            }
        };
        Ok(match str_of(self.p, &m.heap, &name) {
            Some(s) if !s.is_empty() => Some(if T { s.to_owned() } else { String::new() }),
            _ => None,
        })
    }

    /// A def's name, as the host gives it: whether it is empty decides what else the words ask, trace or not.
    fn def_name(&mut self, kind: u8, id: i32) -> String {
        let m = &mut *self.m;
        let name = self.host.def(&mut Cx { heap: &mut m.heap, prog: self.p }, kind, id, Name::Name);
        let mut out = String::new();
        show(self.p, &m.heap, &*self.host, &mut out, &name);
        out
    }
}

impl<P> Machine<P> {
    /// Values as the last tick left them: its own, or a bot's state.
    pub fn vals<'a>(&'a self, prog: &'a Program) -> crate::value::Vals<'a, P> {
        crate::value::Vals { heap: &self.heap, prog }
    }

    /// The bytes the machine's scratch holds now: one machine serves every bot of a thread.
    pub fn bytes(&self) -> usize {
        use std::mem::size_of;
        size_of::<Self>()
            + self.heap.text.capacity()
            + self.heap.lists.capacity() * size_of::<Value<P>>()
            + self.heap.cmds.capacity() * size_of::<CmdRec<P>>()
            + self.heap.frames.capacity() * size_of::<Frame>()
            + self.vals.capacity() * size_of::<Value<P>>()
            + self.marks.capacity() * size_of::<Mark>()
            + self.out.capacity()
            + self.scratch.capacity()
            + self.notes.capacity() * size_of::<Note>()
            + self.sent.capacity() * size_of::<Sent<P>>()
            + self.chain.capacity() * size_of::<Running>()
    }
}
