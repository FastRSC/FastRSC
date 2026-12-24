#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `java.io.File`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct File(pub Handle);
handle!(File);
impl File {
    pub fn exists(self, cx: &Cx) -> Result<bool> {
        crate::eng::ext::java::io::file::file_exists(cx, self)
    }
    pub fn new(cx: &Cx, _arg0: &str) -> Result<File> {
        crate::eng::ext::java::io::file::file_new(cx, _arg0)
    }
}
