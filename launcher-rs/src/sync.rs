//! What keeps a panic to the session or link it happened in: locks taken again after it, and tasks that say it and clean
//! up after it rather than end silently.
//!
//! A mutex here guards the state of one session, connection, link or port, or a value swapped whole (the directory, the
//! configs). A panic while one is held leaves its data as far as the panicking code got, which is still a valid value;
//! the code that cleans up after the panic ends that session or loses that link, and has to take the same locks to do
//! it. So a poisoned lock is taken as it is.

use futures_util::FutureExt;
use std::any::Any;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub trait Locked<T: ?Sized> {
    /// The lock, whether or not a panic poisoned it.
    fn locked(&self) -> MutexGuard<'_, T>;
}

impl<T: ?Sized> Locked<T> for Mutex<T> {
    fn locked(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A panic's message, as `panic!` was given it.
pub fn message(p: &(dyn Any + Send)) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic".into()
    }
}

/// `f` run to its end; a panic in it caught and its message given to `panicked`.
pub async fn guarded<F: Future>(f: F, panicked: impl FnOnce(String)) -> Option<F::Output> {
    match AssertUnwindSafe(f).catch_unwind().await {
        Ok(v) => Some(v),
        Err(p) => {
            panicked(message(&*p));
            None
        }
    }
}

/// `f` on a task of its own, a panic in it given to `panicked` on that task.
pub fn spawn<F>(f: F, panicked: impl FnOnce(String) + Send + 'static) -> tokio::task::JoinHandle<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        guarded(f, panicked).await;
    })
}

/// `f` called; a panic in it caught and its message given to `panicked`.
pub fn call<R>(f: impl FnOnce() -> R, panicked: impl FnOnce(String)) -> Option<R> {
    match std::panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => Some(v),
        Err(p) => {
            panicked(message(&*p));
            None
        }
    }
}
