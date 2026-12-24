#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.MessageFilterType`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MessageFilterType(pub Handle);
handle!(MessageFilterType);
pub const ALERTWORD: i32 = 2;
pub const BADWORD: i32 = 0;
pub const GOODWORD: i32 = 1;
