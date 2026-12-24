//! A connection's client as the world names it: the one text an address is written, counted and matched by, whose
//! word on a client is taken, and what a public address is. It opens no socket: the connection layer
//! (`fastrsc-net`, which hands these on as its own `trusted` and `client_addresses`) and the engine both read it.

#![forbid(unsafe_code)]

pub mod client_addresses;
pub mod trusted;
