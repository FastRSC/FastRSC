//! A player's place in its world.

use crate::fault::Fault;

/// Where the player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Read and answered, its join not yet made: plain data, in no structure of the world.
    Loaded,
    /// Published to every structure of the world.
    InWorld,
    /// Out of every structure, for good: its departure, or an admission that did not happen.
    Gone,
}

impl State {
    /// The Java constant's name, which a message quotes.
    pub fn name(self) -> &'static str {
        match self {
            State::Loaded => "LOADED",
            State::InWorld => "IN_WORLD",
            State::Gone => "GONE",
        }
    }
}

/// A player's place in its world, one for each character a login loads (docs/item-integrity.md §15.4): loaded, in
/// the world, gone. Only the world's lifecycle moves it (`GameServer.admit`, `GameServer.depart`), and only forward.
/// The event store files the player's events under it: a loaded player's never run, since a player's events run in
/// its own tick; a gone player's are stopped and no new one is taken, so nothing can fire against it.
#[derive(Clone, Debug)]
pub struct Membership {
    state: State,
}

impl Default for Membership {
    fn default() -> Membership {
        Membership { state: State::Loaded }
    }
}

impl Membership {
    pub fn state(&self) -> State {
        self.state
    }

    /// Whether the player may own an event: loaded or in the world.
    pub fn live(&self) -> bool {
        self.state != State::Gone
    }

    pub fn in_world(&self) -> bool {
        self.state == State::InWorld
    }

    /// Published to the world: from loaded only.
    pub fn admitted(&mut self) -> Result<(), Fault> {
        if self.state != State::Loaded {
            return Err(Fault::illegal_state(format!("admitted from {}", self.state.name())));
        }
        self.state = State::InWorld;
        Ok(())
    }

    /// Out of the world for good.
    pub fn ended(&mut self) {
        self.state = State::Gone;
    }
}
