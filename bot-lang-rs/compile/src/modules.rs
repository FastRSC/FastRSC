//! A program of several files: the entry and every file it imports, each compiled once, linked into one program.
//!
//! - A module is `./x` or `../dir/x`, with or without `.ts`, against the importing file's folder, or the built-in
//!   `@fastrsc/library`, scripts/library.ts, compiled as any other file.
//! - A file exports by name: `export function`, `export const` and `export let` (read, never set, by the files that
//!   import them), `export type` and `export interface`. Imports are by name, `import {a as b}` renaming. Default
//!   exports, namespace imports, export lists and re-exports are refused.
//! - Every top-level variable is the running bot's, per file: a file imported by several others is in the program once,
//!   and so are its variables. The lab keys them by the file's path, so a file renamed or moved starts afresh.
//! - A file with `export const scriptConfig` is a script, which the lab can run; any other is a library file. A script
//!   imports any file, other scripts too. Only the entry's scriptConfig sets up the lab; another's is read only by a
//!   scriptConfig, which may take it whole, spread it (`{...base.lab}`) or take a field of it.
//! - The files start in import order: a file's imports before it, each once, the entry last. A cycle of imports is
//!   allowed where, as they start, the files of the cycle do not read each other's variables, directly or through the
//!   functions they call: a function of the cycle may be called then, and any file's functions may use any variable
//!   once the bot runs. Which file starts first depends on the entry; the rule does not, so a file compiles whichever
//!   script imports it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

use oxc_allocator::Allocator;
use oxc_ast::ast::{Program, Statement};

use crate::compiler::{Compiler, Ctx, Export, Used};
use crate::ir::{Fn, Global, Json};
use crate::realms::{Check, REALMS, Realms};
use crate::source::Positions;
use crate::{CompileError, Compiled, syntax};
use bot_lang::api::MAIN;

/// The built-in library's path, as a script imports it.
pub const LIBRARY: &str = crate::api::LIBRARY_MODULE;

/// The built-in library's source.
pub const LIBRARY_SOURCE: &str = include_str!("../../../web/frontend/src/lab/bots/scripts/library.ts");

/// A program's files: each one's path (`scripts/miner.ts`) and its text.
pub type Files = BTreeMap<String, String>;

/// A value of scriptConfig, as the compiler settles it: JSON, an object's fields in order.
#[derive(Clone, Debug)]
pub enum Cv {
    /// A number, a text, true or false, or a def, as JSON.
    Scalar(String),
    List(Vec<Cv>),
    Obj(Vec<(String, Cv)>),
}

impl Cv {
    pub fn text(units: &[u16]) -> Cv {
        let mut j = Json(String::new());
        j.text(units);
        Cv::Scalar(j.0)
    }

    pub fn write(&self, j: &mut Json) {
        match self {
            Cv::Scalar(s) => j.0.push_str(s),
            Cv::List(xs) => {
                j.0.push('[');
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        j.0.push(',');
                    }
                    x.write(j);
                }
                j.0.push(']');
            }
            Cv::Obj(fs) => {
                j.0.push('{');
                for (i, (k, v)) in fs.iter().enumerate() {
                    if i > 0 {
                        j.0.push(',');
                    }
                    j.str(k);
                    j.0.push(':');
                    v.write(j);
                }
                j.0.push('}');
            }
        }
    }
}

/// The program's names: each file's functions and top-level variables, by their index in it.
#[derive(Default)]
pub struct Link {
    /// Each file's path, by its index.
    pub paths: Vec<String>,
    pub fns: HashMap<(u32, String), u32>,
    pub globals: HashMap<(u32, String), u32>,
    /// Each variable's file and name, by its index.
    pub global_unit: Vec<u32>,
    pub global_names: Vec<String>,
    /// Each file's imports, the files they name, and the cycle of imports it is in: its strongly connected component.
    pub edges: Vec<Vec<u32>>,
    pub scc: Vec<u32>,
}

impl Link {
    /// The files of `a`'s and `b`'s cycle, from `a` through `b` back to `a`, in words.
    pub fn cycle(&self, a: u32, b: u32) -> String {
        let mut path = self.path(a, b);
        path.extend(self.path(b, a).into_iter().skip(1));
        let mut named: Vec<&str> = Vec::new();
        for &u in &path[..path.len() - 1] {
            if !named.contains(&self.paths[u as usize].as_str()) {
                named.push(&self.paths[u as usize]);
            }
        }
        let names = match named.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => named.join(""),
        };
        let arrows: Vec<&str> = path.iter().map(|u| self.paths[*u as usize].as_str()).collect();
        format!("{names} import each other ({})", arrows.join(" → "))
    }

    /// The shortest path of imports from `a` to `b`, both included.
    fn path(&self, a: u32, b: u32) -> Vec<u32> {
        let mut from: HashMap<u32, u32> = HashMap::new();
        let mut queue = std::collections::VecDeque::from([a]);
        while let Some(u) = queue.pop_front() {
            if u == b && (u != a || !from.is_empty()) {
                break;
            }
            for &v in &self.edges[u as usize] {
                if v != a && !from.contains_key(&v) {
                    from.insert(v, u);
                    queue.push_back(v);
                }
            }
            if u == a && a == b {
                break;
            }
        }
        let mut path = vec![b];
        let mut at = b;
        while at != a {
            let Some(&p) = from.get(&at) else { break };
            path.push(p);
            at = p;
        }
        path.reverse();
        path
    }
}

/// The library's exported names, for the error that tells a script to import one.
pub fn library_exports() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        LIBRARY_SOURCE
            .lines()
            .filter_map(|l| {
                let rest = l.strip_prefix("export function ").or_else(|| l.strip_prefix("export const "))?;
                let n = rest.bytes().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'$').count();
                Some(rest[..n].to_owned())
            })
            .collect()
    })
}

/// The path a module names, from the file at `from`; why not, when it names none of `files`.
pub fn resolve(files: &Files, from: &str, spec: &str) -> Result<String, String> {
    if spec == LIBRARY {
        return Ok(LIBRARY.to_owned());
    }
    if spec.starts_with("@fastrsc/") {
        return Err(format!("A bot imports from \"{LIBRARY}\" and its own files only: the game's names are built in."));
    }
    if !spec.starts_with("./") && !spec.starts_with("../") {
        return Err(format!("Import from a file of yours, \"./name\", or from \"{LIBRARY}\"."));
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(format!("\"{spec}\" is outside your files."));
                }
            }
            p => parts.push(p),
        }
    }
    let mut path = parts.join("/");
    if !path.ends_with(".ts") {
        path.push_str(".ts");
    }
    if files.contains_key(&path) && !path.ends_with(".d.ts") {
        Ok(path)
    } else {
        Err(format!("There is no file {path}."))
    }
}

/// The paths a file's imports name, as written, whether or not each is there.
fn imported_paths(files: &Files, from: &str, program: &Program) -> Vec<String> {
    program
        .body
        .iter()
        .filter_map(|s| match s {
            Statement::ImportDeclaration(i) => resolve(files, from, i.source.value.as_str()?).ok(),
            _ => None,
        })
        .collect()
}

/// Whether a file is a script, one the lab can run: it has `export const scriptConfig` at its top level. Read from
/// its words, not compiled, so that it holds while the file has errors elsewhere.
pub fn is_runnable(src: &str) -> bool {
    let b = src.as_bytes();
    let mut i = 0;
    // Brackets open, and per template literal open, the depth its `${` started at.
    let mut depth = 0i32;
    let mut templates: Vec<i32> = Vec::new();
    let mut words: [&str; 3] = [""; 3];
    while i < b.len() {
        let c = b[i];
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            i = src[i..].find('\n').map_or(b.len(), |n| i + n);
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i = src[i + 2..].find("*/").map_or(b.len(), |n| i + n + 4);
            continue;
        }
        if c == b'"' || c == b'\'' {
            i += 1;
            while i < b.len() && b[i] != c && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            words = [""; 3];
            continue;
        }
        if c == b'`' || (c == b'}' && templates.last() == Some(&depth)) {
            if c == b'}' {
                templates.pop();
            }
            i += 1;
            while i < b.len() && b[i] != b'`' {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == b'$' && b.get(i + 1) == Some(&b'{') {
                    templates.push(depth);
                    i += 1;
                    break;
                }
                i += 1;
            }
            i += 1;
            words = [""; 3];
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' || c == b'$' {
            let n = b[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'$').count();
            if depth == 0 {
                words = [words[1], words[2], &src[i..i + n]];
                if words == ["export", "const", "scriptConfig"] {
                    return true;
                }
            }
            i += n;
            continue;
        }
        match c {
            b'{' | b'(' | b'[' => depth += 1,
            b'}' | b')' | b']' => depth -= 1,
            _ => {}
        }
        if !c.is_ascii_whitespace() {
            words = [""; 3];
        }
        i += 1;
    }
    false
}

/// A file of the program, parsed.
struct Unit<'a> {
    path: String,
    src: &'a str,
    program: Option<Program<'a>>,
    syntax: Vec<CompileError>,
}

/// The entry's program: the entry and the files it imports, compiled and linked. With `run`, the entry is run: it must
/// export onTick. Each error is in its file.
pub fn build(files: &Files, entry: &str, run: bool) -> Result<Compiled, Vec<CompileError>> {
    build_stages(files, entry, run, &mut Vec::new()).map_err(|(es, _)| es)
}

/// The errors of the entry's program that are of its realms (src/realms.rs), none where it has others. They are kept
/// until its files' texts change, or which files there are: an editor checks a file, as it changes, against every
/// script.
pub fn realm_errors(files: &Files, entry: &str) -> Vec<CompileError> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    type Kept = HashMap<String, (Vec<String>, u64, Vec<CompileError>)>;
    thread_local! {
        static KEPT: std::cell::RefCell<Kept> = Default::default();
    }
    // Which files there are, too: a file added may be one an import did not find.
    let hash = |paths: &[String]| {
        let mut h = DefaultHasher::new();
        files.keys().for_each(|k| k.hash(&mut h));
        for p in paths {
            source(files, p).hash(&mut h);
        }
        h.finish()
    };
    KEPT.with_borrow_mut(|kept| {
        if let Some((paths, h, errors)) = kept.get(entry)
            && hash(paths) == *h
        {
            return errors.clone();
        }
        let mut paths = Vec::new();
        let errors = match build_stages(files, entry, true, &mut paths) {
            Err((es, true)) => es,
            _ => Vec::new(),
        };
        let h = hash(&paths);
        kept.insert(entry.to_owned(), (paths, h, errors.clone()));
        errors
    })
}

/// `build`, its errors told by whether they are of the program's realms, which are checked last.
/// `paths` gets the program's files.
fn build_stages(
    files: &Files,
    entry: &str,
    run: bool,
    paths: &mut Vec<String>,
) -> Result<Compiled, (Vec<CompileError>, bool)> {
    paths.push(entry.to_owned());
    let Some(src) = source(files, entry) else {
        let message = format!("There is no file {entry}.");
        return Err((vec![CompileError { file: entry.to_owned(), at: 0, end: 0, message }], false));
    };
    let alloc = Allocator::default();
    let mut units: Vec<Unit> = Vec::new();
    let mut positions: Vec<Positions> = Vec::new();
    // Breadth first: each file's index is the order it is found in, the entry's 0.
    let mut known: HashMap<String, u32> = HashMap::from([(entry.to_owned(), 0)]);
    let mut found: Vec<String> = vec![entry.to_owned()];
    while units.len() < found.len() {
        let path = found[units.len()].clone();
        let src = if units.is_empty() { src } else { source(files, &path).expect("a resolved file") };
        let pos = Positions::new(src);
        let (program, syntax) = match syntax::parse(&alloc, src, &pos) {
            Ok(p) => (Some(p), Vec::new()),
            Err(es) => (None, es.into_iter().map(|e| CompileError { file: path.clone(), ..e }).collect()),
        };
        if let Some(p) = &program {
            for to in imported_paths(files, &path, p) {
                if !known.contains_key(&to) {
                    known.insert(to.clone(), found.len() as u32);
                    found.push(to);
                }
            }
        }
        units.push(Unit { path, src, program, syntax });
        positions.push(pos);
    }
    let n = units.len();
    *paths = units.iter().map(|u| u.path.clone()).collect();
    let mut syntax: Vec<Vec<CompileError>> = units.iter_mut().map(|u| std::mem::take(&mut u.syntax)).collect();
    let mut cs: Vec<Compiler> =
        units.iter().enumerate().map(|(i, u)| Compiler::new(u.src, &positions[i], i as u32, &u.path)).collect();
    for (c, u) in cs.iter_mut().zip(&units) {
        if let Some(p) = &u.program {
            c.declare(p);
        }
    }
    let mut edges: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (i, c) in cs.iter_mut().enumerate() {
        for k in 0..c.imports.len() {
            match resolve(files, &units[i].path, &c.imports[k].spec) {
                Ok(path) => {
                    let t = known[&path];
                    c.imports[k].target = Some(t);
                    edges[i].push(t);
                }
                Err(why) => {
                    let s = c.imports[k].spec_span;
                    c.error(s.start, s.end, why);
                }
            }
        }
    }

    let order = start_order(&edges);
    let scc = components(&edges);
    let mut link = Link { paths: units.iter().map(|u| u.path.clone()).collect(), edges, scc, ..Link::default() };
    for c in &cs {
        for name in &c.fn_names {
            let next = link.fns.len() as u32;
            link.fns.entry((c.unit, name.clone())).or_insert(next);
        }
    }
    for &u in &order {
        for name in &cs[u as usize].global_names {
            if !link.globals.contains_key(&(u, name.clone())) {
                link.globals.insert((u, name.clone()), link.global_unit.len() as u32);
                link.global_unit.push(u);
                link.global_names.push(name.clone());
            }
        }
    }
    let link = Rc::new(link);
    let exports: Vec<(HashMap<String, Export>, HashSet<String>)> =
        cs.iter().map(|c| (c.exports.clone(), c.types.clone())).collect();
    let broken: Vec<bool> = units.iter().map(|u| u.program.is_none()).collect();
    for c in &mut cs {
        c.bind(link.clone(), &exports, &broken);
    }
    let mut configs: Vec<Option<Rc<Option<crate::modules::Cv>>>> = vec![None; n];
    for &u in &order {
        let (c, unit) = (&mut cs[u as usize], &units[u as usize]);
        if let Some(p) = &unit.program {
            c.compile(p, &configs);
            configs[u as usize] = Some(Rc::new(c.config.clone()));
        }
    }

    if run && units[0].program.is_some() {
        match cs[0].main {
            None => cs[0].error(0, 0, format!("A bot needs `export function {MAIN}(): Action`.")),
            Some((span, false)) => cs[0].error(span.start, span.end, format!("{MAIN} must be exported.")),
            Some(_) => {}
        }
    }

    let total = link.fns.len();
    let acts = settle_acts(&mut cs, total);
    starting_reads(&mut cs, &link, total);

    let mut errors = Vec::new();
    for (s, c) in syntax.iter_mut().zip(&mut cs) {
        errors.append(s);
        errors.append(&mut c.errors);
    }
    if !errors.is_empty() {
        return Err((errors, false));
    }

    let mut fns: Vec<Option<Fn>> = (0..total).map(|_| None).collect();
    let mut globals: Vec<Option<Global>> = (0..link.global_unit.len()).map(|_| None).collect();
    for c in &mut cs {
        for (i, mut f) in std::mem::take(&mut c.fns) {
            f.acts = acts[i as usize];
            fns[i as usize] = Some(f);
        }
        for (i, g) in std::mem::take(&mut c.globals) {
            globals[i as usize] = Some(g);
        }
    }
    let fns: Vec<Fn> = fns.into_iter().map(|f| f.expect("every function compiled")).collect();
    let globals: Vec<Global> = globals.into_iter().map(|g| g.expect("every variable compiled")).collect();
    let errors = crate::types::check(&fns, &globals, &link.paths);
    if !errors.is_empty() {
        return Err((errors, false));
    }
    if run || is_runnable(units[0].src) {
        let realms = declared_realms(cs[0].config.as_ref());
        let sources: Vec<&str> = units.iter().map(|u| u.src).collect();
        let main = link.fns.get(&(0, MAIN.to_owned())).copied();
        let check = Check { fns: &fns, globals: &globals, paths: &link.paths, sources: &sources, main, realms };
        let mut errors = crate::realms::check(&check);
        for u in cs[0].config_uses.borrow().iter() {
            let lacks = realms.and(u.block).minus(u.has);
            if let Some(only) = REALMS.iter().find(|r| Realms::of(r).is_some_and(|r| u.has.and(r) == r))
                && !lacks.is_empty()
            {
                let message = format!(
                    "{} is {} only; this sets up {} too: give it in lab.{only}.",
                    u.name,
                    u.has.names(),
                    lacks.names()
                );
                errors.push(CompileError { file: link.paths[0].clone(), at: u.span.at, end: u.span.end, message });
            }
        }
        if !errors.is_empty() {
            return Err((errors, true));
        }
    }
    let mut fns = fns;
    let mut globals = globals;
    let templates = crate::notes::keep(&mut fns, &mut globals);
    let main = if run { Some(link.fns[&(0, MAIN.to_owned())]) } else { None };
    let mut config = None;
    if let Some(c) = &cs[0].config {
        let mut j = Json(String::new());
        c.write(&mut j);
        config = Some(j.0);
    }
    Ok(Compiled { files: link.paths.clone(), fns, globals, main, config, templates })
}

/// The realms a script declares it runs on, `scriptConfig.realms`: every realm where it declares none.
fn declared_realms(config: Option<&Cv>) -> Realms {
    let Some(Cv::Obj(fields)) = config else { return Realms::ALL };
    let Some((_, Cv::List(realms))) = fields.iter().find(|(k, _)| k == "realms") else { return Realms::ALL };
    realms.iter().fold(Realms::NONE, |all, r| match r {
        Cv::Scalar(s) => all.or(Realms::of(s.trim_matches('"')).unwrap_or(Realms::NONE)),
        _ => all,
    })
}

pub(crate) fn source<'a>(files: &'a Files, path: &str) -> Option<&'a str> {
    if path == LIBRARY { Some(LIBRARY_SOURCE) } else { files.get(path).map(String::as_str) }
}

/// The order the files start in: depth first from the entry, a file's imports, in order, before it; a file in a cycle
/// is not waited for.
fn start_order(edges: &[Vec<u32>]) -> Vec<u32> {
    fn visit(u: u32, edges: &[Vec<u32>], seen: &mut [bool], out: &mut Vec<u32>) {
        seen[u as usize] = true;
        for &v in &edges[u as usize] {
            if !seen[v as usize] {
                visit(v, edges, seen, out);
            }
        }
        out.push(u);
    }
    let mut seen = vec![false; edges.len()];
    let mut out = Vec::new();
    for u in 0..edges.len() as u32 {
        if !seen[u as usize] {
            visit(u, edges, &mut seen, &mut out);
        }
    }
    out
}

/// Each file's strongly connected component (Tarjan's): the files of a cycle of imports share one.
fn components(edges: &[Vec<u32>]) -> Vec<u32> {
    struct T<'e> {
        edges: &'e [Vec<u32>],
        index: Vec<Option<u32>>,
        low: Vec<u32>,
        on: Vec<bool>,
        stack: Vec<u32>,
        next: u32,
        comp: Vec<u32>,
        comps: u32,
    }
    fn strong(t: &mut T, u: u32) {
        let ui = u as usize;
        t.index[ui] = Some(t.next);
        t.low[ui] = t.next;
        t.next += 1;
        t.stack.push(u);
        t.on[ui] = true;
        for k in 0..t.edges[ui].len() {
            let v = t.edges[ui][k] as usize;
            match t.index[v] {
                None => {
                    strong(t, v as u32);
                    t.low[ui] = t.low[ui].min(t.low[v]);
                }
                Some(i) if t.on[v] => t.low[ui] = t.low[ui].min(i),
                _ => {}
            }
        }
        if Some(t.low[ui]) == t.index[ui] {
            while let Some(w) = t.stack.pop() {
                t.on[w as usize] = false;
                t.comp[w as usize] = t.comps;
                if w == u {
                    break;
                }
            }
            t.comps += 1;
        }
    }
    let n = edges.len();
    let mut t = T {
        edges,
        index: vec![None; n],
        low: vec![0; n],
        on: vec![false; n],
        stack: Vec::new(),
        next: 0,
        comp: vec![0; n],
        comps: 0,
    };
    for u in 0..n {
        if t.index[u].is_none() {
            strong(&mut t, u as u32);
        }
    }
    t.comp
}

/// Which functions act: those returning a command or done(), and those returning what one that acts does, across the
/// files; then an error for each call of one that acts and is not returned.
fn settle_acts(cs: &mut [Compiler], total: usize) -> Vec<bool> {
    let mut acts = vec![false; total];
    for c in cs.iter() {
        for &f in &c.returns_action {
            acts[f as usize] = true;
        }
    }
    let calls: Vec<(u32, u32)> =
        cs.iter().flat_map(|c| c.returns_call.iter().flat_map(|(f, gs)| gs.iter().map(|g| (*f, *g)))).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for &(f, g) in &calls {
            if !acts[f as usize] && acts[g as usize] {
                acts[f as usize] = true;
                changed = true;
            }
        }
    }
    for c in cs.iter_mut() {
        for (span, name, f) in std::mem::take(&mut c.unreturned) {
            if acts[f as usize] {
                c.error(span.start, span.end, format!("{name}(…) does nothing unless returned: return it."));
            }
        }
    }
    acts
}

/// Refuses, in a file of a cycle of imports, a read of another of the cycle's variables as the files start: in a
/// top-level variable's first value, directly or through the functions it calls.
fn starting_reads(cs: &mut [Compiler], link: &Link, total: usize) {
    let mut reads: Vec<Vec<u32>> = vec![Vec::new(); total];
    let mut calls: Vec<Vec<u32>> = vec![Vec::new(); total];
    for c in cs.iter() {
        for u in &c.uses {
            if let Ctx::Fn(f) = u.ctx {
                match u.what {
                    Used::Read(g) => reads[f as usize].push(g),
                    Used::Call(g) => calls[f as usize].push(g),
                }
            }
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for f in 0..total {
            for &g in &calls[f] {
                let g = g as usize;
                if g == f {
                    continue;
                }
                for r in reads[g].clone() {
                    if !reads[f].contains(&r) {
                        reads[f].push(r);
                        changed = true;
                    }
                }
            }
        }
    }
    for c in cs.iter_mut() {
        let me = c.unit;
        let cycle = link.scc[me as usize];
        if link.scc.iter().filter(|s| **s == cycle).count() < 2 {
            continue;
        }
        let other = |g: u32| {
            let u = link.global_unit[g as usize];
            (u != me && link.scc[u as usize] == cycle).then_some(u)
        };
        let mut found = Vec::new();
        for u in c.uses.iter().filter(|u| u.ctx == Ctx::Init) {
            let read = match u.what {
                Used::Read(g) => other(g).map(|o| (g, o)),
                Used::Call(f) => {
                    let mut rs: Vec<u32> = reads[f as usize].iter().copied().filter(|g| other(*g).is_some()).collect();
                    rs.sort_unstable();
                    rs.first().map(|g| (*g, other(*g).expect("another file's")))
                }
            };
            if let Some((g, o)) = read {
                let message = format!(
                    "This reads `{}` of {} as the files start, but {}: as they start, the files of a cycle do not read \
                     each other's variables. Read it in a function the bot runs.",
                    link.global_names[g as usize],
                    link.paths[o as usize],
                    link.cycle(me, o)
                );
                found.push((u.span, message));
            }
        }
        for (span, message) in found {
            c.error(span.start, span.end, message);
        }
    }
}
