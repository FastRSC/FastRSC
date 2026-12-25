//! rsc-map-renderer's `client-render`: the OpenRSC client's software renderer (`orsc.graphics`), its definition tables
//! (`com.openrsc.client.entityhandling`) and the headless drivers over them (`openrsc.bot.render`).

#![forbid(unsafe_code)]
#![allow(clippy::too_many_arguments)]
// The client's methods reuse their parameters as scratch variables, set before they are read.
#![allow(unused_assignments)]
// Branches the client wrote out alike stay as it has them.
#![allow(clippy::if_same_then_else)]

pub mod data;
pub mod defs;
pub mod fast_math;
pub mod image;
mod misc;
pub mod model;
pub mod render;
pub mod three;
pub mod two;
