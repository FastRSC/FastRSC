//! What content holds of the engine's objects: copyable handles, never borrows. A handle names an object of the
//! world; every use of it goes through the context.

use crate::fault::{Fault, Result};
use std::any::Any;
use std::rc::Rc;

/// An object of the world, by the engine's key for it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Handle(pub u64);

impl Handle {
    /// No object: the value of a local before its first assignment (`lang::Unset`), which nothing reads.
    pub const UNSET: Handle = Handle(u64::MAX);
}

/// A facade type that is a handle.
pub trait HandleType: Copy {
    fn handle(self) -> Handle;
    fn of(handle: Handle) -> Self;
}

/// A Java `Object` handed to a parameter of that type: a boxed primitive, a string, a handle, or anything else.
#[derive(Clone)]
pub enum Obj {
    Null,
    Bool(bool),
    Char(char),
    Int(i32),
    Long(i64),
    Double(f64),
    Str(String),
    Handle(Handle),
    /// An enum constant: its name and ordinal.
    Enum(&'static str, i32),
    Any(Rc<dyn Any>),
}

impl Obj {
    /// `Object.equals` of a value that is not null: a string or a boxed primitive by its value, an enum constant by
    /// identity, an object of the facade's by its class's `equals`.
    pub fn equals(&self, cx: &crate::cx::Cx, other: Obj) -> Result<bool> {
        Ok(match (self, &other) {
            (Obj::Null, _) => return Err(Fault::with(crate::fault::Throwable::NullPointerException, "equals of null")),
            (Obj::Bool(a), Obj::Bool(b)) => a == b,
            (Obj::Char(a), Obj::Char(b)) => a == b,
            (Obj::Int(a), Obj::Int(b)) => a == b,
            (Obj::Long(a), Obj::Long(b)) => a == b,
            (Obj::Double(a), Obj::Double(b)) => (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits(),
            (Obj::Str(a), Obj::Str(b)) => a == b,
            (Obj::Enum(a, i), Obj::Enum(b, j)) => a == b && i == j,
            (Obj::Handle(a), _) => return crate::eng::ext::java::lang::object::equals(cx, *a, other.clone()),
            (Obj::Any(a), Obj::Any(b)) => Rc::ptr_eq(a, b),
            _ => false,
        })
    }
}

impl Obj {
    /// `Object.toString` of a value that is not null: a string, a boxed primitive or an enum constant as Java
    /// prints it, an object of the facade's by its class's `toString`.
    pub fn to_string(&self, cx: &crate::cx::Cx) -> Result<String> {
        use crate::lang::JavaDisplay;
        Ok(match self {
            Obj::Null => return Err(Fault::with(crate::fault::Throwable::NullPointerException, "toString of null")),
            Obj::Bool(x) => x.java_string(),
            Obj::Char(x) => x.java_string(),
            Obj::Int(x) => x.java_string(),
            Obj::Long(x) => x.java_string(),
            Obj::Double(x) => x.java_string(),
            Obj::Str(x) => x.clone(),
            Obj::Enum(name, _) => name.to_string(),
            Obj::Handle(h) => return crate::eng::ext::java::lang::object::to_string(cx, *h),
            Obj::Any(_) => return Err(Fault::not_built("Object.toString of one of the engine's objects")),
        })
    }
}

impl std::fmt::Debug for Obj {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Obj")
    }
}

macro_rules! obj_from {
    ($($t:ty => $variant:ident),*) => {
        $(impl From<$t> for Obj {
            fn from(x: $t) -> Obj {
                Obj::$variant(x.into())
            }
        })*
    };
}

obj_from!(bool => Bool, char => Char, i8 => Int, i16 => Int, i32 => Int, i64 => Long, f32 => Double, f64 => Double, String => Str, &str => Str);

impl From<&String> for Obj {
    fn from(x: &String) -> Obj {
        Obj::Str(x.clone())
    }
}

impl<T: Into<Obj>> From<Option<T>> for Obj {
    fn from(x: Option<T>) -> Obj {
        x.map_or(Obj::Null, Into::into)
    }
}

impl<T: 'static> From<Rc<T>> for Obj {
    fn from(x: Rc<T>) -> Obj {
        Obj::Any(x)
    }
}

impl<T: 'static> From<crate::lang::Arr<T>> for Obj {
    fn from(x: crate::lang::Arr<T>) -> Obj {
        Obj::Any(Rc::new(x))
    }
}

impl From<Fault> for Obj {
    fn from(x: Fault) -> Obj {
        Obj::Any(Rc::new(x))
    }
}

impl<T: 'static> From<crate::lang::Set<T>> for Obj {
    fn from(x: crate::lang::Set<T>) -> Obj {
        Obj::Any(Rc::new(x))
    }
}

impl<T: 'static> From<crate::lang::List<T>> for Obj {
    fn from(x: crate::lang::List<T>) -> Obj {
        Obj::Any(Rc::new(x))
    }
}

/// The handle traits of a facade struct `Name(pub Handle)`.
#[macro_export]
macro_rules! handle {
    ($name:ident) => {
        impl $crate::handle::HandleType for $name {
            fn handle(self) -> $crate::handle::Handle {
                self.0
            }

            fn of(handle: $crate::handle::Handle) -> $name {
                $name(handle)
            }
        }

        impl From<$name> for $crate::handle::Handle {
            fn from(x: $name) -> $crate::handle::Handle {
                x.0
            }
        }

        impl From<$name> for $crate::handle::Obj {
            fn from(x: $name) -> $crate::handle::Obj {
                $crate::handle::Obj::Handle(x.0)
            }
        }

        impl fastrsc_java::JavaHash for $name {
            /// An object's identity stands in for `Object.hashCode`, which no outcome may depend on.
            fn java_hash(&self) -> i32 {
                (self.0.0 ^ (self.0.0 >> 32)) as i32
            }
        }
    };
}

/// A Java enum: its constants under their Java names, with `name`, `ordinal`, `values` and `valueOf`.
#[macro_export]
macro_rules! java_enum {
    ($name:ident { $($constant:ident),* $(,)? }) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum $name {
            $($constant),*
        }

        impl $name {
            /// The constants in declaration order.
            pub const VALUES: &'static [$name] = &[$($name::$constant),*];

            pub const fn name(self) -> &'static str {
                match self {
                    $($name::$constant => stringify!($constant)),*
                }
            }

            pub const fn ordinal(self) -> i32 {
                self as i32
            }

            /// `values()`: a new array each call, as Java's is.
            pub fn values() -> $crate::lang::Arr<$name> {
                $crate::lang::Arr::of(Self::VALUES)
            }

            /// `valueOf`: an `IllegalArgumentException` for a name that is no constant.
            pub fn value_of(name: &str) -> $crate::fault::Result<$name> {
                Self::VALUES.iter().copied().find(|v| v.name() == name).ok_or_else(|| {
                    $crate::fault::Fault::with(
                        $crate::fault::Throwable::IllegalArgumentException,
                        format!("No enum constant {}.{name}", stringify!($name)),
                    )
                })
            }
        }

        impl From<$name> for $crate::handle::Obj {
            fn from(x: $name) -> $crate::handle::Obj {
                $crate::handle::Obj::Enum(x.name(), x.ordinal())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.name())
            }
        }

        impl fastrsc_java::JavaHash for $name {
            /// The ordinal stands in for the identity hash of `Enum.hashCode`, which no outcome may depend on.
            fn java_hash(&self) -> i32 {
                self.ordinal()
            }
        }
    };
}

/// `(T) x` on handles: the engine knows each object's class.
pub fn cast<T: HandleType>(_x: impl Into<Obj>) -> Result<T> {
    Err(Fault::not_built("a downcast of a handle"))
}

/// A construct of the Java the translator has no Rust for. It says which; the report counts them.
#[macro_export]
macro_rules! unsupported {
    ($why:expr) => {
        unimplemented!($why)
    };
}

/// What a Java cast `(T)` of an `Object` gives: the value when the object is a `T`, none when it is another's.
pub trait FromObj: Sized {
    fn from_obj(x: Obj) -> Option<Self>;
}

impl FromObj for Obj {
    fn from_obj(x: Obj) -> Option<Obj> {
        Some(x)
    }
}

macro_rules! from_obj {
    ($($t:ty => $variant:ident),*) => {
        $(impl FromObj for $t {
            fn from_obj(x: Obj) -> Option<$t> {
                match x {
                    Obj::$variant(x) => Some(x),
                    _ => None,
                }
            }
        })*
    };
}

from_obj!(bool => Bool, char => Char, i32 => Int, i64 => Long, f64 => Double, String => Str);

/// A handle is cast unchecked, as a generic method's erased cast is: the class is its use's to find wrong.
impl<T: HandleType> FromObj for T {
    fn from_obj(x: Obj) -> Option<T> {
        match x {
            Obj::Handle(h) => Some(T::of(h)),
            _ => None,
        }
    }
}

macro_rules! from_obj_shared {
    ($($t:ident),*) => {
        $(impl<T: 'static> FromObj for crate::lang::$t<T> {
            fn from_obj(x: Obj) -> Option<Self> {
                match x {
                    Obj::Any(x) => x.downcast_ref::<Self>().cloned(),
                    _ => None,
                }
            }
        })*
    };
}

from_obj_shared!(Arr, Set, List);
