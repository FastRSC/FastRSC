//! What a Java `Throwable` is where a player could see its effect: a value a function returns, so that what ran
//! before it stays done and each catch upstream has is a match here. A bug in fastrsc's own code is a panic, which
//! stops the process.

use std::fmt;

/// Which catch takes it: upstream's handlers catch `Exception` and let an `Error` through, and fastrsc's own treat
/// an `UnsupportedOperationException` as a path not built ([`crate::not_built::NotBuilt`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A `RuntimeException` other than an `UnsupportedOperationException`.
    Runtime,
    /// An `UnsupportedOperationException`.
    Unsupported,
    /// An `Error`.
    Error,
}

/// A thrown `Throwable`: its class's name and its message, which `toString` joins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: Kind,
    pub exception: &'static str,
    pub message: Option<String>,
}

impl Fault {
    pub fn new(kind: Kind, exception: &'static str, message: Option<String>) -> Fault {
        Fault { kind, exception, message }
    }

    pub fn illegal_argument(message: impl Into<String>) -> Fault {
        Fault::new(Kind::Runtime, "java.lang.IllegalArgumentException", Some(message.into()))
    }

    pub fn illegal_state(message: impl Into<String>) -> Fault {
        Fault::new(Kind::Runtime, "java.lang.IllegalStateException", Some(message.into()))
    }

    pub fn index_out_of_bounds(message: impl Into<String>) -> Fault {
        Fault::new(Kind::Runtime, "java.lang.ArrayIndexOutOfBoundsException", Some(message.into()))
    }

    /// A null dereferenced.
    pub fn null_pointer() -> Fault {
        Fault::new(Kind::Runtime, "java.lang.NullPointerException", None)
    }

    /// An `UnsupportedOperationException`: a path fastrsc has not built.
    pub fn not_built(message: impl Into<String>) -> Fault {
        Fault::new(Kind::Unsupported, "java.lang.UnsupportedOperationException", Some(message.into()))
    }

    pub fn is_runtime(&self) -> bool {
        self.kind != Kind::Error
    }
}

/// `Throwable.toString`: the class's name, then a colon and the message when there is one.
impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.message {
            Some(m) => write!(f, "{}: {}", self.exception, m),
            None => f.write_str(self.exception),
        }
    }
}

/// What a panic's payload says: its message, the stack's end for [`crate::stack::Exhausted`], "a panic" for anything
/// else.
pub fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .or_else(|| {
            panic.downcast_ref::<crate::stack::Exhausted>().map(|_| crate::stack::Exhausted::MESSAGE.to_string())
        })
        .unwrap_or_else(|| "a panic".to_string())
}
