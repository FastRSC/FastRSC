use std::ops::Deref;
use std::sync::Arc;

use crate::container::{Bank, Inventory};

/// What a [`super::Snapshot`] or an [`super::AccountView`] holds of a part of an account: shared, as a snapshot is
/// handed out, or borrowed from the account it was copied from.
pub enum Held<'a, T: ?Sized> {
    Shared(Arc<T>),
    Borrowed(&'a T),
}

impl<T: ?Sized> Deref for Held<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        match self {
            Held::Shared(arc) => arc,
            Held::Borrowed(r) => r,
        }
    }
}

impl<T: ?Sized> Clone for Held<'_, T> {
    fn clone(&self) -> Self {
        match self {
            Held::Shared(arc) => Held::Shared(arc.clone()),
            Held::Borrowed(r) => Held::Borrowed(r),
        }
    }
}

impl<'a, 'b: 'a> From<Arc<dyn Inventory + 'b>> for Held<'a, dyn Inventory + 'a> {
    fn from(arc: Arc<dyn Inventory + 'b>) -> Self {
        Held::Shared(arc)
    }
}

impl<'a> From<&'a (dyn Inventory + 'a)> for Held<'a, dyn Inventory + 'a> {
    fn from(r: &'a (dyn Inventory + 'a)) -> Self {
        Held::Borrowed(r)
    }
}

impl<'a, 'b: 'a> From<Arc<dyn Bank + 'b>> for Held<'a, dyn Bank + 'a> {
    fn from(arc: Arc<dyn Bank + 'b>) -> Self {
        Held::Shared(arc)
    }
}

impl<'a> From<&'a (dyn Bank + 'a)> for Held<'a, dyn Bank + 'a> {
    fn from(r: &'a (dyn Bank + 'a)) -> Self {
        Held::Borrowed(r)
    }
}

macro_rules! held_from {
    ($($t:ty),*) => {$(
        impl<'a> From<Arc<$t>> for Held<'a, $t> {
            fn from(arc: Arc<$t>) -> Self {
                Held::Shared(arc)
            }
        }

        impl<'a> From<&'a $t> for Held<'a, $t> {
            fn from(r: &'a $t) -> Self {
                Held::Borrowed(r)
            }
        }
    )*};
}

held_from!(crate::stats::Stats, crate::quest::Quests, crate::cache::CacheValues);
