//! The content API in Rust: what translated plugins call.
//!
//! - [`script`]: the script runtime, a plugin invocation polled once a tick.
//! - [`cx`]: the context every content function takes.
//! - [`fault`]: Java's exceptions as values.
//! - [`lang`]: Java's reference types as content holds them.
//! - [`api`]: the facade's signatures, written by the translator (`tools/content-tools`, `RustPort`) from the Java
//!   facade. A signature calls the hand-written function of its module and name under [`eng`], where there is one,
//!   or the engine-independent one in [`pure`]; the rest refuse as not built.
//! - [`eng`]: the facade's bodies, over the engine.
//! - [`exec`]: the plugins' dispatch, the engine's [`fastrsc_server::content::Content`].

pub mod cx;
pub mod eng;
pub mod exec;
pub mod fault;
pub mod handle;
pub mod lang;
pub mod pure;
pub mod regions;
pub mod registry;
pub mod script;

#[allow(clippy::all, unused, non_snake_case, non_camel_case_types, non_upper_case_globals)]
pub mod api;
#[allow(clippy::all, unused, non_snake_case, non_camel_case_types, non_upper_case_globals)]
pub mod ext;
#[allow(clippy::all, unused, non_snake_case, non_camel_case_types, non_upper_case_globals)]
pub mod rt;

pub mod prelude {
    pub use crate::cx::{Cx, Statics};
    pub use crate::fault::{Fault, Result, Throwable};
    pub use crate::handle::{Handle, HandleType, Obj};
    pub use crate::lang::{
        Arr, Field, Fn0, Fn1, Fn2, JavaDisplay, List, Map, NullableStr, ScriptFuture, Set, StringBuilder, detached,
        jstr, nn, num, present, str_arr, stream, text, unset,
    };
    pub use crate::{arr, handle, java_enum, list, tri, unsupported};
    pub use std::rc::{Rc, Weak};
}
