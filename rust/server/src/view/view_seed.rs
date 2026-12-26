//! A map link's owner seed (docs/2026-11-24-world-map.md §7.5): what a player's client holds after the tick its
//! bytes follow, from the player's [`PlayerView`](super::PlayerView) and its panels' and screens' packets, and how
//! its stream reads, so the page can take the stream up from it. Game thread, at the tick's cleanup.
//! A deliberate deviation (design §2, D-map-link).
//!
//! Varints (`uv`) are unsigned LEB128, `zz` zigzag in one, `str` a varint length then UTF-8. Tiles past the viewer's
//! own are offsets from it.
//!
//! ```text
//! u8 format (3), uv version, u8 family (Family's ordinal), u8 view distance, u8 flags (1: a custom client's ground
//! items carry a noted byte)
//! the layout (codecs::StreamLayout): u8 framing, u8 view, u8 × 12 opcodes, u8 own x bits, u8 NPC index bits,
//!   u8 NPC id bits, u8 player chat code, u8 NPC chat code
//! self: uv index, uv x, uv y, u8 sprite, look
//! uv players, each: uv index, zz dx, zz dy, u8 sprite, u8 known (1 when the client was sent its appearance), look if
//!   known
//! uv NPCs, each: uv index (the client's), zz dx, zz dy, u8 sprite, uv id
//! uv ground items, each: zz dx, zz dy, uv id, u8 noted
//! uv scenery, each: zz dx, zz dy, uv id, u8 direction
//! uv boundaries, each: zz dx, zz dy, uv id, u8 direction
//! uv state opcodes, each: u8 the family's opcode, u8 the custom client's (the record's, Outbound::opcode) of a packet
//!   the client state reads (STATE) that the family is sent
//! uv state length, then that many bytes: the client state, the packets the client was sent for its panels and open
//!   screens, in the stream's framing, opcodes in the clear, as its outbox writes them
//! look: str name, u8 combat level, u8 skulled, u8 hits, u8 max hits, u8 sprites, uv each sprite (as the family sends
//!   them), u8 hair, u8 top, u8 trousers, u8 skin colour
//! ```
//!
//! The client state is encoded by the family's generator into a buffer of its own, never the player's outbox: the
//! client is sent nothing for it. The sleep screen goes without its word's image.

use super::local_players::UNKNOWN;
use super::local_set::LocalSet;
use super::view_updater::retro_rock;
use crate::fault::Fault;
use crate::login::skill_table::HITS;
use crate::model::{GameWorld, ObjectId, Player, PlayerId};
use crate::protocol::client_profile::{ClientProfile, Family};
use crate::protocol::codecs;
use crate::protocol::outbound::{Built, Outbound};
use crate::protocol::outbox::Outbox;
use crate::protocol::rev38;

pub const FORMAT: i32 = 3;

/// The packets the page's client state reads, by the custom client's opcode: logout, quests, duel items, trade
/// accept, trade confirm, duel rules, experience, bank, privacy, inventory, friend list, death, woken, private message
/// sent, small box, inventory slot, trade window, trade items, shop, ignores, tutorial, fatigue, black hole, party,
/// sleep, private message, inventory slot removed, trade closed, combat style, message, shop closed, kills, friend,
/// bank preset, equipment stats, stats, stat, trade's other accept, duel confirm, duel window, no logout, wrong sleep
/// word, bank closed, prayers, duel accept, big box, duel closed, ignore renamed, game settings, sleep fatigue,
/// option menu, bank slot, option menu closed, duel's other accept, equipment, equipment slot.
pub const STATE: [i32; 56] = [
    4, 5, 6, 15, 20, 30, 33, 42, 51, 53, 71, 83, 84, 87, 89, 90, 92, 97, 101, 109, 111, 114, 115, 116, 117, 120, 123,
    128, 129, 131, 137, 147, 149, 150, 153, 156, 159, 162, 172, 176, 183, 194, 203, 206, 210, 222, 225, 237, 240, 244,
    245, 249, 252, 253, 254, 255,
];

#[derive(Default)]
struct Seed {
    b: Vec<u8>,
}

/// `p`'s seed, its view as it stands and its client's `state`.
pub fn of(world: &GameWorld, p: PlayerId, state: &[Outbound]) -> Result<Vec<u8>, Fault> {
    let mut s = Seed::default();
    s.write(world, p);
    s.state(world, world.player(p), state)?;
    Ok(s.b)
}

fn within(max: i32, id: i32) -> bool {
    max < 0 || id <= max
}

impl Seed {
    /// The state opcodes the family is sent, and the state's packets as its outbox frames them.
    fn state(&mut self, world: &GameWorld, p: &Player, state: &[Outbound]) -> Result<(), Fault> {
        let f = p.profile.family;
        let g = codecs::generator(f, Some(world.image.clone()));
        let view = codecs::stream_layout(f).opcodes;
        let mut wires = [0; STATE.len()];
        let mut count = 0;
        let mut taken = [false; 256];
        for op in view {
            taken[op as usize] = op != 255;
        }
        for (i, &state_op) in STATE.iter().enumerate() {
            let wire = g.opcode(&Outbound::Built(Built { opcode: state_op, payload: Vec::new() }));
            wires[i] = wire;
            if wire < 0 {
                continue;
            }
            if taken[wire as usize] {
                return Err(Fault::illegal_state(format!(
                    "{} sends two packets as {wire}, the state's {state_op} one of them",
                    f.name()
                )));
            }
            taken[wire as usize] = true;
            count += 1;
        }
        self.uv(count);
        for (i, &state_op) in STATE.iter().enumerate() {
            if wires[i] >= 0 {
                self.u8(wires[i]).u8(state_op);
            }
        }
        let mut o = Outbox::new();
        o.plain(codecs::framing(f), g);
        for r in state {
            o.send(r)?;
        }
        let packets = o.take();
        self.uv(packets.len() as i64);
        self.b.extend_from_slice(&packets);
        Ok(())
    }

    fn write(&mut self, world: &GameWorld, id: PlayerId) {
        let p = world.player(id);
        let profile: &ClientProfile = &p.profile;
        let l = codecs::stream_layout(profile.family);
        let notes = profile.family == Family::Custom && world.config.bank.want_bank_notes;
        self.u8(FORMAT)
            .uv(i64::from(profile.version))
            .u8(profile.family.ordinal() as i32)
            .u8(world.config.client.view_distance)
            .u8(i32::from(notes));
        self.u8(l.framing).u8(l.view);
        for op in l.opcodes {
            self.u8(op);
        }
        self.u8(l.own_x_bits).u8(l.npc_index_bits).u8(l.npc_id_bits).u8(l.player_chat).u8(l.npc_chat);

        self.uv(i64::from(p.index.max(0))).uv(i64::from(p.mob.x)).uv(i64::from(p.mob.y)).u8(p.mob.sprite);
        self.look(world, p, p);

        let v = &p.view;
        let players = &v.players;
        self.uv(players.iter().count() as i64);
        for i in 0..players.size() {
            let Some(o) = players.get(i) else { continue };
            let o = world.player(o);
            let known = players.known_at(i) != UNKNOWN;
            self.uv(i64::from(players.index_at(i)))
                .zz(o.mob.x - p.mob.x)
                .zz(o.mob.y - p.mob.y)
                .u8(o.mob.sprite)
                .u8(i32::from(known));
            if known {
                self.look(world, p, o);
            }
        }

        let npcs = &v.npcs;
        self.uv(npcs.iter().count() as i64);
        for i in 0..npcs.size() {
            if let Some(o) = npcs.get(i) {
                let o = world.npc(o);
                self.uv(i64::from(profile.npc_index(npcs.index_at(i))))
                    .zz(o.mob.x - p.mob.x)
                    .zz(o.mob.y - p.mob.y)
                    .u8(o.mob.sprite)
                    .uv(i64::from(o.id));
            }
        }

        let shown = |g: crate::model::ItemId| within(l.max_item, world.ground.get(g).id);
        self.uv(v.items.iter().filter(|&g| shown(g)).count() as i64);
        for g in v.items.iter().filter(|&g| shown(g)) {
            let g = world.ground.get(g);
            self.zz(g.x - p.mob.x).zz(g.y - p.mob.y).uv(i64::from(g.id)).u8(i32::from(g.noted));
        }
        self.objects(world, p, &v.objects, l.max_scenery, true);
        self.objects(world, p, &v.walls, l.max_boundary, false);
    }

    fn objects(&mut self, world: &GameWorld, p: &Player, set: &LocalSet<ObjectId>, max: i32, scenery: bool) {
        // The id the client was sent the object by.
        let shown = |id: ObjectId| {
            let w = world.scenery_changes.get(id);
            if scenery { retro_rock(&p.profile, w) } else { w.id() }
        };
        self.uv(set.iter().filter(|&w| within(max, shown(w))).count() as i64);
        for id in set.iter().filter(|&w| within(max, shown(w))) {
            let w = world.scenery_changes.get(id);
            self.zz(w.x() - p.mob.x).zz(w.y() - p.mob.y).uv(i64::from(shown(id))).u8(w.direction());
        }
    }

    /// `a`'s look as `viewer`'s client is sent it.
    fn look(&mut self, world: &GameWorld, viewer: &Player, a: &Player) {
        let combat = super::combat_level(world, &a.max_level).unwrap_or(0);
        self.str(&a.username).u8(combat).u8(i32::from(a.skulled())).u8(a.level[HITS]).u8(a.max_level[HITS]);
        let f = viewer.profile.family;
        if a.mob.possessing.is_some() {
            self.u8(0);
        } else {
            self.u8(a.worn_items.len() as i32);
            for &w in &a.worn_items {
                self.uv(i64::from(match f {
                    Family::Custom => viewer.profile.worn(w) & 0xFFFF,
                    Family::R38 => rev38::view_generator::retro_appearance(w),
                    _ => viewer.profile.worn(w) & 0xFF,
                }));
            }
        }
        // The colours and sprites as the client was sent them, a deliberate deviation (design §2, U260).
        self.u8(ClientProfile::hair_colour(a.shown_hair_colour()))
            .u8(ClientProfile::clothing_colour(a.shown_top_colour()))
            .u8(ClientProfile::clothing_colour(a.shown_trouser_colour()))
            .u8(a.shown_skin_colour_to(&viewer.profile));
    }

    fn u8(&mut self, v: i32) -> &mut Seed {
        self.b.push(v as u8);
        self
    }

    fn uv(&mut self, v: i64) -> &mut Seed {
        let mut v = v as u64;
        while (v & !0x7F) != 0 {
            self.b.push(((v & 0x7F) | 0x80) as u8);
            v >>= 7;
        }
        self.b.push(v as u8);
        self
    }

    fn zz(&mut self, v: i32) -> &mut Seed {
        let l = i64::from(v);
        self.uv((l << 1) ^ (l >> 63))
    }

    fn str(&mut self, s: &str) -> &mut Seed {
        self.uv(s.len() as i64);
        self.b.extend_from_slice(s.as_bytes());
        self
    }
}
