//! A client version's family (the world's `ClientProfile.Family`) and its framing on a channel.

use fastrsc_prelogin::families;
use fastrsc_prelogin::frame_reader::Framing;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Custom,
    R38,
    R69,
    R115,
    R140,
    R177,
    R196,
    R198,
    R199,
    R201,
    R202,
    R203,
    R235,
}

impl Family {
    /// The family of a version; none for any other, which the world refuses at login.
    pub fn of(version: i32) -> Option<Family> {
        if version > 10000 && version < 20000 {
            return Some(Family::Custom);
        }
        Some(match version {
            38..=40 => Family::R38,
            69 => Family::R69,
            115 => Family::R115,
            140 => Family::R140,
            177 => Family::R177,
            196 => Family::R196,
            197 | 198 => Family::R198,
            199 => Family::R199,
            200 | 201 => Family::R201,
            202 => Family::R202,
            203 => Family::R203,
            233..=235 => Family::R235,
            _ => return None,
        })
    }

    /// As the world's enum names it.
    pub fn name(self) -> &'static str {
        match self {
            Family::Custom => "CUSTOM",
            Family::R38 => "R38",
            Family::R69 => "R69",
            Family::R115 => "R115",
            Family::R140 => "R140",
            Family::R177 => "R177",
            Family::R196 => "R196",
            Family::R198 => "R198",
            Family::R199 => "R199",
            Family::R201 => "R201",
            Family::R202 => "R202",
            Family::R203 => "R203",
            Family::R235 => "R235",
        }
    }
}

/// The framing of `version`'s family on a bot channel (docs/bot-transport.md §12.2), which has no ISAAC: its own, but
/// an ISAAC family's frames with their opcodes in the clear, as 93 to 182 frame them; none for a version of no family.
/// A deliberate deviation (design §2, D-bot-transport).
pub fn channel_framing(version: i32) -> Option<Framing> {
    families::framing(version).map(|f| if f == Framing::Isaac { Framing::Clear } else { f })
}
