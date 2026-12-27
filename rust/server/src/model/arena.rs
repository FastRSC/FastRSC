//! Where the objects upstream leaves to the garbage collector live.
//!
//! An object is named by its slot and the slot's generation, so two handles are equal exactly when upstream's two
//! references are the same object, whatever became of the slot since. Whoever keeps a handle past the tick it was
//! made or read in holds the object ([`Arena::hold`]) and lets go of it when it forgets the handle
//! ([`Arena::release`]): a list the object is in, an event that names it, a player's view of it. An object nothing
//! holds is taken back at the tick's end ([`Arena::sweep`]), never within a tick, so a handle a phase has in hand
//! stays good to the end of the tick, as a local variable's reference does. A read through a handle whose object was
//! taken back is a bug in the holder, and stops the process.
//!
//! The order of the slots is nobody's order: nothing iterates an arena. Every order upstream's collections give is
//! kept by the collection that holds the handles, so which slot an object takes, and which freed slot the next object
//! reuses, never shows.

/// A slot and its generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Slot {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

impl Slot {
    /// The handle as one number, for a structure that tells objects apart without reading them
    /// (`System.identityHashCode`'s use, but unique among the objects alive).
    pub fn bits(self) -> u64 {
        (u64::from(self.generation) << 32) | u64::from(self.index)
    }

    /// The slot [`Slot::bits`] names.
    pub fn from_bits(bits: u64) -> Slot {
        Slot { index: bits as u32, generation: (bits >> 32) as u32 }
    }
}

/// Its object boxed: the entries stay small, so a handle's test reads the entry alone, not a line of a large object
/// that the caller may not read.
struct Entry<T> {
    generation: u32,
    holds: u32,
    value: Option<Box<T>>,
}

pub struct Arena<T> {
    entries: Vec<Entry<T>>,
    free: Vec<u32>,
    /// Slots that had no hold at some point since the last sweep.
    unheld: Vec<u32>,
    live: usize,
}

impl<T> Default for Arena<T> {
    fn default() -> Arena<T> {
        Arena { entries: Vec::new(), free: Vec::new(), unheld: Vec::new(), live: 0 }
    }
}

impl<T> Arena<T> {
    /// A new object, held by nobody yet.
    pub fn make(&mut self, value: T) -> Slot {
        self.live += 1;
        let slot = match self.free.pop() {
            Some(index) => {
                let e = &mut self.entries[index as usize];
                e.generation += 1;
                e.holds = 0;
                e.value = Some(Box::new(value));
                Slot { index, generation: e.generation }
            }
            None => {
                self.entries.push(Entry { generation: 0, holds: 0, value: Some(Box::new(value)) });
                Slot { index: self.entries.len() as u32 - 1, generation: 0 }
            }
        };
        self.unheld.push(slot.index);
        slot
    }

    fn entry(&self, s: Slot) -> Option<&Entry<T>> {
        self.entries.get(s.index as usize).filter(|e| e.generation == s.generation && e.value.is_some())
    }

    /// Whether the object is still here.
    pub fn has(&self, s: Slot) -> bool {
        self.entry(s).is_some()
    }

    pub fn try_get(&self, s: Slot) -> Option<&T> {
        self.entry(s).and_then(|e| e.value.as_deref())
    }

    pub fn get(&self, s: Slot) -> &T {
        self.try_get(s).unwrap_or_else(|| panic!("{s:?} was taken back: its holder did not hold it"))
    }

    pub fn get_mut(&mut self, s: Slot) -> &mut T {
        self.entries
            .get_mut(s.index as usize)
            .filter(|e| e.generation == s.generation)
            .and_then(|e| e.value.as_deref_mut())
            .unwrap_or_else(|| panic!("{s:?} was taken back: its holder did not hold it"))
    }

    /// Two objects at once.
    pub fn get_two_mut(&mut self, a: Slot, b: Slot) -> (&mut T, &mut T) {
        assert!(a.index != b.index, "one object asked for twice");
        assert!(self.has(a) && self.has(b), "{a:?} or {b:?} was taken back: its holder did not hold it");
        let (lo, hi) = if a.index < b.index { (a.index, b.index) } else { (b.index, a.index) };
        let (left, right) = self.entries.split_at_mut(hi as usize);
        let (x, y) =
            (left[lo as usize].value.as_deref_mut().expect("checked"), right[0].value.as_deref_mut().expect("checked"));
        if a.index < b.index { (x, y) } else { (y, x) }
    }

    /// One more holder of the object.
    pub fn hold(&mut self, s: Slot) {
        let e = &mut self.entries[s.index as usize];
        assert!(e.generation == s.generation && e.value.is_some(), "{s:?} was taken back before it was held");
        e.holds += 1;
    }

    /// One holder fewer; with none left the object goes at the next sweep, unless held again by then.
    pub fn release(&mut self, s: Slot) {
        let e = &mut self.entries[s.index as usize];
        assert!(e.generation == s.generation && e.value.is_some() && e.holds > 0, "{s:?} released more than held");
        e.holds -= 1;
        if e.holds == 0 {
            self.unheld.push(s.index);
        }
    }

    pub fn holds(&self, s: Slot) -> u32 {
        self.entry(s).map_or(0, |e| e.holds)
    }

    /// The tick's end: every object nothing holds is taken back, its slot free for another under a new generation.
    pub fn sweep(&mut self) {
        self.sweep_with(|_| {});
    }

    /// [`Arena::sweep`], each object taken back named to `taken` by the handle it had.
    pub fn sweep_with(&mut self, mut taken: impl FnMut(Slot)) {
        for index in std::mem::take(&mut self.unheld) {
            let e = &mut self.entries[index as usize];
            if e.holds == 0 && e.value.is_some() {
                e.value = None;
                self.free.push(index);
                self.live -= 1;
                taken(Slot { index, generation: e.generation });
            }
        }
    }

    /// The objects alive.
    pub fn live(&self) -> usize {
        self.live
    }

    /// The slots ever made, free ones included.
    pub fn slots(&self) -> usize {
        self.entries.len()
    }
}
