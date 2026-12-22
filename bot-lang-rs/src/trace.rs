//! What the lab's pages read of a run, as bytes: a tick's result (`put_outcome`) and its nodes (`put_profile`), as the
//! hosted engine's lab module writes them (web/frontend/src/lab/bots/lang/trace.ts reads them). Numbers are little-endian; a text is its length and its UTF-8.

use crate::{By, Elem, Inputs, MAX_INPUTS, MarkKind, Node, Note, Noted, Outcome, Program, Site, Watch};

pub fn put_u32(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

pub fn put_text(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

pub fn put_site(out: &mut Vec<u8>, s: Site) {
    put_u32(out, s.at);
    put_u32(out, s.end);
    put_u32(out, s.file);
}

/// A tick's result as the lab's lang/trace.ts reads it into its `TickResult`: what is sent (each its packet as `packet` writes
/// it, its command, the why and where), the marks (where, the kind by `MARK_*`, and what the kind holds), the chain (where,
/// the function's name, and the function), whether it wrote, the error if any, the work, the host's part, the work
/// by function, what the tick is doing, what each statement that ran took and each function (where, and the units,
/// `Outcome::costs` and `totals`), what the host took beside the work, and whether the tick went past its limit.
pub fn put_outcome<P>(out: &mut Vec<u8>, o: &Outcome<P>, packet: impl Fn(&P, &mut Vec<u8>)) {
    let sent = o.sent();
    put_u32(out, sent.len() as u32);
    for x in sent {
        packet(&x.packet, out);
        out.push(x.cmd as u8);
        put_text(out, o.text(x.why));
        put_site(out, x.site);
    }
    let marks = o.marks();
    put_u32(out, marks.len() as u32);
    for m in marks {
        put_site(out, m.site);
        match m.kind {
            MarkKind::If { holds, parts } => out.extend_from_slice(&[MARK_IF, holds as u8, parts as u8]),
            MarkKind::Test { holds } => out.extend_from_slice(&[MARK_TEST, holds as u8]),
            MarkKind::Loop { n } => {
                out.push(MARK_LOOP);
                put_u32(out, n);
            }
            MarkKind::Case { value } => {
                out.push(MARK_CASE);
                put_text(out, o.text(value));
            }
            MarkKind::Ran => out.push(MARK_RAN),
            MarkKind::Said { text } => {
                out.push(MARK_SAID);
                put_text(out, o.text(text));
            }
            MarkKind::Step { fun, state, why, source } => {
                out.extend_from_slice(&[MARK_STEP, state as u8, source as u8]);
                put_text(out, o.name(fun));
                put_text(out, o.text(why));
            }
        }
    }
    let chain = o.chain();
    put_u32(out, chain.len() as u32);
    for c in chain {
        put_site(out, c.site);
        put_text(out, o.name(c.fun));
        out.extend_from_slice(&c.f.map_or(-1, |f| f as i32).to_le_bytes());
    }
    // Whether it wrote, and whether that left a variable changed.
    out.push((o.wrote && !o.over) as u8 | ((o.changed && !o.over) as u8) << 1);
    match o.error() {
        None => out.push(0),
        Some(e) => {
            out.push(1);
            put_site(out, e.site);
            put_text(out, &e.message);
        }
    }
    put_u32(out, o.work);
    put_u32(out, o.host);
    let by = o.by();
    put_u32(out, by.len() as u32);
    for (name, work) in by {
        put_text(out, name);
        put_u32(out, work);
    }
    put_text(out, &o.doing());
    for costs in [&mut o.costs() as &mut dyn Iterator<Item = (Site, u32)>, &mut o.totals()] {
        let count = out.len();
        put_u32(out, 0);
        let mut n = 0u32;
        for (site, units) in costs.filter(|c| c.1 > 0) {
            put_site(out, site);
            put_u32(out, units);
            n += 1;
        }
        out[count..count + 4].copy_from_slice(&n.to_le_bytes());
    }
    put_u32(out, o.aside());
    out.push(o.over as u8);
}

const MARK_IF: u8 = 0;
const MARK_TEST: u8 = 1;
const MARK_LOOP: u8 = 2;
const MARK_CASE: u8 = 3;
const MARK_RAN: u8 = 4;
const MARK_STEP: u8 = 5;
const MARK_SAID: u8 = 6;

/// A tick's nodes (`Machine::profile`) of a bot of `p`: their count, then each one's kind, parent, place, function (by
/// its index in the names that follow, u32::MAX for none), start and end, a u32 each; then the names' count and each
/// name.
pub fn put_profile(out: &mut Vec<u8>, nodes: &[Node], p: &Program) {
    let mut funs: Vec<u32> = Vec::new();
    put_u32(out, nodes.len() as u32);
    for n in nodes {
        put_u32(out, n.kind as u32);
        put_u32(out, n.parent);
        put_site(out, n.site);
        let name = if n.fun == crate::program::NONE {
            u32::MAX
        } else {
            match funs.iter().position(|&f| f == n.fun) {
                Some(i) => i as u32,
                None => {
                    funs.push(n.fun);
                    funs.len() as u32 - 1
                }
            }
        };
        put_u32(out, name);
        put_u32(out, n.start);
        put_u32(out, n.end);
    }
    put_u32(out, funs.len() as u32);
    for &f in &funs {
        put_text(out, p.str(p.fns[f as usize].name));
    }
}

const READ_FACT: u8 = 0;
const READ_COMMAND: u8 = 1;
const READ_CPU: u8 = 2;

/// A run's reads as its watch noted them (`Watch::reads`), each with its note (`Recorded`), as the lab's
/// lang/trace.ts `readReads` reads them: the reads' count, the most a tick is skipped by, and whether the run read more;
/// then each read: its kind (`READ_*`), its key (a cpu read's `n` as its bits) as two u32, the low first, the fact's or
/// command's name, the handle it was read of and the one it answered (each its kind's name, empty for none, and its id
/// as two u32), its place, its answer, whether the answer has parts and them, and its input's parts as it was read.
/// Parts are their count, then each its name, its value and its handle.
pub fn put_reads<'k>(out: &mut Vec<u8>, watch: &Watch, notes: &[Note], kind_name: impl Fn(u8) -> &'k str) {
    assert_eq!(watch.len(), notes.len(), "a note for each read");
    put_u32(out, watch.len() as u32);
    put_u32(out, MAX_INPUTS as u32);
    out.push(watch.blind() as u8);
    for (read, note) in watch.reads().zip(notes) {
        let (kind, key, name) = match read {
            Noted::Input { key, by: By::Fact { name, .. } } => (READ_FACT, key, name.as_str()),
            Noted::Input { key, by: By::Command(c) } => (READ_COMMAND, key, c.as_str()),
            Noted::Cpu { n } => (READ_CPU, n.to_bits(), crate::api::Name::CpuRemaining.as_str()),
        };
        out.push(kind);
        put_u32(out, key as u32);
        put_u32(out, (key >> 32) as u32);
        put_text(out, name);
        put_handle(out, note.of, &kind_name);
        put_handle(out, note.got, &kind_name);
        put_site(out, note.site);
        put_text(out, &note.value);
        out.push(note.parts.is_some() as u8);
        put_elems(out, note.parts.as_deref().unwrap_or(&[]), &kind_name);
        put_elems(out, &note.input, &kind_name);
    }
}

/// What a tick's gate read of the last run's reads (`watch`): a byte each, `flags` (0 for one that would read the same,
/// else how the gate found it: engine runner.rs `WAKE_CHANGED` and the rest), then each one's input now that would not
/// (`Inputs::described`), a CPU's none.
pub fn put_changes<'k, H: Inputs>(
    out: &mut Vec<u8>,
    watch: &Watch,
    host: &mut H,
    flags: &[u8],
    kind_name: impl Fn(u8) -> &'k str,
) {
    put_u32(out, flags.len() as u32);
    out.extend_from_slice(flags);
    let mut now = Vec::new();
    for (read, _) in watch.reads().zip(flags).filter(|r| *r.1 != 0) {
        now.clear();
        if let Noted::Input { key, .. } = read {
            host.described(key, &mut now);
        }
        put_elems(out, &now, &kind_name);
    }
}

fn put_handle<'k>(out: &mut Vec<u8>, h: Option<(u8, u64)>, kind_name: &impl Fn(u8) -> &'k str) {
    put_text(out, h.map_or("", |h| kind_name(h.0)));
    let id = h.map_or(0, |h| h.1);
    put_u32(out, id as u32);
    put_u32(out, (id >> 32) as u32);
}

fn put_elems<'k>(out: &mut Vec<u8>, elems: &[Elem], kind_name: &impl Fn(u8) -> &'k str) {
    put_u32(out, elems.len() as u32);
    for e in elems {
        put_text(out, &e.name);
        put_text(out, &e.value);
        put_handle(out, e.got, kind_name);
    }
}
