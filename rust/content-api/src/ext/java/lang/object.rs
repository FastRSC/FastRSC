#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.lang.Object`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Object(pub Handle);
handle!(Object);
impl Object {
    pub fn equals(self, cx: &Cx, _arg0: Obj) -> Result<bool> {
        crate::eng::ext::java::lang::object::object_equals(cx, self, _arg0)
    }
    pub fn to_string(self, cx: &Cx) -> Result<String> {
        crate::eng::ext::java::lang::object::object_to_string(cx, self)
    }
}
