//! The login executor's bank PIN requests (`fastrsc.server.login.BankPins`).

use crate::login::generic_request::GenericRequest;
use crate::model::{GameWorld, PlayerId};
use std::collections::HashSet;

/// The login executor's bank PIN requests, which content's `Functions` asks for (Functions.java:868-985) and waits
/// on a tick at a time until the request is processed: in each pass after the saves and before the logins, the
/// bcrypt off the game thread live and at the tick boundary in lockstep.
pub trait BankPins {
    /// What names a request added to the executor, by which its asker reads whether it has run.
    type Request;

    /// `new BankPinVerifyRequest(server, player, pin)` added to the executor.
    fn verify_bank_pin(&mut self, p: PlayerId, pin: String) -> Self::Request;

    /// `new BankPinChangeRequest(server, player, oldPin, newPin)` added to the executor.
    fn change_bank_pin(&mut self, p: PlayerId, old_pin: Option<String>, new_pin: Option<String>) -> Self::Request;
}

/// The bank PIN requests content has asked for since the logins' last pass, and the processed ones whose asker has
/// yet to see it. A request holds its player's object until it is processed, as the Java request keeps its player.
#[derive(Debug, Default)]
pub struct Requests {
    pub(crate) asked: Vec<GenericRequest>,
    processed: HashSet<i64>,
}

impl Requests {
    /// Whether the request named `ticket` has run (`isProcessed`); seen once, then forgotten.
    pub fn processed(&mut self, ticket: i64) -> bool {
        self.processed.remove(&ticket)
    }

    pub(crate) fn mark_processed(&mut self, ticket: i64) {
        self.processed.insert(ticket);
    }
}

impl GameWorld {
    /// A request numbered on the logins' count of requests ([`GameWorld::arrivals`]), as the logins number each
    /// request asked of them.
    fn ask_bank_pin(&mut self, r: impl FnOnce(i64) -> GenericRequest) -> i64 {
        self.arrivals += 1;
        self.bank_pins.asked.push(r(self.arrivals));
        self.arrivals
    }
}

/// A request is named by its arrival, the order the logins' pass sorts the requests by before its shuffle: the
/// order they were asked in.
impl BankPins for GameWorld {
    type Request = i64;

    fn verify_bank_pin(&mut self, p: PlayerId, pin: String) -> i64 {
        self.hold_player(p);
        self.ask_bank_pin(|arrival| GenericRequest::bank_pin_verify(p, pin, arrival))
    }

    fn change_bank_pin(&mut self, p: PlayerId, old_pin: Option<String>, new_pin: Option<String>) -> i64 {
        self.hold_player(p);
        self.ask_bank_pin(|arrival| GenericRequest::bank_pin_change(p, old_pin, new_pin, arrival))
    }
}
