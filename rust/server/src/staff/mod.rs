//! `fastrsc.server.staff`: what each staff group may do, the staff commands a deployment turns off, the staff rows
//! of their uses and a sanction's reach.

pub mod live_edits;
pub mod sanction_reach;
pub mod staff_audit;
pub mod staff_commands;
pub mod staff_edit;
pub mod staff_rules;
pub mod stored_edits;

pub use staff_commands::StaffCommands;
pub use staff_rules::{Capability, StaffRules};
