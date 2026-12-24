#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `com.google.common.util.concurrent.ListenableFuture`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ListenableFuture(pub Handle);
handle!(ListenableFuture);
