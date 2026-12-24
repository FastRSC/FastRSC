//! What a bench's step fails with: the message of whatever failed, as the Java tool's exceptions carry it.

use std::fmt;

#[derive(Debug)]
pub struct Error(pub String);

pub type Res<T> = Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// `throw new IllegalStateException(message)` and its kin.
pub fn fail<T>(message: impl Into<String>) -> Res<T> {
    Err(Error(message.into()))
}

macro_rules! from_display {
    ($($t:ty),*) => {$(
        impl From<$t> for Error {
            fn from(e: $t) -> Error {
                Error(e.to_string())
            }
        }
    )*};
}

from_display!(
    std::io::Error,
    String,
    &str,
    fastrsc_world::WorldError,
    fastrsc_world::config::ConfigException,
    fastrsc_server::fault::Fault,
    fastrsc_server::persist::errors::StoreError,
    std::num::ParseIntError,
    std::num::ParseFloatError
);

from_display!(
    mysql::Error,
    fastrsc_java::number::NumberFormatError,
    fastrsc_java::regex::Error,
    fastrsc_java::regex::PatternSyntaxError
);

impl From<fastrsc_backbone::sql::SqlError> for Error {
    fn from(e: fastrsc_backbone::sql::SqlError) -> Error {
        Error(format!("{e:?}"))
    }
}

impl From<fastrsc_backbone::sql::Failure> for Error {
    fn from(e: fastrsc_backbone::sql::Failure) -> Error {
        Error(format!("{e:?}"))
    }
}
