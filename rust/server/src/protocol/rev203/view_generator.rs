//! The view updates as `GameStateUpdater` builds them for a client of 69 to 204 and its generator packs them
//! (Payload203Generator.java:590-664, Payload177Generator.java:583-656), under each family's [`Layout`]. As for 235:
//! 5-bit mob offsets, the authentic appearance layout, scenery without directions, no boundary removals, no noted
//! byte. Unlike it, for versions 61 to 204: an added player's known-player bit (GameStateUpdater.java:441-443), each
//! appearance named by its username hash (:855-857), and chat in the family's code after its length, with no icon
//! (:787-797). As 235's, its player updates send every appearance first (design §2, U103), and an appearance's tail
//! and a chat entry are encoded once an epoch.

use super::revision::Revision;
use crate::fault::Fault;
use crate::protocol::chat_compression;
use crate::protocol::client_profile::ClientProfile;
use crate::protocol::encoded::Encoded;
use crate::protocol::outbox::Outbox;
use crate::protocol::player_update_frame::PlayerUpdateFrame;
use crate::protocol::view_generator::{ChatLine, PlayerUpdates, ViewNpc, ViewPlayer, shown_skin};
use fastrsc_java::string as jstr;

/// The chat code an `RSCString` is written in.
pub type ChatCode = fn(&str) -> Result<Vec<u8>, Fault>;

/// What a family's view packets differ by: their opcodes; the viewer's own position's width in bits, x then y two
/// more (GameStateUpdater.java:386-393); an added NPC's index and id widths (:266-276); the chat code an `RSCString`
/// is written in, or none for the text ([`Layout::write_chat`]); NPC chat as its length and text,
/// `ActionSender.isRetroClient`'s (GameStateUpdater.java:516-518); and the highest scenery, boundary and item ids the
/// generator writes, -1 for any (Payload38Generator.java:303-345).
#[derive(Clone, Debug)]
pub struct Layout {
    pub player_coords: i32,
    pub npc_coords: i32,
    pub update_players: i32,
    pub update_npc: i32,
    pub scenery: i32,
    pub boundaries: i32,
    pub ground_items: i32,
    pub clear_locations: i32,
    pub own_x_bits: i32,
    pub npc_index_bits: i32,
    pub npc_id_bits: i32,
    pub chat: Option<ChatCode>,
    pub npc_chat_as_text: bool,
    pub max_scenery: i32,
    pub max_boundary: i32,
    pub max_item: i32,
}

impl Layout {
    /// 196 to 203's, under the family's map.
    pub fn of(r: Revision) -> Layout {
        Layout {
            player_coords: r.player_coords(),
            npc_coords: r.npc_coords(),
            update_players: r.update_players(),
            update_npc: r.update_npc(),
            scenery: r.scenery(),
            boundaries: r.boundaries(),
            ground_items: r.ground_items(),
            clear_locations: r.clear_locations(),
            own_x_bits: 11,
            npc_index_bits: 12,
            npc_id_bits: 10,
            chat: Some(chat_compression::compress),
            npc_chat_as_text: false,
            max_scenery: -1,
            max_boundary: -1,
            max_item: -1,
        }
    }

    /// An `RSCString`: its code's length, then the code. With no code, the text
    /// after its length, as an NPC's chat is (GameStateUpdater.java:516-518). A 69 client's player chat is written
    /// with its text, a deliberate deviation (design §2, U49).
    pub fn write_chat(&self, o: &mut Outbox, message: &str) -> Result<(), Fault> {
        let Some(chat) = self.chat else {
            text(o, message);
            return Ok(());
        };
        let b = chat(message)?;
        o.write_byte(b.len() as i32).write(&b);
        Ok(())
    }
}

/// `(byte) length()` then `writeNonTerminatedString` (GameStateUpdater.java:516-518, PacketBuilder.java:315-317).
fn text(o: &mut Outbox, message: &str) {
    o.write_byte(jstr::length(message) as i32).write(message.as_bytes());
}

// `AppearanceId` sprites an authentic client is shown an invisible or invulnerable player in (AppearanceId.java).
const SHADOW_WARRIOR_BOOTS: i32 = 227;
const DRAGON_SQUARE_SHIELD: i32 = 225;
const RUNE_SQUARE_SHIELD: i32 = 103;
const LEATHER_GLOVES: i32 = 47;
const LARGE_BLACK_HELMET: i32 = 19;
const SHADOW_WARRIOR_ROBE: i32 = 228;
const SHADOW_WARRIOR_SKIRT: i32 = 159;
const COLOURED_PANTS: i32 = 3;
const FEMALE_BODY: i32 = 5;
const ICE_GLOVES: i32 = 156;
const PENDANT_OF_LUCIEN: i32 = 172;

pub struct ViewGenerator {
    layout: Layout,
    /// Per player: the appearance after its username hash.
    tails: Encoded,
    chats: Encoded,
    staff_chats: Encoded,
    npc_chats: Encoded,
    frame: PlayerUpdateFrame,
    npc_frame: PlayerUpdateFrame,
}

/// `DataConversions.getMobCoordOffset`: a byte, plus 64 when negative (DataConversions.java:398-404).
fn offset(d: i32) -> i32 {
    let mut o = d as i8;
    if o < 0 {
        o = o.wrapping_add(64);
    }
    i32::from(o)
}

impl ViewGenerator {
    pub fn of(revision: Revision) -> ViewGenerator {
        ViewGenerator::new(Layout::of(revision))
    }

    pub fn new(layout: Layout) -> ViewGenerator {
        ViewGenerator {
            layout,
            tails: Encoded::new(),
            chats: Encoded::new(),
            staff_chats: Encoded::new(),
            npc_chats: Encoded::new(),
            frame: PlayerUpdateFrame::new(),
            npc_frame: PlayerUpdateFrame::new(),
        }
    }

    /// Whether the generator writes an item of `id`: 38 and 69's skip one past 306 (Payload69Generator.java:357-360).
    fn writes(&self, id: i32) -> bool {
        self.layout.max_item < 0 || (id & 0x7FFF) <= self.layout.max_item
    }
}

/// An appearance entry (GameStateUpdater.java:831-1023).
fn appearance(
    tails: &mut Encoded,
    o: &mut Outbox,
    viewer: &dyn ViewPlayer,
    a: &dyn ViewPlayer,
    epoch: i32,
) -> Result<(), Fault> {
    o.write_short(a.index()).write_byte(5).write_short(viewer.appearance_id()).write_long(a.username_hash());
    if !tails.write_to(o, a.index(), epoch) {
        let from = o.position();
        tail(o, a, viewer.profile())?;
        tails.keep(o, from, a.index(), epoch);
    }
    Ok(())
}

/// A chat entry (GameStateUpdater.java:722-802): muted chat is shown staff with "(Muted) " before it as public or
/// quest chat, and is nobody else's; no icon outside 233 to 235 (:787).
fn chat(layout: &Layout, o: &mut Outbox, s: &dyn ViewPlayer, line: ChatLine<'_>, staff: bool) -> Result<(), Fault> {
    let tutorial_player = s.in_bounds(190, 720, 240, 770) && !s.has_elevated_privileges();
    let muted = line.muted;
    let recipient = line.recipient;
    let mut r#type = match recipient {
        None => {
            if tutorial_player || muted {
                7
            } else {
                1
            }
        }
        Some(recipient) => {
            if !recipient.npc && (tutorial_player || muted) {
                7
            } else {
                6
            }
        }
    };
    let mut message = line.message.to_string();
    if r#type == 7 && staff {
        message = format!("(Muted) {message}");
        r#type = if recipient.is_none() { 1 } else { 6 };
    }
    if r#type != 7 {
        o.write_short(s.index()).write_byte(r#type);
        layout.write_chat(o, &message)?;
    }
    Ok(())
}

/// The appearance after the username hash (GameStateUpdater.java:866-1008), as 235's.
fn tail(o: &mut Outbox, a: &dyn ViewPlayer, viewer: &ClientProfile) -> Result<(), Fault> {
    let invisible = a.cache_bool("invisible", false);
    let invulnerable = a.cache_bool("invulnerable", false);
    let worn = a.worn_items();
    if a.possessing() {
        // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
        o.write_byte(0);
    } else if invisible || invulnerable {
        let boots = if worn[9] == 0 { SHADOW_WARRIOR_BOOTS } else { worn[9] };
        let mut shield = 0;
        if invulnerable {
            shield = if worn[3] == DRAGON_SQUARE_SHIELD { RUNE_SQUARE_SHIELD } else { DRAGON_SQUARE_SHIELD };
        }
        let mut gloves = if worn[8] == 0 && worn[4] != 0 { LEATHER_GLOVES } else { worn[8] };
        let mut head = 0;
        let mut hat = 0;
        let mut body = 0;
        let mut legs = 0;
        let mut pants = 0;
        let mut shirt = 0;
        let mut amulet = worn[10];
        if !invisible {
            head = worn[0];
            if worn[5] == 0 {
                hat = LARGE_BLACK_HELMET;
                head = 0;
            } else {
                hat = worn[5];
            }
            body = SHADOW_WARRIOR_ROBE;
            legs = SHADOW_WARRIOR_SKIRT;
            pants = COLOURED_PANTS;
            shirt = FEMALE_BODY;
            gloves = ICE_GLOVES;
            amulet = PENDANT_OF_LUCIEN;
        }
        o.write_byte(11);
        for sprite in [head, shirt, pants, shield, worn[4], hat, body, legs, gloves, boots, amulet] {
            o.write_byte(viewer.worn(sprite) & 0xFF);
        }
    } else {
        o.write_byte(worn.len() as i32);
        for w in worn {
            o.write_byte(viewer.worn(*w) & 0xFF);
        }
    }
    // Colours and worn sprites the client lacks are sent as ones it has, a deliberate deviation (design §2, U260).
    o.write_byte(ClientProfile::hair_colour(a.shown_hair_colour()))
        .write_byte(ClientProfile::clothing_colour(a.shown_top_colour()))
        .write_byte(ClientProfile::clothing_colour(a.shown_trouser_colour()))
        .write_byte(shown_skin(a, viewer));
    o.write_byte(a.combat_level()?).write_byte(if a.skulled() { 1 } else { 0 });
    Ok(())
}

impl crate::protocol::view_generator::ViewGenerator for ViewGenerator {
    /// SEND_APPEARANCE_KEEPALIVE is none of these families' (GameStateUpdater.java:63-76).
    fn appearance_keepalive(&mut self, _o: &mut Outbox) {}

    fn players_begin(&mut self, o: &mut Outbox, x: i32, y: i32, sprite: i32, known: i32) {
        o.begin(self.layout.player_coords);
        o.start_bits();
        o.write_bits(x, self.layout.own_x_bits as u32)
            .write_bits(y, (self.layout.own_x_bits + 2) as u32)
            .write_bits(sprite, 4)
            .write_bits(known, 8);
    }

    /// And whether the viewer's client said it knows the player (GameStateUpdater.java:441-443, Player.java:4096-4103).
    fn player_added(&mut self, o: &mut Outbox, viewer: &dyn ViewPlayer, index: i32, dx: i32, dy: i32, sprite: i32) {
        o.write_bits(index, 11)
            .write_bits(offset(dx), 5)
            .write_bits(offset(dy), 5)
            .write_bits(sprite, 4)
            .write_bits(if viewer.known_player(index) { 1 } else { 0 }, 1);
    }

    fn npcs_begin(&mut self, o: &mut Outbox, known: i32) {
        o.begin(self.layout.npc_coords);
        o.start_bits();
        o.write_bits(known, 8);
    }

    fn npc_added(&mut self, o: &mut Outbox, index: i32, dx: i32, dy: i32, sprite: i32, id: i32) {
        o.write_bits(index, self.layout.npc_index_bits as u32)
            .write_bits(offset(dx), 5)
            .write_bits(offset(dy), 5)
            .write_bits(sprite, 4)
            .write_bits(id, self.layout.npc_id_bits as u32);
    }

    fn kept(&mut self, o: &mut Outbox) {
        o.write_bits(0, 1);
    }

    fn moved(&mut self, o: &mut Outbox, sprite: i32) {
        o.write_bits(2 << 3 | sprite & 7, 5);
    }

    fn turned(&mut self, o: &mut Outbox, sprite: i32) {
        o.write_bits(3 << 4 | sprite & 15, 6);
    }

    fn removed(&mut self, o: &mut Outbox) {
        o.write_bits(15, 4);
    }

    fn mobs_end(&mut self, o: &mut Outbox) {
        o.finish_bits();
        o.end();
    }

    /// SEND_UPDATE_PLAYERS (`issuePlayerAppearanceUpdatePacket`, GameStateUpdater.java:677-1043). The count is every
    /// update in the packet, a muted line a non-staff viewer is never sent included (:799). Each appearance carries
    /// the viewer's appearance id, not its player's (:856), then its player's username hash. Every appearance goes
    /// before every other update, as Jagex's server sent them, a deliberate deviation (design §2, U103); the others
    /// follow, grouped by type. The packet stays within the client's buffer,
    /// and the appearances past it wait for a later tick, a deliberate deviation (design §2, U101).
    fn player_updates<'a>(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        u: &mut PlayerUpdates<'a>,
        epoch: i32,
    ) -> Result<(), Fault> {
        let Self { layout, tails, chats, staff_chats, frame: f, .. } = self;
        f.events();
        for b in &u.bubbles {
            f.events_mut().write_short(b.index()).write_byte(0).write_short(b.action_bubble());
            f.event_end();
        }
        let staff = viewer.has_elevated_privileges();
        let chat_cache = if staff { staff_chats } else { chats };
        for (i, s) in u.chats.iter().enumerate() {
            let e = f.events_mut();
            if let Some(line) = u.waited(i) {
                // A line that waited for room over the viewer's mobs, not the speaker's now: a deliberate deviation (design §2, U256).
                chat(layout, e, *s, line, staff)?;
            } else if !chat_cache.write_to(e, s.index(), epoch) {
                let from = e.position();
                chat(layout, e, *s, s.chat(), staff)?;
                chat_cache.keep(e, from, s.index(), epoch);
            }
            f.event_end();
        }
        for d in &u.damages {
            f.events_mut()
                .write_short(d.index())
                .write_byte(2)
                .write_byte(d.damage_update())
                .write_byte(d.level(3))
                .write_byte(d.max_level(3));
            f.event_end();
        }
        for shot in &u.projectiles {
            let victim = shot.victim;
            f.events_mut()
                .write_short(shot.caster)
                .write_byte(if victim.npc { 3 } else { 4 })
                .write_short(shot.kind)
                .write_short(victim.index);
            f.event_end();
        }
        f.begin(o, layout.update_players, viewer.profile().max_packet_length);
        let reserve = f.events_length();
        f.appearances(o, viewer, u, epoch, reserve, &mut |o, viewer, a, epoch| appearance(tails, o, viewer, a, epoch))?;
        f.append_events(o);
        f.end(o);
        Ok(())
    }

    /// Chat (type 1, with whom it speaks to, the line coded after its length), then damage (type 2), as 235's
    /// (:508-531).
    fn npc_updates(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        chats: &[&dyn ViewNpc],
        waited: &[Option<ChatLine<'_>>],
        damaged: &[&dyn ViewNpc],
        _projectiles: &[&dyn ViewNpc],
        epoch: i32,
    ) -> Result<(), Fault> {
        let count = chats.len() + damaged.len();
        if count == 0 {
            return Ok(());
        }
        // An update past the client's buffer goes on in another, a deliberate deviation (design §2, U258).
        let f = &mut self.npc_frame;
        f.begin(o, self.layout.update_npc, viewer.profile().max_packet_length);
        for (i, n) in chats.iter().enumerate() {
            f.mark(o);
            o.write_short(viewer.profile().npc_index(n.index())).write_byte(1);
            let w = waited.get(i).copied().flatten();
            let line = w.unwrap_or_else(|| n.chat());
            o.write_short(match line.recipient {
                None => -1,
                Some(recipient) => recipient.index,
            });
            if w.is_some() {
                // A line that waited for room over the viewer's mobs: a deliberate deviation (design §2, U256).
                if self.layout.npc_chat_as_text {
                    text(o, line.message);
                } else {
                    self.layout.write_chat(o, line.message)?;
                }
            } else if !self.npc_chats.write_to(o, n.index(), epoch) {
                let from = o.position();
                if self.layout.npc_chat_as_text {
                    text(o, line.message);
                } else {
                    self.layout.write_chat(o, line.message)?;
                }
                self.npc_chats.keep(o, from, n.index(), epoch);
            }
            f.entry(o);
        }
        for n in damaged {
            f.mark(o);
            o.write_short(viewer.profile().npc_index(n.index()))
                .write_byte(2)
                .write_byte(n.damage_update())
                .write_byte(n.hits())
                .write_byte(n.max_hits());
            f.entry(o);
        }
        f.end(o);
        Ok(())
    }

    fn scenery_begin(&mut self, o: &mut Outbox) {
        o.begin(self.layout.scenery);
    }

    fn scenery_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _direction: i32) {
        if self.layout.max_scenery < 0 || id <= self.layout.max_scenery {
            o.write_short(id).write_byte(dx).write_byte(dy);
        }
    }

    fn scenery_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, _direction: i32) {
        o.write_short(60000).write_byte(dx).write_byte(dy);
    }

    fn boundaries_begin(&mut self, o: &mut Outbox) {
        o.begin(self.layout.boundaries);
    }

    fn boundary_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32) {
        if self.layout.max_boundary < 0 || id <= self.layout.max_boundary {
            o.write_short(id).write_byte(dx).write_byte(dy).write_byte(direction);
        }
    }

    /// Never sent, nor counted a change (GameStateUpdater.java:1186-1221).
    fn boundary_removed(&mut self, _o: &mut Outbox, _dx: i32, _dy: i32, _direction: i32) -> bool {
        false
    }

    fn items_begin(&mut self, o: &mut Outbox) {
        o.begin(self.layout.ground_items);
    }

    fn item_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _noted: bool) {
        if self.writes(id) {
            o.write_short(id).write_byte(dx).write_byte(dy);
        }
    }

    fn item_removed(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _noted: bool) {
        if self.writes(id.wrapping_add(32768)) {
            o.write_short(id.wrapping_add(32768)).write_byte(dx).write_byte(dy);
        }
    }

    fn item_out_of_range(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _noted: bool) {
        if self.writes(id) {
            o.write_byte(255).write_byte(dx).write_byte(dy);
        }
    }

    fn handler_end(&mut self, o: &mut Outbox, changed: bool) {
        if changed {
            o.end();
        } else {
            o.cancel();
        }
    }

    fn clears_begin(&mut self, o: &mut Outbox) {
        o.begin(self.layout.clear_locations);
    }

    fn clear(&mut self, o: &mut Outbox, dx: i32, dy: i32) {
        o.write_short(dx).write_short(dy);
    }

    fn clears_end(&mut self, o: &mut Outbox) {
        o.end();
    }
}
