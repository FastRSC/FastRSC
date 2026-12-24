//! An OS error as the JDK throws it: `UnixException.translateToIOException` for an operation on a path, and the
//! `IOException` of a read or write on an open file. The JDK's reason is the C library's `strerror`, as Rust's own
//! error text is, less Rust's ` (os error N)`.

use std::io::Error;
use std::path::Path;

/// The error's text as the JDK gives it.
pub fn reason(e: &Error) -> String {
    let text = e.to_string();
    match (e.raw_os_error(), text.rfind(" (os error ")) {
        (Some(_), Some(at)) => text[..at].to_string(),
        _ => text,
    }
}

/// The exception `Files` throws for `file` (with `other`, a move's target), as `toString` writes it:
/// `AccessDeniedException`, `NoSuchFileException` and `FileAlreadyExistsException` by name alone, any other a
/// `FileSystemException` with its reason (UnixException.translateToIOException).
pub fn file_exception(e: &Error, file: &Path, other: Option<&Path>) -> String {
    let named = match other {
        Some(o) => format!("{} -> {}", file.display(), o.display()),
        None => file.display().to_string(),
    };
    match e.raw_os_error() {
        Some(EACCES) => format!("java.nio.file.AccessDeniedException: {named}"),
        Some(ENOENT) => format!("java.nio.file.NoSuchFileException: {named}"),
        Some(EEXIST) => format!("java.nio.file.FileAlreadyExistsException: {named}"),
        Some(ELOOP) => format!(
            "java.nio.file.FileSystemException: {named}: {} or unable to access attributes of symbolic link",
            reason(e)
        ),
        _ => format!("java.nio.file.FileSystemException: {named}: {}", reason(e)),
    }
}

/// The exception a read, write or sync of an open file throws, as `toString` writes it.
pub fn io_exception(e: &Error) -> String {
    format!("java.io.IOException: {}", reason(e))
}

const ENOENT: i32 = 2;
const EACCES: i32 = 13;
const EEXIST: i32 = 17;
const ELOOP: i32 = 40;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_errors_are_named_as_the_jdk_names_them() {
        let p = Path::new("/x/y");
        assert_eq!(file_exception(&Error::from_raw_os_error(2), p, None), "java.nio.file.NoSuchFileException: /x/y");
        assert_eq!(file_exception(&Error::from_raw_os_error(13), p, None), "java.nio.file.AccessDeniedException: /x/y");
        assert_eq!(
            file_exception(&Error::from_raw_os_error(20), p, Some(Path::new("/z"))),
            "java.nio.file.FileSystemException: /x/y -> /z: Not a directory"
        );
        assert_eq!(io_exception(&Error::from_raw_os_error(28)), "java.io.IOException: No space left on device");
    }
}
