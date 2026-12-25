//! rsc-map-renderer's `account-data` (`openrsc.bot.api`): what an account holds, its skills, quests and cache values,
//! and the facts routing and eligibility checks read of them. Each module is the Java package of the same name, each
//! type the Java type of the same name.
//!
//! The Java overloads get distinct names:
//! - a [`container::NoteForm`] first: the name with `_form` (`count(item_id)`, `count_form(form, item_id)`; `has_form`,
//!   `count_any_form`, `index_of_form`, `first_of_form`, `first_loose_form`, `pack_count_form`,
//!   `unequipped_count_form`);
//! - an amount last: `_amount` (`has_amount(item_id, amount)`, `Holdings::has_form_amount`);
//! - a basket of item ids to amounts: `new_slots_for_basket`;
//! - a raw skill id where the Java also takes a [`stats::Skill`]: `_by_id` (`level(skill)`, `level_by_id(skill_id)`);
//!   a [`quest::QuestId`] where the Java also takes a raw quest id: `_of` (`stage(quest_id)`, `stage_of(quest)`);
//! - each other constructor or factory by what it adds (`inventory::of_worn_off_pack`, `Snapshot::with_cache_values`).
//!
//! An `ItemRef` overload reads its item's id and nothing else: here items are their raw ids, so the id overload
//! stands for both. Varargs of ids are slices.

#![forbid(unsafe_code)]

pub mod cache;
pub mod container;
pub mod eligibility;
pub mod quest;
pub mod session_key;
pub mod session_tick;
pub mod stats;

pub use session_key::SessionKey;
pub use session_tick::SessionTick;
