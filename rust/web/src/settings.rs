//! What the settings' readers share: a setting refused, and the text Java's file reading fails with.

use std::io;
use std::path::Path;

/// `IllegalArgumentException`: a setting missing, unreadable or refused, its key named in the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid(pub String);

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Invalid {}

/// The message of the `IOException` `Files.readString(file)` throws: the path for a missing file or one it may not
/// read.
pub fn io_message(file: &Path, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied => file.display().to_string(),
        io::ErrorKind::IsADirectory => "Is a directory".to_string(),
        _ => e.to_string(),
    }
}
