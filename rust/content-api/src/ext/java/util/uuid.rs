#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.util.UUID`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct UUID(pub Handle);
handle!(UUID);
impl UUID {
    pub fn to_java_string(self, cx: &Cx) -> Result<String> {
        crate::eng::ext::java::util::uuid::uuid_to_java_string(cx, self)
    }
}
