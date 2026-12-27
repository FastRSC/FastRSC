//! MEMORY asks answered (docs/hosted-engine.md §10.1): a store shown or edited as the JVM holds it (its row, or a let-go
//! seat's copy), here, off the bots' threads; one a fleet holds, by the fleet (`Fleet::ask`), with what this makes of its
//! outcome.

use crate::link::{
    MEMORY_DONE, MEMORY_EDIT, MEMORY_LIVE, MEMORY_NOT_HELD, MEMORY_REFUSED, MEMORY_UNREADABLE, MemoryAnswer, MemoryAsk,
    PART_BASE, PART_LOG, STORE_BOT, STORE_USER,
};
use crate::users::{Answer, Request, UserMemory, Users};
use bot_lang::mem::{Kv, Piece};
use bot_lang::memtree::{self, Edited, Kind, Shown};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The answer of `outcome` to ask `ask`, the store as `shown`, `why` and `part`'s `bytes` with it.
pub fn answer(ask: u32, outcome: u8, shown: &Shown, why: &str, part: u8, bytes: Vec<u8>) -> MemoryAnswer {
    MemoryAnswer {
        ask,
        outcome,
        version: shown.version,
        kept: shown.kept.min(u32::MAX as u64) as u32,
        cap: shown.cap.min(u32::MAX as u64) as u32,
        why: why.to_owned(),
        tree: shown.tree.to_string().into_bytes(),
        part,
        bytes,
    }
}

/// The store as `shown`, done, nothing to write.
pub fn shown(ask: u32, shown: &Shown) -> MemoryAnswer {
    answer(ask, MEMORY_DONE, shown, "", PART_BASE, Vec::new())
}

/// The answer of `outcome` with no store to show: not held, or unreadable.
pub fn bare(ask: u32, outcome: u8, why: &str) -> MemoryAnswer {
    MemoryAnswer {
        ask,
        outcome,
        version: 0,
        kept: 0,
        cap: 0,
        why: why.to_owned(),
        tree: Vec::new(),
        part: PART_BASE,
        bytes: Vec::new(),
    }
}

pub fn not_held(ask: u32) -> MemoryAnswer {
    bare(ask, MEMORY_NOT_HELD, "Not held here.")
}

pub fn unreadable(ask: u32) -> MemoryAnswer {
    bare(ask, MEMORY_UNREADABLE, "Does not read.")
}

/// What a change came to, answered: done with `part`'s bytes, or refused.
pub fn edited<T>(ask: u32, e: Edited<T>, bytes: impl FnOnce(T) -> (u8, Vec<u8>)) -> MemoryAnswer {
    match e {
        Edited::Done(t, s) => {
            let (part, b) = bytes(t);
            answer(ask, MEMORY_DONE, &s, "", part, b)
        }
        Edited::Refused(why, s) => answer(ask, MEMORY_REFUSED, &s, &why, PART_BASE, Vec::new()),
    }
}

/// The kind of a graph store; none for the user's.
pub fn kind(store: u8) -> Option<Kind> {
    match store {
        STORE_BOT => Some(Kind::Bot),
        STORE_USER => None,
        _ => Some(Kind::World),
    }
}

/// Ask `a` of a store no seat holds (seat 0): a user's that `users` holds (a fleet of any world or realm of the process
/// runs a bot of theirs) shown or edited there, as a seat's ask has it, a done edit's bytes the memory there after it
/// (`MEMORY_LIVE`); any other as the JVM holds it (`answer_row`).
pub fn answer_unseated(a: &MemoryAsk, users: &Users) -> MemoryAnswer {
    catch_unwind(AssertUnwindSafe(|| held(a, users).unwrap_or_else(|| row(a)))).unwrap_or_else(|p| {
        let why = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
        eprintln!("memory ask {}: engine error: {}", a.ask, why.unwrap_or_default());
        bare(a.ask, MEMORY_UNREADABLE, "Engine error.")
    })
}

/// Ask `a` of the user's memory at `keeper`, None where it does not hold them: shown, or edited there, the change made
/// as a script's request is, between theirs.
pub fn at_keeper(a: &MemoryAsk, keeper: &dyn UserMemory) -> Option<MemoryAnswer> {
    let edit = a.op == MEMORY_EDIT;
    let asked = if edit { vec![Request::Edit(a.edits.clone())] } else { Vec::new() };
    let at = keeper.ask(&a.user, asked)?;
    let kv = Kv::from_bytes(&at.bytes).expect("a user's memory as Kv::to_bytes wrote it");
    let Some(shown) = memtree::show_kv(&kv) else { return Some(unreadable(a.ask)) };
    Some(match at.answers.into_iter().next() {
        None => self::shown(a.ask, &shown),
        Some(Answer::Edit(Some(Ok(())))) => {
            answer(a.ask, MEMORY_DONE, &shown, "", MEMORY_LIVE, memtree::user_row(at.version, &kv))
        }
        Some(Answer::Edit(Some(Err(why)))) => answer(a.ask, MEMORY_REFUSED, &shown, &why, PART_BASE, Vec::new()),
        Some(_) => unreadable(a.ask),
    })
}

fn held(a: &MemoryAsk, users: &Users) -> Option<MemoryAnswer> {
    if a.store != STORE_USER {
        return None;
    }
    at_keeper(a, users)
}

/// Ask `a` of a store as the JVM holds it (seat 0): shown, or edited, a done edit's bytes what the JVM is to make of
/// what it holds: a graph store's log's next part (`PART_LOG`) or its new base (`PART_BASE`), as a running bot's save
/// would go (`memtree::edit_row`); the user's, its version one past what was sent then `Kv::to_bytes` (`PART_BASE`).
pub fn answer_row(a: &MemoryAsk) -> MemoryAnswer {
    catch_unwind(AssertUnwindSafe(|| row(a))).unwrap_or_else(|p| {
        let why = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
        eprintln!("memory ask {}: engine error: {}", a.ask, why.unwrap_or_default());
        bare(a.ask, MEMORY_UNREADABLE, "Engine error.")
    })
}

fn row(a: &MemoryAsk) -> MemoryAnswer {
    match kind(a.store) {
        Some(kind) => {
            if a.op != MEMORY_EDIT {
                let shown = memtree::image_of_row(&a.base, &a.log).and_then(|img| memtree::show_image(kind, &img));
                return shown.map_or_else(|| unreadable(a.ask), |s| self::shown(a.ask, &s));
            }
            match memtree::edit_row(kind, &a.base, &a.log, &a.edits) {
                Some(e) => edited(a.ask, e, |piece| match piece {
                    Piece::Whole(b) => (PART_BASE, b),
                    Piece::Log(b) => (PART_LOG, b),
                }),
                None => unreadable(a.ask),
            }
        }
        None => {
            let Some((v, kv)) = memtree::user_of_row(&a.base) else { return unreadable(a.ask) };
            if a.op != MEMORY_EDIT {
                return memtree::show_kv(&kv).map_or_else(|| unreadable(a.ask), |s| self::shown(a.ask, &s));
            }
            match memtree::edit_kv(&kv, &a.edits) {
                Some(e) => edited(a.ask, e, |kv| (PART_BASE, memtree::user_row(v + 1, &kv))),
                None => unreadable(a.ask),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::{MEMORY_SHOW, STORE_WORLD};
    use crate::users::tests::put;
    use bot_lang::mem::Image;

    fn ask(op: u8, store: u8, base: Vec<u8>, log: Vec<u8>, edits: &str) -> MemoryAsk {
        MemoryAsk {
            ask: 4,
            op,
            store,
            world: 1,
            seat: 0,
            user: "u1".into(),
            character: "ann".into(),
            base,
            log,
            edits: edits.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_rows_store_is_shown_and_edited_to_the_part_it_takes() {
        let shown = row(&ask(MEMORY_SHOW, STORE_WORLD, Vec::new(), Vec::new(), ""));
        assert_eq!((shown.outcome, shown.cap), (MEMORY_DONE, 65_536));
        // No row: the edit is its first base.
        let e = |k: &str| format!(r#"[{{"at":[{{"key":"{k}"}}],"set":{{"t":"text","v":"{}"}}}}]"#, "x".repeat(200));
        let first = row(&ask(MEMORY_EDIT, STORE_BOT, Vec::new(), Vec::new(), &e("a")));
        assert_eq!((first.outcome, first.part), (MEMORY_DONE, PART_BASE), "{}", first.why);
        let base = first.bytes.clone();
        // A row with a base: an edit is its log's next part, which the row and it read back as the edit's store.
        let small = r#"[{"at":[{"key":"a"}],"set":{"t":"num","v":2}}]"#;
        let next = row(&ask(MEMORY_EDIT, STORE_BOT, base.clone(), Vec::new(), small));
        assert_eq!((next.outcome, next.part), (MEMORY_DONE, PART_LOG), "{}", next.why);
        let again = row(&ask(MEMORY_SHOW, STORE_BOT, base.clone(), next.bytes.clone(), ""));
        assert_eq!((again.version, &again.tree), (next.version, &next.tree));
        // The same edit again, made on what the row now holds: never refused for what changed since a read.
        let twice = row(&ask(MEMORY_EDIT, STORE_BOT, base.clone(), next.bytes.clone(), small));
        assert_eq!((twice.outcome, twice.version), (MEMORY_DONE, next.version));
        // A log grown past its base: the store whole as a new base.
        let mut log = next.bytes.clone();
        let mut whole = None;
        for i in 0..20 {
            let a = row(&ask(MEMORY_EDIT, STORE_BOT, base.clone(), log.clone(), &e(&format!("k{i}"))));
            assert_eq!(a.outcome, MEMORY_DONE, "{}", a.why);
            if a.part == PART_BASE {
                whole = Some(a);
                break;
            }
            log.extend(a.bytes);
        }
        let whole = whole.expect("a new base once the log passes its base");
        let back = row(&ask(MEMORY_SHOW, STORE_BOT, whole.bytes.clone(), Vec::new(), ""));
        assert_eq!(back.version, whole.version);
        assert!(Image::from_bytes(&whole.bytes).is_some());
        let bad = row(&ask(MEMORY_EDIT, STORE_BOT, base.clone(), Vec::new(), "[{}]"));
        assert_eq!((bad.outcome, bad.bytes.len()), (MEMORY_REFUSED, 0));
        assert_eq!(row(&ask(MEMORY_SHOW, STORE_BOT, vec![9, 9, 9], Vec::new(), "")).outcome, MEMORY_UNREADABLE);
    }

    #[test]
    fn a_users_row_edited_moves_its_version_on() {
        let base = memtree::user_row(41, &Kv::default());
        let e = r#"[{"at":[{"key":"k"}],"set":{"t":"text","v":"v"}}]"#;
        let done = row(&ask(MEMORY_EDIT, STORE_USER, base.clone(), Vec::new(), e));
        assert_eq!((done.outcome, done.part), (MEMORY_DONE, PART_BASE), "{}", done.why);
        let (v, kv) = memtree::user_of_row(&done.bytes).expect("a row");
        assert_eq!(v, 42);
        assert!(kv.get("k").is_some());
        let shown = row(&ask(MEMORY_SHOW, STORE_USER, base, Vec::new(), ""));
        let none = row(&ask(MEMORY_SHOW, STORE_USER, Vec::new(), Vec::new(), ""));
        assert_eq!(none.version, shown.version, "no row: the empty memory");
    }

    #[test]
    fn a_users_memory_a_bot_holds_is_asked_of_where_it_lives_and_changed_there() {
        let users = Users::new();
        users.hold("u1");
        put(&users, "u1", "live", 1.0);
        // What the JVM sends is behind what the bots hold: the live memory is shown and edited, not the row.
        let behind = memtree::user_row(1, &Kv::default());
        let shown = answer_unseated(&ask(MEMORY_SHOW, STORE_USER, behind.clone(), Vec::new(), ""), &users);
        assert_eq!(shown.outcome, MEMORY_DONE, "{}", shown.why);
        let live = |users: &Users| Kv::from_bytes(&users.read("u1", 0).expect("held").1).expect("its bytes");
        assert_eq!(
            shown.tree,
            row(&ask(MEMORY_SHOW, STORE_USER, memtree::user_row(1, &live(&users)), Vec::new(), "")).tree
        );
        let e = r#"[{"at":[{"key":"k"}],"set":{"t":"text","v":"v"}}]"#;
        let done = answer_unseated(&ask(MEMORY_EDIT, STORE_USER, behind.clone(), Vec::new(), e), &users);
        assert_eq!((done.outcome, done.part), (MEMORY_DONE, MEMORY_LIVE), "{}", done.why);
        let (v, kv) = memtree::user_of_row(&done.bytes).expect("a row");
        assert_eq!((v, kv.to_bytes()), (2, live(&users).to_bytes()), "the memory where it lives, at its version");
        assert!(kv.get("live").is_some() && kv.get("k").is_some());
        // A bot's request after it, then the same edit again: done again, made on the memory as it is.
        put(&users, "u1", "k", 3.0);
        let again = answer_unseated(&ask(MEMORY_EDIT, STORE_USER, behind.clone(), Vec::new(), e), &users);
        assert_eq!(again.outcome, MEMORY_DONE);
        assert_eq!(memtree::user_of_row(&again.bytes).expect("a row").0, 4);
        let refused = answer_unseated(&ask(MEMORY_EDIT, STORE_USER, behind.clone(), Vec::new(), "[{}]"), &users);
        assert_eq!((refused.outcome, refused.bytes.len()), (MEMORY_REFUSED, 0));
        // Another world's bot let go of the user: their row is asked of again.
        users.release("u1");
        let unheld = answer_unseated(&ask(MEMORY_SHOW, STORE_USER, behind.clone(), Vec::new(), ""), &users);
        assert_eq!(unheld.tree, row(&ask(MEMORY_SHOW, STORE_USER, behind, Vec::new(), "")).tree);
    }
}
