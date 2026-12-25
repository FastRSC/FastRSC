//! What a call takes out of the world, or sets on it, for the length of the work it does: put back by a guard as the
//! work returns or as a panic unwinds out of it. A live world plays on past a panic in one player's turn
//! ([`crate::game_server::PlayerPanics`]), so nothing that turn held may stay out of place.

/// `work` on `w`, then `restore` on it, as `work` returns or unwinds.
pub fn restoring<W: ?Sized, R>(w: &mut W, work: impl FnOnce(&mut W) -> R, restore: impl FnOnce(&mut W)) -> R {
    struct Guard<'a, W: ?Sized, F: FnOnce(&mut W)> {
        w: &'a mut W,
        restore: Option<F>,
    }
    impl<W: ?Sized, F: FnOnce(&mut W)> Drop for Guard<'_, W, F> {
        fn drop(&mut self) {
            if let Some(restore) = self.restore.take() {
                restore(self.w);
            }
        }
    }
    let g = Guard { w, restore: Some(restore) };
    work(&mut *g.w)
}

/// `work` on what `slot` of `w` holds, taken out of it for the work and put back as the work returns or unwinds;
/// none, and no work, where the slot is empty. What the work put in the slot meanwhile is put over.
pub fn lent<W: ?Sized, T, R>(
    w: &mut W,
    slot: fn(&mut W) -> &mut Option<T>,
    work: impl FnOnce(&mut T, &mut W) -> R,
) -> Option<R> {
    struct Guard<'a, W: ?Sized, T> {
        w: &'a mut W,
        value: Option<T>,
        slot: fn(&mut W) -> &mut Option<T>,
    }
    impl<W: ?Sized, T> Drop for Guard<'_, W, T> {
        fn drop(&mut self) {
            if let Some(v) = self.value.take() {
                *(self.slot)(self.w) = Some(v);
            }
        }
    }
    let value = slot(w).take()?;
    let mut g = Guard { w, value: Some(value), slot };
    let value = g.value.as_mut().expect("put in the guard above");
    Some(work(value, &mut *g.w))
}

/// [`lent`] of a slot whose empty value is its default: the work always runs.
pub fn taken<W: ?Sized, T: Default, R>(
    w: &mut W,
    slot: fn(&mut W) -> &mut T,
    work: impl FnOnce(&mut T, &mut W) -> R,
) -> R {
    struct Guard<'a, W: ?Sized, T> {
        w: &'a mut W,
        value: Option<T>,
        slot: fn(&mut W) -> &mut T,
    }
    impl<W: ?Sized, T> Drop for Guard<'_, W, T> {
        fn drop(&mut self) {
            if let Some(v) = self.value.take() {
                *(self.slot)(self.w) = v;
            }
        }
    }
    let value = std::mem::take(slot(w));
    let mut g = Guard { w, value: Some(value), slot };
    let value = g.value.as_mut().expect("put in the guard above");
    work(value, &mut *g.w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[derive(Default)]
    struct World {
        scope: Option<&'static str>,
        feed: Option<Vec<i32>>,
        filter: Vec<i32>,
    }

    #[test]
    fn restoring_restores_as_the_work_returns_and_as_it_unwinds() {
        let mut w = World { scope: Some("a packet"), ..World::default() };
        let read = restoring(&mut w, |w| w.scope, |w| w.scope = None);
        assert_eq!((read, w.scope), (Some("a packet"), None));
        w.scope = Some("a packet");
        let unwound = catch_unwind(AssertUnwindSafe(|| restoring(&mut w, |_| panic!("a bug"), |w| w.scope = None)));
        assert!(unwound.is_err());
        assert_eq!(w.scope, None, "restored as the panic unwound");
    }

    #[test]
    fn lent_puts_its_value_back_as_the_work_returns_and_as_it_unwinds() {
        let mut w = World { feed: Some(vec![1]), ..World::default() };
        let len = lent(
            &mut w,
            |w| &mut w.feed,
            |feed, w| {
                assert!(w.feed.is_none(), "taken out for the work");
                feed.push(2);
                feed.len()
            },
        );
        assert_eq!((len, w.feed.as_deref()), (Some(2), Some(&[1, 2][..])));
        let unwound =
            catch_unwind(AssertUnwindSafe(|| lent(&mut w, |w| &mut w.feed, |_, _| -> () { panic!("a bug") })));
        assert!(unwound.is_err());
        assert_eq!(w.feed.as_deref(), Some(&[1, 2][..]), "put back as the panic unwound");
        w.feed = None;
        assert_eq!(lent(&mut w, |w| &mut w.feed, |_, _| unreachable!("no work for an empty slot")), None::<()>);
    }

    #[test]
    fn taken_puts_its_value_back_as_the_work_returns_and_as_it_unwinds() {
        let mut w = World { filter: vec![7], ..World::default() };
        let unwound = catch_unwind(AssertUnwindSafe(|| {
            taken(
                &mut w,
                |w| &mut w.filter,
                |filter, w| -> () {
                    assert!(w.filter.is_empty() && *filter == [7]);
                    panic!("a bug")
                },
            )
        }));
        assert!(unwound.is_err());
        assert_eq!(w.filter, [7], "put back as the panic unwound");
    }
}
