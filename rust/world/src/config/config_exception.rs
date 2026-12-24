use std::fmt;

/// A setting upstream would stop the server over, with upstream's message, or one this server refuses to boot with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigException {
    pub message: String,
}

impl ConfigException {
    pub fn new(message: impl Into<String>) -> ConfigException {
        ConfigException { message: message.into() }
    }
}

impl fmt::Display for ConfigException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ConfigException {}
