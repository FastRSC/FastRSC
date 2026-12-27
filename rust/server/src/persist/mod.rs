//! Where characters persist, as the engine sees it (`fastrsc.server.persist`): the store's interface, the rows a
//! save writes and a login loads, and what a store's failure is. Every call completes off the game thread
//! ([`Completion`]); the database behind it is the host's (the `fastrsc-backbone` crate).
//!
//! Not here, each with the engine package it reads: `LoginHistory` (the
//! world's log writers'), `IpSanctionList` and `WordListStore` (the socials' and
//! the filters'), and `WorldStore`'s auction house half.

pub mod character_row;
pub mod character_store;
pub mod clan_tables;
pub mod completion;
pub mod dump;
pub mod errors;
pub mod game_log_row;
pub mod game_log_writer;
pub mod handover;
pub mod hosted_memory;
pub mod login_history;
pub mod memory;
pub mod new_character;
pub mod socials;
pub mod staff_edit_done;
pub mod staff_index;

pub use character_row::{
    Appearance, CacheMap, CharacterRow, Counts, Friend, Ignore, IronMan, JavaKey, Preset, RowRef, Settings, Slot,
};
pub use character_store::{CharacterStore, UserFlags};
pub use completion::{Completer, Completion};
pub use errors::StoreError;
pub use handover::Handover;
pub use new_character::NewCharacter;
pub use staff_edit_done::StaffEditDone;
