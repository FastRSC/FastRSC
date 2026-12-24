//! What a Java plugin throws, as a value. A translated function returns `Result<T, Fault>` and `?` carries the fault
//! out, so a plugin ends where the Java one threw, with the same partial effects.

use std::fmt;

/// The Java exception classes content throws, catches or can meet, with the superclass of each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Throwable {
    Throwable,
    Exception,
    Error,
    RuntimeException,
    NullPointerException,
    ArithmeticException,
    ClassCastException,
    IllegalArgumentException,
    NumberFormatException,
    IllegalStateException,
    IndexOutOfBoundsException,
    ArrayIndexOutOfBoundsException,
    StringIndexOutOfBoundsException,
    NegativeArraySizeException,
    NoSuchElementException,
    ConcurrentModificationException,
    UnsupportedOperationException,
    IllegalFormatException,
    StackOverflowError,
    GameDatabaseException,
    IOException,
    SSLException,
    CertificateException,
    CertificateExpiredException,
    CertificateNotYetValidException,
    InterruptedException,
    /// `Script.End`: a plugin's `end()` (Functions.java:712-714, RuneScript.java:205-207).
    ScriptEnd,
}

impl Throwable {
    /// The class's binary name.
    pub fn java_name(self) -> &'static str {
        use Throwable as T;
        match self {
            T::Throwable => "java.lang.Throwable",
            T::Exception => "java.lang.Exception",
            T::Error => "java.lang.Error",
            T::RuntimeException => "java.lang.RuntimeException",
            T::NullPointerException => "java.lang.NullPointerException",
            T::ArithmeticException => "java.lang.ArithmeticException",
            T::ClassCastException => "java.lang.ClassCastException",
            T::IllegalArgumentException => "java.lang.IllegalArgumentException",
            T::NumberFormatException => "java.lang.NumberFormatException",
            T::IllegalStateException => "java.lang.IllegalStateException",
            T::IndexOutOfBoundsException => "java.lang.IndexOutOfBoundsException",
            T::ArrayIndexOutOfBoundsException => "java.lang.ArrayIndexOutOfBoundsException",
            T::StringIndexOutOfBoundsException => "java.lang.StringIndexOutOfBoundsException",
            T::NegativeArraySizeException => "java.lang.NegativeArraySizeException",
            T::NoSuchElementException => "java.util.NoSuchElementException",
            T::ConcurrentModificationException => "java.util.ConcurrentModificationException",
            T::UnsupportedOperationException => "java.lang.UnsupportedOperationException",
            T::IllegalFormatException => "java.util.IllegalFormatException",
            T::StackOverflowError => "java.lang.StackOverflowError",
            T::GameDatabaseException => "fastrsc.content.api.database.GameDatabaseException",
            T::IOException => "java.io.IOException",
            T::SSLException => "javax.net.ssl.SSLException",
            T::CertificateException => "java.security.cert.CertificateException",
            T::CertificateExpiredException => "java.security.cert.CertificateExpiredException",
            T::CertificateNotYetValidException => "java.security.cert.CertificateNotYetValidException",
            T::InterruptedException => "java.lang.InterruptedException",
            T::ScriptEnd => "fastrsc.content.runtime.Script$End",
        }
    }

    /// The class of that binary name; a `RuntimeException` for one content neither throws nor catches by its own
    /// class.
    pub fn of_java_name(name: &str) -> Throwable {
        use Throwable as T;
        const ALL: [Throwable; 27] = [
            T::Throwable,
            T::Exception,
            T::Error,
            T::RuntimeException,
            T::NullPointerException,
            T::ArithmeticException,
            T::ClassCastException,
            T::IllegalArgumentException,
            T::NumberFormatException,
            T::IllegalStateException,
            T::IndexOutOfBoundsException,
            T::ArrayIndexOutOfBoundsException,
            T::StringIndexOutOfBoundsException,
            T::NegativeArraySizeException,
            T::NoSuchElementException,
            T::ConcurrentModificationException,
            T::UnsupportedOperationException,
            T::IllegalFormatException,
            T::StackOverflowError,
            T::GameDatabaseException,
            T::IOException,
            T::SSLException,
            T::CertificateException,
            T::CertificateExpiredException,
            T::CertificateNotYetValidException,
            T::InterruptedException,
            T::ScriptEnd,
        ];
        ALL.into_iter().find(|t| t.java_name() == name).unwrap_or(T::RuntimeException)
    }

    /// The class this one extends, `None` for `Throwable` itself.
    pub fn parent(self) -> Option<Throwable> {
        use Throwable as T;
        Some(match self {
            T::Throwable => return None,
            T::Exception | T::Error => T::Throwable,
            T::RuntimeException
            | T::GameDatabaseException
            | T::IOException
            | T::CertificateException
            | T::InterruptedException => T::Exception,
            T::StackOverflowError => T::Error,
            T::NullPointerException
            | T::ArithmeticException
            | T::ClassCastException
            | T::IllegalArgumentException
            | T::IllegalStateException
            | T::IndexOutOfBoundsException
            | T::NegativeArraySizeException
            | T::NoSuchElementException
            | T::ConcurrentModificationException
            | T::UnsupportedOperationException
            | T::ScriptEnd => T::RuntimeException,
            T::NumberFormatException | T::IllegalFormatException => T::IllegalArgumentException,
            T::ArrayIndexOutOfBoundsException | T::StringIndexOutOfBoundsException => T::IndexOutOfBoundsException,
            T::SSLException => T::IOException,
            T::CertificateExpiredException | T::CertificateNotYetValidException => T::CertificateException,
        })
    }

    /// `this instanceof class`.
    pub fn is_a(self, class: Throwable) -> bool {
        let mut at = Some(self);
        while let Some(t) = at {
            if t == class {
                return true;
            }
            at = t.parent();
        }
        false
    }
}

/// A thrown Java exception: its class and `getMessage()`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fault {
    pub kind: Throwable,
    pub message: Option<String>,
    /// The engine's own fault this one carries out of a facade call, which the tick that ends on it reports as it
    /// is; none for a fault content threw.
    pub engine: Option<std::rc::Rc<fastrsc_server::fault::Fault>>,
}

impl Fault {
    pub fn new(kind: Throwable) -> Fault {
        Fault { kind, message: None, engine: None }
    }

    pub fn with(kind: Throwable, message: impl Into<String>) -> Fault {
        Fault { kind, message: Some(message.into()), engine: None }
    }

    /// This fault as the engine's: the one it carries, else one of its class and message.
    pub fn to_engine(&self) -> fastrsc_server::fault::Fault {
        use fastrsc_server::fault::Kind;
        if let Some(e) = &self.engine {
            return (**e).clone();
        }
        let kind = if self.kind.is_a(Throwable::UnsupportedOperationException) {
            Kind::Unsupported
        } else if self.kind.is_a(Throwable::Error) {
            Kind::Error
        } else {
            Kind::Runtime
        };
        fastrsc_server::fault::Fault::new(kind, self.kind.java_name(), self.message.clone())
    }

    /// A dereference of `null`.
    pub fn null() -> Fault {
        Fault::new(Throwable::NullPointerException)
    }

    /// What the Rust side has not built: Java's "not built" `UnsupportedOperationException`.
    pub fn not_built(what: &str) -> Fault {
        Fault::with(Throwable::UnsupportedOperationException, format!("not built: {what}"))
    }

    /// Whether a `catch (class e)` takes this fault.
    pub fn is(&self, class: Throwable) -> bool {
        self.kind.is_a(class)
    }

    /// `Throwable.getMessage()`.
    pub fn get_message(&self) -> Option<String> {
        self.message.clone()
    }
}

impl fmt::Display for Fault {
    /// `Throwable.toString()`, by the class's simple name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.message {
            Some(m) => write!(f, "{:?}: {m}", self.kind),
            None => write!(f, "{:?}", self.kind),
        }
    }
}

impl std::error::Error for Fault {}

impl From<fastrsc_java::number::NumberFormatError> for Fault {
    fn from(_: fastrsc_java::number::NumberFormatError) -> Fault {
        Fault::new(Throwable::NumberFormatException)
    }
}

impl From<fastrsc_java::number::DivisionByZero> for Fault {
    fn from(_: fastrsc_java::number::DivisionByZero) -> Fault {
        Fault::with(Throwable::ArithmeticException, "/ by zero")
    }
}

pub type Result<T, E = Fault> = std::result::Result<T, E>;

/// A fault of the engine's, thrown out of a facade call: content catches it by its class, and a tick it ends
/// reports it as the engine threw it.
impl From<fastrsc_server::fault::Fault> for Fault {
    fn from(e: fastrsc_server::fault::Fault) -> Fault {
        use fastrsc_server::fault::Kind;
        let kind = match e.kind {
            Kind::Unsupported => Throwable::UnsupportedOperationException,
            Kind::Error if e.exception == "java.lang.StackOverflowError" => Throwable::StackOverflowError,
            Kind::Error => Throwable::Error,
            Kind::Runtime => Throwable::of_java_name(e.exception),
        };
        Fault { kind, message: e.message.clone(), engine: Some(std::rc::Rc::new(e)) }
    }
}
