use std::fmt::Debug;
use std::hash::Hash;

/// An occupied slot of a [`super::Container`].
pub trait Slot: Copy + Eq + Hash + Debug + Send + Sync + 'static {
    /// This slot's index in its container, which equals its position in [`super::Container::slots`].
    fn slot(&self) -> i32;

    /// The item's id; the Java's `item()` is its `ItemId` constant.
    fn item(&self) -> i32;

    fn amount(&self) -> i32;

    fn id(&self) -> i32 {
        self.item()
    }
}
