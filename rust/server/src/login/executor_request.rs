//! What the login executor takes from a connection with no player yet (`fastrsc.server.login.ExecutorRequest`).

use crate::login::authentic_register_request::AuthenticRegisterRequest;
use crate::login::login_request::LoginRequest;
use crate::login::register_request::RegisterRequest;
use std::borrow::Cow;

/// A login or a registration, which share the executor's queue and its per-tick cap (reference
/// LoginExecutor.java:61-68).
#[derive(Clone, Debug, PartialEq)]
pub enum ExecutorRequest {
    Login(Box<LoginRequest>),
    Register(RegisterRequest),
    AuthenticRegister(AuthenticRegisterRequest),
}

impl ExecutorRequest {
    /// The connection's ordinal.
    pub fn session(&self) -> u32 {
        match self {
            ExecutorRequest::Login(r) => r.session,
            ExecutorRequest::Register(r) => r.session,
            ExecutorRequest::AuthenticRegister(r) => r.session,
        }
    }

    pub fn arrival(&self) -> i64 {
        match self {
            ExecutorRequest::Login(r) => r.arrival,
            ExecutorRequest::Register(r) => r.arrival,
            ExecutorRequest::AuthenticRegister(r) => r.arrival,
        }
    }

    /// The batch's sort key ahead of the arrival: the username (reference LoginExecutor.java:206-220).
    pub fn order_key(&self) -> Cow<'_, str> {
        match self {
            ExecutorRequest::Login(r) => Cow::Owned(r.order_key()),
            ExecutorRequest::Register(r) => Cow::Borrowed(r.order_key()),
            ExecutorRequest::AuthenticRegister(r) => Cow::Borrowed(r.order_key()),
        }
    }
}
