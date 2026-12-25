//! rsc-map-renderer's `live-map` (`openrsc.livemap`): the live map's server parts. The stream of the bots and what
//! they see, and the topics viewers subscribe to, over a WebSocket at `/api/ws` ([`stream`], [`live`]); the world's
//! assets the maps draw ([`assets`]); logging in ([`auth`]); the items and the selected bot's panel ([`items`],
//! [`panel`]); and the whole registered on a site of the HTTP layer the website shares ([`live_map`],
//! [`live_map_web_config`]).

#![forbid(unsafe_code)]

pub mod assets;
pub mod auth;
pub mod dto;
pub mod items;
pub mod live;
pub mod live_map;
pub mod live_map_web_config;
pub mod log;
pub mod obj;
pub mod panel;
pub mod same_origin;
pub(crate) mod sched;
pub mod stream;
pub mod write_guard;
