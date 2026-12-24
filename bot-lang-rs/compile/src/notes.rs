//! The templates a note keeps (`bot.setStatus`, `bot.log`): a template literal the compiler sees reach one is never made
//! text. It reaches one given in place, as a line of a status's array literal, or through a local of the same function
//! that is only ever read there and never assigned again: `const s = \`Killed ${n}\`; bot.setStatus(s);`. Such a local
//! is no variable at run time: its values are kept where it is declared, each in a local of its own (`Expr::Hole`, a
//! list or an object written as text then, as the template would), and each note reading it is given the template
//! itself, of those locals. Anything else is a template as any, made text where it is evaluated.
//!
//! Each template a note keeps gets its index in the program's table (`Compiled::templates`): its fixed parts, which a
//! page puts the values between.

use std::collections::HashMap;

use crate::ir::{Expr, Fn, Global, Node, Prop, Stmt, Target, Text};

/// Whether `e` is a note: `bot.setStatus(…)` or `bot.log(…)`.
fn is_note(e: &Expr) -> bool {
    matches!(e, Expr::Bot { name, args: Some(_) } if name == "setStatus" || name == "log")
}

/// Every child expression of `e`, in order.
fn children(e: &mut Expr, f: &mut impl FnMut(&mut Node<Expr>)) {
    match e {
        Expr::Lit(_) | Expr::Undef | Expr::Local { .. } | Expr::Global { .. } | Expr::Def { .. } => {}
        Expr::List(xs) | Expr::Call { args: xs, .. } | Expr::Cmd { args: xs, .. } | Expr::Math { args: xs, .. } => {
            xs.iter_mut().for_each(f)
        }
        Expr::Spread(x) | Expr::Chain(x) | Expr::Un { e: x, .. } | Expr::DefOf { e: x, .. } | Expr::Hole(x) => f(x),
        Expr::Known { e, v, .. } => {
            f(e);
            f(v);
        }
        Expr::Tmpl { parts, .. } => parts.iter_mut().for_each(|(x, _)| f(x)),
        Expr::Bin { l, r, .. } | Expr::Index { e: l, i: r, .. } => {
            f(l);
            f(r);
        }
        Expr::Cond { c, t, f: g } => {
            f(c);
            f(t);
            f(g);
        }
        Expr::Done { msg, .. } => {
            if let Some(m) = msg {
                f(m);
            }
        }
        Expr::Bot { args, .. } | Expr::Member { args, .. } if args.is_none() => {
            if let Expr::Member { e, .. } = e {
                f(e);
            }
        }
        Expr::Bot { args: Some(xs), .. } => xs.iter_mut().for_each(f),
        Expr::Member { e, args, .. } => {
            f(e);
            if let Some(xs) = args {
                xs.iter_mut().for_each(f);
            }
        }
        Expr::Bot { .. } => {}
        Expr::Obj(props) => {
            for p in props {
                match p {
                    Prop::Named(_, v) | Prop::Spread(v) => f(v),
                    Prop::Computed(k, v) => {
                        f(k);
                        f(v);
                    }
                }
            }
        }
    }
}

/// Every expression of statement `s` (not of its nested statements), and its nested blocks.
fn stmt_parts<C: ?Sized>(
    s: &mut Stmt,
    cx: &mut C,
    e: fn(&mut Node<Expr>, &mut C),
    b: fn(&mut Vec<Node<Stmt>>, &mut C),
) {
    match s {
        Stmt::Let { init, .. } => e(init, cx),
        Stmt::Set { target, e: v, .. } => {
            match target {
                Target::Index { e: on, i } => {
                    e(on, cx);
                    e(i, cx);
                }
                Target::Field { e: on, .. } => e(on, cx),
                Target::Local { .. } | Target::Global { .. } => {}
            }
            e(v, cx);
        }
        Stmt::Expr { e: x } | Stmt::Return { e: x } => e(x, cx),
        Stmt::If { c, then, otherwise } => {
            e(c, cx);
            b(then, cx);
            if let Some(o) = otherwise {
                b(o, cx);
            }
        }
        Stmt::While { c, body } => {
            e(c, cx);
            b(body, cx);
        }
        Stmt::For { of, body, .. } => {
            e(of, cx);
            b(body, cx);
        }
        Stmt::Switch { e: x, cases } => {
            e(x, cx);
            for (t, body) in cases {
                if let Some(t) = t {
                    e(t, cx);
                }
                b(body, cx);
            }
        }
        Stmt::Break | Stmt::Continue => {}
    }
}

/// What a function's locals are: each candidate's reads in a note, and those read or assigned anywhere else.
#[derive(Default)]
struct Uses {
    /// Locals declared by a template: their `let`.
    declared: HashMap<u32, usize>,
    in_note: HashMap<u32, usize>,
    elsewhere: std::collections::HashSet<u32>,
}

fn note_reads(x: &mut Node<Expr>, u: &mut Uses) {
    let Expr::Bot { args: Some(args), .. } = &mut x.k else { return };
    let line = |l: &mut Node<Expr>, u: &mut Uses| match &mut l.k {
        Expr::Local { slot, .. } => *u.in_note.entry(*slot).or_default() += 1,
        _ => expr_uses(l, u),
    };
    let (first, rest) = args.split_first_mut().expect("a note's text");
    match &mut first.k {
        Expr::List(items) => items.iter_mut().for_each(|l| line(l, u)),
        _ => line(first, u),
    }
    rest.iter_mut().for_each(|x| expr_uses(x, u));
}

fn expr_uses(x: &mut Node<Expr>, u: &mut Uses) {
    if is_note(&x.k) {
        return note_reads(x, u);
    }
    if let Expr::Local { slot, .. } = &x.k {
        u.elsewhere.insert(*slot);
        return;
    }
    children(&mut x.k, &mut |c| expr_uses(c, u));
}

fn block_uses(body: &mut [Node<Stmt>], u: &mut Uses) {
    for s in body {
        if let Stmt::Let { slot, init } = &s.k
            && matches!(&init.k, Expr::Tmpl { parts, .. } if !parts.is_empty())
        {
            *u.declared.entry(*slot).or_default() += 1;
        }
        if let Stmt::Set { target: Target::Local { slot, .. }, .. } = &s.k {
            u.elsewhere.insert(*slot);
        }
        stmt_parts(&mut s.k, u, expr_uses, |b, u| block_uses(b, u));
    }
}

/// A local kept as its template: its name, its fixed parts and the locals its values are kept in.
struct Kept {
    name: String,
    head: Text,
    texts: Vec<Text>,
    slots: Vec<u32>,
}

/// The notes' reads of kept locals given their templates, and their `let`s their values' locals.
fn rewrite(body: &mut Vec<Node<Stmt>>, kept: &HashMap<u32, Kept>) {
    let mut out = Vec::with_capacity(body.len());
    for mut s in body.drain(..) {
        if let Stmt::Let { slot, init } = &mut s.k
            && let Some(k) = kept.get(slot)
        {
            let Expr::Tmpl { parts, .. } = std::mem::replace(&mut init.k, Expr::Undef) else { unreachable!() };
            for ((mut x, _), &hole) in parts.into_iter().zip(&k.slots) {
                rewrite_expr(&mut x, kept);
                let span = x.span;
                let init = Node { span, k: Expr::Hole(Box::new(x)) };
                out.push(Node { span: s.span, k: Stmt::Let { slot: hole, init } });
            }
            continue;
        }
        stmt_parts(&mut s.k, &mut &*kept, |x, k| rewrite_expr(x, k), |b, k| rewrite(b, k));
        out.push(s);
    }
    *body = out;
}

fn rewrite_expr(x: &mut Node<Expr>, kept: &HashMap<u32, Kept>) {
    if is_note(&x.k) {
        let Expr::Bot { args: Some(args), .. } = &mut x.k else { unreachable!() };
        let line = |l: &mut Node<Expr>| {
            if let Expr::Local { slot, .. } = &l.k
                && let Some(k) = kept.get(slot)
            {
                let parts = k
                    .slots
                    .iter()
                    .zip(&k.texts)
                    .map(|(&slot, t)| (Node { span: l.span, k: Expr::Local { slot, name: k.name.clone() } }, t.clone()))
                    .collect();
                l.k = Expr::Tmpl { head: k.head.clone(), parts, t: None };
            }
        };
        if let Some(first) = args.first_mut() {
            match &mut first.k {
                Expr::List(items) => items.iter_mut().for_each(line),
                _ => line(first),
            }
        }
    }
    children(&mut x.k, &mut |c| rewrite_expr(c, kept));
}

/// Keeps a function's locals of templates read only by notes as their templates.
fn keep_locals(f: &mut Fn) {
    let mut u = Uses::default();
    block_uses(&mut f.body, &mut u);
    let mut lets: Vec<u32> = u
        .declared
        .iter()
        .filter(|&(slot, &n)| n == 1 && !u.elsewhere.contains(slot) && u.in_note.contains_key(slot))
        .map(|(&slot, _)| slot)
        .collect();
    if lets.is_empty() {
        return;
    }
    lets.sort_unstable();
    let mut kept = HashMap::new();
    fn find(body: &[Node<Stmt>], slot: u32) -> Option<&Node<Expr>> {
        for s in body {
            if let Stmt::Let { slot: s2, init } = &s.k
                && *s2 == slot
            {
                return Some(init);
            }
            let inner: Vec<&Vec<Node<Stmt>>> = match &s.k {
                Stmt::If { then, otherwise, .. } => std::iter::once(then).chain(otherwise.as_ref()).collect(),
                Stmt::While { body, .. } | Stmt::For { body, .. } => vec![body],
                Stmt::Switch { cases, .. } => cases.iter().map(|(_, b)| b).collect(),
                _ => Vec::new(),
            };
            if let Some(x) = inner.into_iter().find_map(|b| find(b, slot)) {
                return Some(x);
            }
        }
        None
    }
    for slot in lets {
        let Some(Node { k: Expr::Tmpl { head, parts, .. }, .. }) = find(&f.body, slot) else { continue };
        let slots = (0..parts.len() as u32).map(|i| f.slots + i).collect();
        f.slots += parts.len() as u32;
        f.slot_tys.resize(f.slots as usize, None);
        f.slot_shapes.resize_with(f.slots as usize, || None);
        let name = f.params.get(slot as usize).cloned().unwrap_or_else(|| local_name(&f.body, slot));
        let texts = parts.iter().map(|(_, t)| t.clone()).collect();
        kept.insert(slot, Kept { name, head: head.clone(), texts, slots });
    }
    rewrite(&mut f.body, &kept);
}

/// The name a local is read by, for the trace's words.
fn local_name(body: &[Node<Stmt>], slot: u32) -> String {
    fn walk(x: &Node<Expr>, slot: u32) -> Option<String> {
        if let Expr::Local { slot: s, name } = &x.k
            && *s == slot
        {
            return Some(name.clone());
        }
        let mut found = None;
        // The tree is read only: `children` takes it mutably, so a copy of the node's shape is not made; the
        // reads are found through `each`.
        each(x, &mut |c| {
            if found.is_none() {
                found = walk(c, slot);
            }
        });
        found
    }
    fn each(x: &Node<Expr>, f: &mut impl FnMut(&Node<Expr>)) {
        match &x.k {
            Expr::Bot { args: Some(xs), .. } | Expr::List(xs) => xs.iter().for_each(f),
            Expr::Tmpl { parts, .. } => parts.iter().for_each(|(p, _)| f(p)),
            _ => {}
        }
    }
    fn stmts(body: &[Node<Stmt>], slot: u32) -> Option<String> {
        for s in body {
            let found = match &s.k {
                Stmt::Expr { e } | Stmt::Return { e } => walk(e, slot),
                Stmt::If { then, otherwise, .. } => {
                    stmts(then, slot).or_else(|| otherwise.as_ref().and_then(|o| stmts(o, slot)))
                }
                Stmt::While { body, .. } | Stmt::For { body, .. } => stmts(body, slot),
                Stmt::Switch { cases, .. } => cases.iter().find_map(|(_, b)| stmts(b, slot)),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }
    stmts(body, slot).unwrap_or_default()
}

/// Each template a note keeps given its index in `table`, its fixed parts, the same template's the same index.
fn number(x: &mut Node<Expr>, table: &mut Vec<Vec<Text>>, by: &mut HashMap<Vec<Text>, u32>) {
    if is_note(&x.k) {
        let Expr::Bot { args: Some(args), .. } = &mut x.k else { unreachable!() };
        let mut line = |l: &mut Node<Expr>| {
            if let Expr::Tmpl { head, parts, t } = &mut l.k {
                let fixed: Vec<Text> = std::iter::once(head.clone()).chain(parts.iter().map(|(_, s)| s.clone())).collect();
                let id = *by.entry(fixed.clone()).or_insert_with(|| {
                    table.push(fixed);
                    table.len() as u32 - 1
                });
                *t = Some(id);
            }
        };
        if let Some(first) = args.first_mut() {
            match &mut first.k {
                Expr::List(items) => items.iter_mut().for_each(&mut line),
                _ => line(first),
            }
        }
    }
    children(&mut x.k, &mut |c| number(c, table, by));
}

fn number_block(body: &mut [Node<Stmt>], table: &mut Vec<Vec<Text>>, by: &mut HashMap<Vec<Text>, u32>) {
    for s in body {
        stmt_parts(&mut s.k, &mut (&mut *table, &mut *by), |x, (t, b)| number(x, t, b), |xs, (t, b)| number_block(xs, t, b));
    }
}

/// The program's notes made to keep their templates: each function's locals read only by notes kept as their
/// templates, then every template a note keeps numbered. The table of their fixed parts, by index.
pub fn keep(fns: &mut [Fn], globals: &mut [Global]) -> Vec<Vec<Text>> {
    for f in fns.iter_mut() {
        keep_locals(f);
    }
    let (mut table, mut by) = (Vec::new(), HashMap::new());
    for f in fns.iter_mut() {
        number_block(&mut f.body, &mut table, &mut by);
    }
    for g in globals.iter_mut() {
        number(&mut g.init, &mut table, &mut by);
    }
    table
}
