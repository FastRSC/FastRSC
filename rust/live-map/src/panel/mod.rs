//! `openrsc.livemap.panel`: the selected bot's panel, as a topic ([`bot_panel_topic`]), and its parts read from an
//! account ([`bot_panel_encoder`]).

pub mod bot_panel_encoder;
pub mod bot_panel_topic;

pub use bot_panel_encoder::{BankSlotDto, BotPanelDto, EntityCountsDto, InventoryItemDto, QuestDto, SkillDto};
pub use bot_panel_topic::{BotPanelTopic, BotPanels};
