//! Each family's decoder, generator, view generator and opcode check: the protocol layer's one test of the family.

use super::client_profile::Family;
use super::decoder::Decoder;
use super::generator::Generator;
use super::inbound::Op;
use super::outbound::{Outbound, TeleBubble};
use super::view_generator::ViewGenerator;
use super::{custom, rev38, rev69, rev177, rev203, rev235};
use fastrsc_world::WorldImage;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

/// `isPossiblyValid`, which the decoder asks of an ISAAC family's frame with a one-byte length and decodes it again
/// on false (RSCProtocolDecoder.java:180-214). `length` counts the opcode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpcodeCheck {
    Rev235,
    Rev203(rev203::Revision),
}

impl OpcodeCheck {
    pub fn possibly_valid(self, opcode: i32, length: i32) -> bool {
        match self {
            OpcodeCheck::Rev235 => fastrsc_prelogin::families::OpcodeCheck::Rev235.possibly_valid(opcode, length),
            OpcodeCheck::Rev203(r) => rev203::Parser::possibly_valid(r, opcode, length),
        }
    }
}

/// A family's framing once its player joins, as `authenticClient` selects it (RSCProtocolDecoder.java:147-340,
/// RSCProtocolEncoderMain.java:37-151): the custom client's u16 frames; from 183 the authentic frames with ISAAC
/// opcodes; from 93 to 182 the same frames with clear opcodes; from 14 to 92 a u16 length that counts the opcode and
/// the payload both ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Framing {
    Custom,
    Isaac,
    Clear,
    U16,
}

pub fn framing(family: Family) -> Framing {
    match family {
        Family::Custom => Framing::Custom,
        Family::R38 | Family::R69 => Framing::U16,
        Family::R115 | Family::R140 | Family::R177 => Framing::Clear,
        _ => Framing::Isaac,
    }
}

/// A family's framing on a bot channel (docs/bot-transport.md §12.2), which has no ISAAC: its own, but an ISAAC
/// family's frames with their opcodes in the clear, as 93 to 182 frame them. A deliberate deviation (design §2,
/// D-bot-transport).
pub fn channel_framing(family: Family) -> Framing {
    let f = framing(family);
    if f == Framing::Isaac { Framing::Clear } else { f }
}

/// A family's ops, what its client may ever send.
fn ops(f: Family) -> BTreeSet<Op> {
    match f {
        Family::Custom => custom::Parser::ops(),
        Family::R235 => rev235::Parser::ops(),
        _ => {
            let mut s = BTreeSet::new();
            for opcode in 0..256 {
                let o = match f {
                    Family::R196 | Family::R198 | Family::R199 | Family::R201 | Family::R202 | Family::R203 => {
                        rev203::Revision::of(f).op(opcode)
                    }
                    Family::R115 | Family::R140 | Family::R177 => rev177::Revision::of(f).op(opcode),
                    _ => rev69::revision::op(opcode),
                };
                if let Some(o) = o {
                    s.insert(o);
                }
            }
            s
        }
    }
}

/// Whether a client of `family` ever sends `op`: a map control's command is handled only then
/// (docs/2026-11-24-world-map.md §7.8). A deliberate deviation (design §2, D-map-control).
pub fn sends(family: Family, op: Op) -> bool {
    use std::sync::OnceLock;
    static OPS: OnceLock<Vec<BTreeSet<Op>>> = OnceLock::new();
    OPS.get_or_init(|| Family::VALUES.iter().map(|f| ops(*f)).collect())[family.ordinal()].contains(&op)
}

pub fn decoder(family: Family) -> Rc<dyn Decoder> {
    match family {
        Family::Custom => Rc::new(custom::Parser),
        Family::R235 => Rc::new(rev235::Parser),
        Family::R196 | Family::R198 | Family::R199 | Family::R201 | Family::R202 | Family::R203 => {
            Rc::new(rev203::Parser::of(rev203::Revision::of(family)))
        }
        Family::R115 | Family::R140 | Family::R177 => Rc::new(rev177::Parser::of(rev177::Revision::of(family))),
        Family::R38 | Family::R69 => Rc::new(rev69::Parser),
    }
}

/// The family's generator. Only 69's reads `image`, whose item definitions make its inventory
/// (Payload69Generator.java:239-251): for 69 it may not be none, for any other family it may.
pub fn generator(family: Family, image: Option<Arc<WorldImage>>) -> Rc<dyn Generator> {
    match family {
        Family::Custom => Rc::new(custom::Generator),
        Family::R235 => Rc::new(rev235::Generator),
        Family::R196 | Family::R198 | Family::R199 | Family::R201 | Family::R202 | Family::R203 => {
            Rc::new(rev203::Generator::of(rev203::Revision::of(family)))
        }
        Family::R115 | Family::R140 | Family::R177 => Rc::new(rev177::Generator::of(rev177::Revision::of(family))),
        Family::R69 => Rc::new(rev69::Generator::of(image.expect("a 69 generator reads the world's item definitions"))),
        Family::R38 => Rc::new(rev38::Generator),
    }
}

/// The family's view generator, for a world whose `want_bank_notes` is `notes`, which only the custom client's
/// reads.
pub fn view_generator(family: Family, notes: bool) -> Box<dyn ViewGenerator> {
    match family {
        Family::Custom => Box::new(custom::ViewGenerator::new(notes)),
        Family::R235 => Box::new(rev235::ViewGenerator::new()),
        Family::R196 | Family::R198 | Family::R199 | Family::R201 | Family::R202 | Family::R203 => {
            Box::new(rev203::ViewGenerator::new(rev203::Layout::of(rev203::Revision::of(family))))
        }
        Family::R115 | Family::R140 | Family::R177 => {
            Box::new(rev203::ViewGenerator::new(rev177::Revision::of(family).layout()))
        }
        Family::R69 => Box::new(rev203::ViewGenerator::new(rev69::revision::layout())),
        Family::R38 => Box::new(rev38::ViewGenerator::new()),
    }
}

/// How a family's stream of frames reads, as a map link's owner seed tells the page (docs/2026-11-24-world-map.md
/// §7.5): its framing ([`FRAMES_CUSTOM`], [`FRAMES_AUTHENTIC`], [`FRAMES_U16`]: the bytes before any ISAAC encoding,
/// so 93 and up alike); its view encoding ([`VIEW_CUSTOM`], [`VIEW_AUTHENTIC`] of 69 to 204 under these opcodes and
/// widths, [`VIEW_235`], [`VIEW_RETRO`] of 38); the view packets' opcodes in the order of `opcodes`, 255 for none;
/// the viewer's own x width (y two more), an added NPC's index and id widths; and the code player and NPC chat lines
/// are in ([`CHAT_LINE`] to [`CHAT_CIPHER`]). A deliberate deviation (design §2, D-map-link).
///
/// `opcodes`: player coordinates, NPC coordinates, player updates, NPC updates, scenery, boundaries, ground items,
/// location clears, retro player clears, retro NPC clears, retro appearances, teleport bubbles.
/// `max_scenery`: the highest scenery id the family's generator writes, -1 for any; and so `max_boundary`,
/// `max_item`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamLayout {
    pub framing: i32,
    pub view: i32,
    pub opcodes: [i32; 12],
    pub own_x_bits: i32,
    pub npc_index_bits: i32,
    pub npc_id_bits: i32,
    pub player_chat: i32,
    pub npc_chat: i32,
    pub max_scenery: i32,
    pub max_boundary: i32,
    pub max_item: i32,
}

pub const FRAMES_CUSTOM: i32 = 0;
pub const FRAMES_AUTHENTIC: i32 = 1;
pub const FRAMES_U16: i32 = 2;
pub const VIEW_CUSTOM: i32 = 0;
pub const VIEW_AUTHENTIC: i32 = 1;
pub const VIEW_235: i32 = 2;
pub const VIEW_RETRO: i32 = 3;
/// The custom client's text ended by a newline.
pub const CHAT_LINE: i32 = 0;
/// A byte of the length, then the text.
pub const CHAT_TEXT: i32 = 1;
/// A byte of the length, then the nibble code ([`super::chat_compression`]).
pub const CHAT_NIBBLES: i32 = 2;
/// A byte of the length, then 115's word code.
pub const CHAT_WORDS: i32 = 3;
/// [`super::chat_cipher`]'s smart count, then the cipher.
pub const CHAT_CIPHER: i32 = 4;

pub fn stream_layout(family: Family) -> StreamLayout {
    let bubble = bubble_opcode(family);
    let modern = [191, 79, 234, 104, 48, 91, 99, 211, 255, 255, 255, bubble];
    let whole = |framing, view, opcodes, player_chat, npc_chat| StreamLayout {
        framing,
        view,
        opcodes,
        own_x_bits: 11,
        npc_index_bits: 12,
        npc_id_bits: 10,
        player_chat,
        npc_chat,
        max_scenery: -1,
        max_boundary: -1,
        max_item: -1,
    };
    match family {
        Family::Custom => whole(FRAMES_CUSTOM, VIEW_CUSTOM, modern, CHAT_LINE, CHAT_LINE),
        Family::R235 => whole(FRAMES_AUTHENTIC, VIEW_235, modern, CHAT_CIPHER, CHAT_CIPHER),
        Family::R38 => {
            let l = rev38::revision::layout();
            StreamLayout {
                framing: FRAMES_U16,
                view: VIEW_RETRO,
                opcodes: opcodes(
                    &l,
                    rev38::revision::REMOVE_WORLD_PLAYER,
                    rev38::revision::REMOVE_WORLD_NPC,
                    rev38::revision::UPDATE_PLAYERS_RETRO,
                    bubble,
                ),
                own_x_bits: l.own_x_bits,
                npc_index_bits: l.npc_index_bits,
                npc_id_bits: 8,
                player_chat: CHAT_TEXT,
                npc_chat: CHAT_TEXT,
                max_scenery: l.max_scenery,
                max_boundary: l.max_boundary,
                max_item: l.max_item,
            }
        }
        Family::R69 => authentic(FRAMES_U16, &rev69::revision::layout(), CHAT_TEXT, bubble),
        Family::R115 => authentic(FRAMES_AUTHENTIC, &rev177::Revision::R115.layout(), CHAT_WORDS, bubble),
        Family::R140 | Family::R177 => {
            authentic(FRAMES_AUTHENTIC, &rev177::Revision::of(family).layout(), CHAT_NIBBLES, bubble)
        }
        Family::R196 | Family::R198 | Family::R199 | Family::R201 | Family::R202 | Family::R203 => {
            authentic(FRAMES_AUTHENTIC, &rev203::Layout::of(rev203::Revision::of(family)), CHAT_NIBBLES, bubble)
        }
    }
}

/// The opcode a teleport bubble ([`TeleBubble`]) goes out to the family as; 255 for none sent.
fn bubble_opcode(family: Family) -> i32 {
    let bubble = Outbound::TeleBubble(TeleBubble { grab: false, dx: 0, dy: 0 });
    let op = if family == Family::R69 {
        rev69::revision::wire_of(bubble.opcode())
    } else {
        generator(family, None).opcode(&bubble)
    };
    if op < 0 { 255 } else { op }
}

fn authentic(framing: i32, l: &rev203::Layout, chat: i32, bubble: i32) -> StreamLayout {
    StreamLayout {
        framing,
        view: VIEW_AUTHENTIC,
        opcodes: opcodes(l, 255, 255, 255, bubble),
        own_x_bits: l.own_x_bits,
        npc_index_bits: l.npc_index_bits,
        npc_id_bits: l.npc_id_bits,
        player_chat: chat,
        npc_chat: if l.npc_chat_as_text { CHAT_TEXT } else { chat },
        max_scenery: l.max_scenery,
        max_boundary: l.max_boundary,
        max_item: l.max_item,
    }
}

fn opcodes(
    l: &rev203::Layout,
    remove_players: i32,
    remove_npcs: i32,
    retro_appearances: i32,
    bubble: i32,
) -> [i32; 12] {
    [
        l.player_coords,
        l.npc_coords,
        l.update_players,
        l.update_npc,
        l.scenery,
        l.boundaries,
        l.ground_items,
        l.clear_locations,
        remove_players,
        remove_npcs,
        retro_appearances,
        bubble,
    ]
}

/// The check of an ISAAC family's decoder (RSCProtocolDecoder.java:189-204): 235's or the 175 table above 204, then
/// each of 196 to 203 its own; none for a family it does not frame with ISAAC.
pub fn opcode_check(family: Family) -> Option<OpcodeCheck> {
    match family {
        Family::R235 => Some(OpcodeCheck::Rev235),
        Family::R196 | Family::R198 | Family::R199 | Family::R201 | Family::R202 | Family::R203 => {
            Some(OpcodeCheck::Rev203(rev203::Revision::of(family)))
        }
        _ => None,
    }
}
