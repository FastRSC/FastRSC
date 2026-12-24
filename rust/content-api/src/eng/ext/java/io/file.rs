//! `java.io.File`, as content reaches it: a path and whether it exists on the host.

use crate::cx::Cx;
use crate::eng::world;
use crate::ext::java::io::file::File;
use crate::fault::{Fault, Result};

pub(crate) struct Path(String);

/// `new File(pathname)`.
pub fn file_new(cx: &Cx, pathname: &str) -> Result<File> {
    Ok(cx.content().heap.alloc(Path(pathname.to_string())))
}

/// `File.exists`, on the host's file system, relative paths from its working directory.
pub fn file_exists(cx: &Cx, this: File) -> Result<bool> {
    let path = cx.content().heap.get::<Path>(this.0)?;
    match world(cx, |w| w.file_exists) {
        Some(exists) => Ok(exists(&path.0)),
        None => Err(Fault::not_built("File.exists: the world has no host")),
    }
}
