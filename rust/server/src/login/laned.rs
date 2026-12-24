//! What the login executor's lane takes one at a time (`fastrsc.server.login.Laned`).

use crate::login::executor_request::ExecutorRequest;
use crate::login::generic_request::GenericRequest;
use std::cmp::Ordering;

/// What the login executor's lane takes one at a time, as upstream's one login thread does
/// (LoginExecutor.java:57-74).
#[derive(Clone, Debug, PartialEq)]
pub enum Laned {
    Executor(Box<ExecutorRequest>),
    Generic(GenericRequest),
}

/// A batch's order: by the order key as `String.compareTo` orders it, then by the arrival.
pub fn order(a_key: &str, a_arrival: i64, b_key: &str, b_arrival: i64) -> Ordering {
    fastrsc_java::string::compare_to(a_key, b_key).cmp(&0).then(a_arrival.cmp(&b_arrival))
}
