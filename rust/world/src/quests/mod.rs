//! The quests a world registers.

mod quest;
mod quest_list;

pub use quest::Quest;
pub use quest_list::QuestList;

#[cfg(test)]
mod tests;
