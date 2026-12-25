//! How long an object content made lives. Java's collector takes an object once nothing reaches it; here each object
//! belongs to the region it was made in, and goes when its region does.
//!
//! A region is a script's (from its making to its end, shared with what it starts) or one call of the engine's into
//! content that no script runs (its outermost [`crate::cx::Cx::lend`]). The only places a handle outlives its region
//! are those that outlive the region's code: a field, array, list, map or set made outside it ([`written`]), and what
//! the facade keeps for later in the engine or in its own state ([`escaped`]). Storing into either pins every region
//! on the stack, whose objects then live for the world's life. A region ends when nothing holds it: its objects go,
//! and a handle of one is never used again (a use is a bug of the engine's: [`crate::eng::handles::Heap`] refuses
//! it, and never names a later object by it).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// A region's objects, by their places in the heap.
pub(crate) struct Region {
    id: u64,
    pinned: Cell<bool>,
    /// The heap the region's objects are in, from its first; the places of those objects.
    made: RefCell<Option<(Rc<crate::eng::handles::Slots>, Vec<u32>)>>,
}

impl Region {
    fn new(id: u64) -> Rc<Region> {
        Rc::new(Region { id, pinned: Cell::new(false), made: RefCell::new(None) })
    }

    /// Records `index` of `heap` as made in this region; false where it lives on regardless (a pinned region, or
    /// another world's heap).
    pub(crate) fn made(&self, heap: &Rc<crate::eng::handles::Slots>, index: u32) -> bool {
        if self.pinned.get() {
            return false;
        }
        let mut made = self.made.borrow_mut();
        let (of, places) = made.get_or_insert_with(|| (heap.clone(), Vec::new()));
        if !Rc::ptr_eq(of, heap) {
            return false;
        }
        places.push(index);
        true
    }

    /// The region's objects, from now and made from now, kept for the world's life.
    pub(crate) fn pin(&self) {
        if !self.pinned.replace(true) {
            *self.made.borrow_mut() = None;
            KEPT.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        if let Some((heap, places)) = self.made.get_mut().take() {
            FREED.fetch_add(1, Ordering::Relaxed);
            heap.free(&places);
        }
    }
}

/// One entry onto the stack: a script's run with its region, or an outermost lend, whose region is made at its
/// first object.
struct Frame {
    id: u64,
    region: Option<Rc<Region>>,
}

thread_local! {
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    /// Region ids are never reused: 0 is none, the objects made before any.
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// The regions pinned so far, in every world of the process.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// The regions whose objects went with them so far, in every world of the process.
static FREED: AtomicU64 = AtomicU64::new(0);

/// The regions the process has kept for their world's life (pinned) and freed so far, every thread's together.
pub fn stats() -> (u64, u64) {
    (KEPT.load(Ordering::Relaxed), FREED.load(Ordering::Relaxed))
}

fn next_id() -> u64 {
    NEXT.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// The stack's entries, until the guard goes.
pub(crate) struct Entered(usize);

impl Drop for Entered {
    fn drop(&mut self) {
        for _ in 0..self.0 {
            // The frame's region outlives the borrow: its drop may free objects whose own drops reach content.
            let frame = FRAMES.with(|f| f.borrow_mut().pop());
            drop(frame);
        }
    }
}

/// `region` innermost until the guard goes: a script's run.
pub(crate) fn enter(region: &Rc<Region>) -> Entered {
    FRAMES.with(|f| f.borrow_mut().push(Frame { id: region.id, region: Some(region.clone()) }));
    Entered(1)
}

/// A region of its own for a call into content that no other is under: none where one is.
pub(crate) fn enter_outermost() -> Option<Entered> {
    let empty = FRAMES.with(|f| f.borrow().is_empty());
    empty.then(|| {
        FRAMES.with(|f| f.borrow_mut().push(Frame { id: next_id(), region: None }));
        Entered(1)
    })
}

/// A run of what the engine kept with `held`, the regions it was made under: those under a region of the run's
/// own, so that what the run keeps of theirs pins them as what it keeps of its own pins it.
pub(crate) fn enter_held(held: &[Rc<Region>]) -> Entered {
    FRAMES.with(|f| {
        let mut frames = f.borrow_mut();
        frames.extend(held.iter().map(|r| Frame { id: r.id, region: Some(r.clone()) }));
        frames.push(Frame { id: next_id(), region: None });
    });
    Entered(held.len() + 1)
}

/// Runs `f` as one region: for a host that holds handles between its calls into content, as a test's tables do,
/// which content itself keeps only in what the barriers see.
pub fn one_region<R>(f: impl FnOnce() -> R) -> R {
    let _in = enter_outermost();
    f()
}

/// The innermost region, made where it is not yet: the one a script made now shares; a region of its own for a
/// script made under none.
pub(crate) fn adopt() -> Rc<Region> {
    FRAMES.with(|f| match f.borrow_mut().last_mut() {
        Some(frame) => frame.region.get_or_insert_with(|| Region::new(frame.id)).clone(),
        None => Region::new(next_id()),
    })
}

/// Every region on the stack, made where it is not yet: for what the engine keeps of content's that may hold their
/// objects, which keeps them for as long.
pub(crate) fn held() -> Vec<Rc<Region>> {
    FRAMES.with(|f| {
        f.borrow_mut()
            .iter_mut()
            .map(|frame| frame.region.get_or_insert_with(|| Region::new(frame.id)).clone())
            .collect()
    })
}

/// The innermost region's id, which a container made now is tagged with; 0 under none.
pub(crate) fn current() -> u64 {
    FRAMES.with(|f| f.borrow().last().map_or(0, |frame| frame.id))
}

/// The innermost region, made where it is not yet, for an object made now; none under none.
pub(crate) fn for_object() -> Option<Rc<Region>> {
    FRAMES.with(|f| {
        f.borrow_mut().last_mut().map(|frame| frame.region.get_or_insert_with(|| Region::new(frame.id)).clone())
    })
}

/// A container made in region `tag` is written: every region on the stack but its own may be what the value holds,
/// and the container may outlive it.
pub(crate) fn written(tag: u64) {
    FRAMES.with(|f| {
        let mut frames = f.borrow_mut();
        for frame in frames.iter_mut().filter(|frame| frame.id != tag) {
            frame.region.get_or_insert_with(|| Region::new(frame.id)).pin();
        }
    })
}

/// What the stack's code made is kept past it, by the facade's state or the engine's: every region on the stack is
/// pinned.
pub(crate) fn escaped() {
    written(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_container_of_the_region_takes_its_values_without_pinning_it() {
        let _outer = enter_outermost().expect("none under it");
        let tag = current();
        written(tag);
        let region = adopt();
        assert!(!region.pinned.get());
        written(tag + 1_000_000);
        assert!(region.pinned.get(), "a container of another region pins it");
    }

    #[test]
    fn a_region_escaped_before_its_first_object_stays_pinned() {
        let _outer = enter_outermost().expect("none under it");
        escaped();
        assert!(for_object().expect("a region").pinned.get());
    }

    /// Other tests' regions count too, on their own threads: the counts only rise.
    #[test]
    fn the_counts_take_every_region_kept_and_freed() {
        let (kept, freed) = stats();
        {
            let _outer = enter_outermost().expect("none under it");
            escaped();
        }
        let region = Region::new(next_id());
        *region.made.borrow_mut() = Some((Rc::new(crate::eng::handles::Slots::default()), Vec::new()));
        drop(region);
        let (kept_now, freed_now) = stats();
        assert!(kept_now > kept, "{kept} then {kept_now} kept");
        assert!(freed_now > freed, "{freed} then {freed_now} freed");
    }
}

#[cfg(test)]
mod heap_tests {
    use crate::api::model::container::item::Item;
    use crate::cx::{Cx, WorldContent};
    use crate::eng::objects;
    use crate::lang::{Field, List};
    use crate::script::{NoHooks, Script, pause};
    use std::rc::Rc;

    /// A plugin's run that makes `n` items, keeps them in a list of its own over a pause, and reads them after it.
    fn maker(content: &Rc<WorldContent>, n: i32, kept: Option<Rc<Field<Option<Item>>>>) -> Script {
        Script::new("Test.onTest", content.clone(), Box::new(NoHooks), move |cx: Cx| {
            Box::pin(async move {
                let list = List::new();
                for i in 0..n {
                    list.add(objects::item_made(&cx, i, 1, false));
                }
                if let Some(kept) = &kept {
                    kept.set(Some(list.get(0)?));
                }
                pause(&cx, 1).await?;
                for i in 0..n {
                    assert_eq!(objects::item(&cx, list.get(i)?)?.item.id(), i);
                }
                Ok(())
            })
        })
    }

    #[test]
    fn the_heap_holds_only_the_objects_of_the_runs_still_going() {
        let content = Rc::new(WorldContent::default());
        let mut running: Vec<Script> = Vec::new();
        for _ in 0..10_000 {
            running.push(maker(&content, 5, None));
            for s in &mut running {
                s.tick();
            }
            running.retain(|s| !s.ended());
            assert!(content.heap.len() <= 15, "{} objects held", content.heap.len());
        }
        running.clear();
        assert_eq!(content.heap.len(), 0);
    }

    #[test]
    fn what_a_run_keeps_in_a_field_made_before_it_lives_on() {
        let content = Rc::new(WorldContent::default());
        let field = Rc::new(Field::new(None));
        let mut s = maker(&content, 3, Some(field.clone()));
        while !s.ended() {
            s.tick();
        }
        drop(s);
        let cx = Cx::new(content.clone());
        let item = field.get().expect("kept");
        assert_eq!(objects::item(&cx, item).expect("its item").item.id(), 0);
        assert_eq!(content.heap.len(), 3, "the run's region is pinned whole");
    }

    #[test]
    fn a_call_no_script_is_under_lets_its_objects_go_and_their_slots_name_others() {
        let content = Rc::new(WorldContent::default());
        let cx = Cx::new(content.clone());
        let first = cx.lend(&mut 0u32, || objects::item_made(&cx, 1, 1, false));
        assert_eq!(content.heap.len(), 0, "gone with the call");
        let second = cx.lend(&mut 0u32, || {
            let second = objects::item_made(&cx, 2, 1, false);
            assert_eq!(objects::item(&cx, second).expect("its item").item.id(), 2);
            second
        });
        assert_ne!(first.0, second.0, "a slot's next object has a handle of its own");
        let stale = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| objects::item(&cx, first).map(|_| ())));
        assert!(stale.is_err(), "a handle of an object gone is refused");
    }
}
