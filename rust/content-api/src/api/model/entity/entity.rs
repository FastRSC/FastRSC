#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.Entity`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Entity(pub Handle);
handle!(Entity);
