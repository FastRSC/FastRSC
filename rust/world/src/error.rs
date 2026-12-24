//! What a loader refuses bad data with: the exception the Java loader throws there, by class and message.

use std::fmt;

/// A refusal of a data root's files. A programming bug panics; this is for data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldError {
    /// The Java exception's class, as `Throwable.toString` names it.
    pub exception: &'static str,
    pub message: Option<String>,
}

impl WorldError {
    pub fn new(exception: &'static str, message: impl Into<String>) -> WorldError {
        WorldError { exception, message: Some(message.into()) }
    }

    pub fn illegal_state(message: impl Into<String>) -> WorldError {
        WorldError::new("java.lang.IllegalStateException", message)
    }

    pub fn illegal_argument(message: impl Into<String>) -> WorldError {
        WorldError::new("java.lang.IllegalArgumentException", message)
    }

    pub fn number_format(message: impl Into<String>) -> WorldError {
        WorldError::new("java.lang.NumberFormatException", message)
    }

    pub fn null_pointer(message: impl Into<String>) -> WorldError {
        WorldError::new("java.lang.NullPointerException", message)
    }

    pub fn index_out_of_bounds(message: impl Into<String>) -> WorldError {
        WorldError::new("java.lang.IndexOutOfBoundsException", message)
    }

    pub fn array_index_out_of_bounds(message: impl Into<String>) -> WorldError {
        WorldError::new("java.lang.ArrayIndexOutOfBoundsException", message)
    }

    pub fn io(message: impl Into<String>) -> WorldError {
        WorldError::new("java.io.IOException", message)
    }

    /// `Files`' refusal of a path it cannot read: `NoSuchFileException` for a missing one.
    pub fn file(path: &std::path::Path, e: &std::io::Error) -> WorldError {
        let exception = match e.kind() {
            std::io::ErrorKind::NotFound => "java.nio.file.NoSuchFileException",
            std::io::ErrorKind::PermissionDenied => "java.nio.file.AccessDeniedException",
            _ => "java.io.IOException",
        };
        WorldError::new(exception, path.display().to_string())
    }
}

/// `Throwable.toString`: the class, then the message when there is one.
impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.message {
            Some(m) => write!(f, "{}: {}", self.exception, m),
            None => f.write_str(self.exception),
        }
    }
}

impl std::error::Error for WorldError {}
