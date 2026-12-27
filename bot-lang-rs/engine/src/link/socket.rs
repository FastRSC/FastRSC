//! The link on a Unix domain socket: the JVM's `hosted_engine_socket`.

use super::stream::Stream;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;

pub type Socket = Stream<UnixStream, UnixStream>;

/// Connected to `path`, its HELLO sent.
pub fn connect(path: &Path) -> io::Result<Socket> {
    let s = UnixStream::connect(path)?;
    Stream::open(s.try_clone()?, s)
}
