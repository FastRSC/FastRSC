//! The retro view a client of 38 to 40 is given (`ClientProfile.retro_view`), as `GameStateUpdater` builds it for one
//! (GameStateUpdater.java:147-198, :303-382, :687-1043) and `Payload38Generator` writes the bytes and shorts it puts
//! in its lists (Payload38Generator.java:270-301). The NPC updates, scenery, boundaries, ground items and location
//! clears are 69's, the shared generator's under 38's map.
//!
//! - Each mob shown is a short of its index above 6 bits, its 5-bit x offset and the top bit of its y offset, then a
//!   byte of the y offset's low four bits and the sprite; an NPC then its id in a byte (:163-171, :330-345).
//! - The player updates are two packets: SEND_UPDATE_PLAYERS with the bubbles, chat, damage and projectiles, then
//!   SEND_UPDATE_PLAYERS_RETRO with the appearances (:693-699, :1036-1043). A chat line is type 1 whatever it is, a
//!   quest line "@que@" before it, its length in a byte, no icon (:786-795).
//! - An appearance is its player's index twice and username hash (:836-839), the worn sprites in their retro ids
//!   (`AppearanceRetroConverter`), the colours, the PK mode, the combat level and the skull (:993-1000).

use super::revision;
use crate::fault::Fault;
use crate::protocol::client_profile::ClientProfile;
use crate::protocol::encoded::Encoded;
use crate::protocol::outbox::Outbox;
use crate::protocol::player_update_frame::PlayerUpdateFrame;
use crate::protocol::rev203;
use crate::protocol::view_generator::{ChatLine, PlayerUpdates, ViewNpc, ViewPlayer, shown_skin};
use fastrsc_java::string as jstr;

// `AppearanceId` sprites a retro client is shown an invisible or invulnerable player in, before conversion.
const LEATHER_BOOTS: i32 = 12;
const ADAMANTITE_SQUARE_SHIELD: i32 = 102;
const WOODEN_SHIELD: i32 = 106;
const LEATHER_GLOVES: i32 = 47;
const LARGE_BLACK_HELMET: i32 = 19;
const DARKWIZARDS_ROBE: i32 = 83;
const BLACK_SKIRT: i32 = 89;
const COLOURED_PANTS: i32 = 3;
const FEMALE_BODY: i32 = 5;
const SILVER_NECKLACE: i32 = 80;

/// `AppearanceRetroConverter`'s map (AppearanceRetroConverter.java:12-154): each `AppearanceId` that has an
/// `AppearanceId38`, by pairs; any other converts to 0, `NOTHING` (:156-158).
const RETRO_PAIRS: [i32; 280] = [
    0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 16,
    17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24, 24, 25, 25, 26, 25, 27, 31, 28, 26, 29, 27, 30, 28, 31,
    29, 32, 30, 33, 31, 34, 30, 35, 32, 37, 33, 38, 34, 39, 35, 40, 36, 41, 37, 42, 37, 43, 38, 44, 39, 46, 40, 47, 41,
    48, 42, 49, 43, 50, 44, 51, 45, 52, 46, 53, 47, 55, 26, 56, 27, 57, 28, 58, 29, 59, 30, 60, 30, 61, 31, 62, 48, 63,
    49, 64, 50, 65, 51, 66, 51, 67, 49, 68, 49, 69, 50, 70, 52, 71, 53, 72, 54, 73, 55, 74, 56, 75, 56, 76, 19, 77, 57,
    78, 58, 79, 59, 80, 60, 81, 60, 82, 61, 83, 62, 84, 63, 85, 64, 88, 65, 89, 66, 90, 67, 91, 68, 92, 69, 93, 70, 94,
    71, 95, 72, 96, 73, 97, 73, 98, 74, 99, 75, 100, 76, 101, 77, 102, 78, 103, 78, 105, 79, 106, 79, 107, 80, 108, 81,
    109, 82, 110, 83, 111, 84, 112, 85, 113, 86, 114, 87, 116, 88, 117, 89, 118, 90, 119, 91, 120, 92, 121, 93, 123,
    94, 124, 95, 125, 96, 126, 97, 127, 98, 128, 99, 129, 100, 130, 101, 131, 102, 132, 103, 133, 104, 134, 105, 135,
    106, 136, 107, 137, 108, 138, 109, 139, 110, 140, 111, 141, 112, 142, 113, 143, 114, 144, 115, 181, 114, 225, 78,
    226, 51,
];

const RETRO: [i32; 256] = {
    let mut retro = [0; 256];
    let mut i = 0;
    while i < RETRO_PAIRS.len() {
        retro[RETRO_PAIRS[i] as usize] = RETRO_PAIRS[i + 1];
        i += 2;
    }
    retro
};

/// `AppearanceRetroConverter.convert` (AppearanceRetroConverter.java:156-158).
pub fn retro_appearance(id: i32) -> i32 {
    if id >= 0 && (id as usize) < RETRO.len() { RETRO[id as usize] } else { 0 }
}

pub struct ViewGenerator {
    shared: rev203::ViewGenerator,
    /// Per player: the appearance after its index, index and username hash.
    tails: Encoded,
    chats: Encoded,
    staff_chats: Encoded,
    frame: PlayerUpdateFrame,
}

/// What each step of a modern view answers.
const RETRO_VIEW: &str =
    "unreachable: a 38 view is retro, and the view updater takes its retro path before any modern step";

/// `DataConversions.getMobCoordOffset`: a byte, plus 64 when negative (DataConversions.java:398-404).
fn offset(d: i32) -> i32 {
    let mut o = d as i8;
    if o < 0 {
        o = o.wrapping_add(64);
    }
    i32::from(o)
}

/// A mob's entry (GameStateUpdater.java:163-170, :341-344): the index, the x offset and the top bit of the y offset.
fn position(o: &mut Outbox, index: i32, dx: i32, dy: i32, sprite: i32) {
    let x = offset(dx);
    let y = offset(dy);
    o.write_short(index << 6 | (x & 0x1F) << 1 | (y & 0x1F) >> 4).write_byte((y & 0xF) << 4 | sprite & 0xF);
}

impl Default for ViewGenerator {
    fn default() -> ViewGenerator {
        ViewGenerator::new()
    }
}

impl ViewGenerator {
    pub fn new() -> ViewGenerator {
        ViewGenerator {
            shared: rev203::ViewGenerator::new(revision::layout()),
            tails: Encoded::new(),
            chats: Encoded::new(),
            staff_chats: Encoded::new(),
            frame: PlayerUpdateFrame::new(),
        }
    }
}

/// A retro appearance entry (GameStateUpdater.java:836-839): the index twice, the username hash, the appearance.
fn appearance(
    tails: &mut Encoded,
    o: &mut Outbox,
    viewer: &dyn ViewPlayer,
    a: &dyn ViewPlayer,
    epoch: i32,
) -> Result<(), Fault> {
    if !tails.write_to(o, a.index(), epoch) {
        let from = o.position();
        o.write_short(a.index()).write_short(a.index()).write_long(a.username_hash());
        tail(o, a, viewer.profile())?;
        tails.keep(o, from, a.index(), epoch);
    }
    Ok(())
}

/// A chat entry (GameStateUpdater.java:722-802): muted chat is shown staff with "(Muted) " before it, and is nobody
/// else's; every line is type 1 to a retro client, a quest line with "@que@" before it (:786-794).
fn chat(o: &mut Outbox, s: &dyn ViewPlayer, line: ChatLine<'_>, staff: bool) {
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
        let shown = if r#type == 6 { format!("@que@{message}") } else { message };
        o.write_short(s.index()).write_byte(1).write_byte(jstr::length(&shown) as i32).write(shown.as_bytes());
    }
}

/// The appearance after the hash (GameStateUpdater.java:871-1000): an invisible or invulnerable player in 11 sprites
/// of the era's (:876-959), else the worn sprites (:977-984), each converted; the colours, the skin within the
/// player's own client's limit; the PK mode as `getPkMode` reads the cache (Player.java:558-560), the combat level
/// and the skull. `writeAppearanceByte(b, 38)` lets every byte through, its limit, `AppearanceId.SCORPION`'s 144
/// (AppearanceId.java:326-329), being above any signed byte (PacketBuilder.java:326-333).
fn tail(o: &mut Outbox, a: &dyn ViewPlayer, viewer: &ClientProfile) -> Result<(), Fault> {
    let invisible = a.cache_bool("invisible", false);
    let invulnerable = a.cache_bool("invulnerable", false);
    let worn = a.worn_items();
    if a.possessing() {
        // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
        o.write_byte(0);
    } else if invisible || invulnerable {
        let boots = if worn[9] == 0 { LEATHER_BOOTS } else { worn[9] };
        let mut shield = 0;
        if invulnerable {
            shield = if worn[3] == ADAMANTITE_SQUARE_SHIELD { WOODEN_SHIELD } else { ADAMANTITE_SQUARE_SHIELD };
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
            body = DARKWIZARDS_ROBE;
            legs = BLACK_SKIRT;
            pants = COLOURED_PANTS;
            shirt = FEMALE_BODY;
            gloves = LEATHER_GLOVES;
            amulet = SILVER_NECKLACE;
        }
        o.write_byte(11);
        for sprite in [head, shirt, pants, shield, worn[4], hat, body, legs, gloves, boots, amulet] {
            o.write_byte(retro_appearance(sprite));
        }
    } else {
        o.write_byte(worn.len() as i32);
        for w in worn {
            o.write_byte(retro_appearance(*w));
        }
    }
    // Colours the client lacks are sent as ones it has, a deliberate deviation (design §2, U260).
    o.write_byte(ClientProfile::hair_colour(a.shown_hair_colour()))
        .write_byte(ClientProfile::clothing_colour(a.shown_top_colour()))
        .write_byte(ClientProfile::clothing_colour(a.shown_trouser_colour()))
        .write_byte(shown_skin(a, viewer));
    // A pk_mode that is not an Integer, as a staff member's ::setcache stores it (a Long, a Boolean, or a String that is
    // no number), is sent as 0 (docs/unbuilt.md B10).
    o.write_byte(a.cache_int("pk_mode", 0)).write_byte(a.combat_level()?).write_byte(if a.skulled() { 1 } else { 0 });
    Ok(())
}

impl crate::protocol::view_generator::ViewGenerator for ViewGenerator {
    fn appearance_keepalive(&mut self, o: &mut Outbox) {
        self.shared.appearance_keepalive(o);
    }

    /// Never called: the view is retro, [`ViewGenerator::retro_players_begin`].
    fn players_begin(&mut self, _o: &mut Outbox, _x: i32, _y: i32, _sprite: i32, _known: i32) {
        panic!("{RETRO_VIEW}");
    }

    /// The viewer's index, tile and sprite (GameStateUpdater.java:311-314).
    fn retro_players_begin(&mut self, o: &mut Outbox, index: i32, x: i32, y: i32, sprite: i32) -> Result<(), Fault> {
        o.begin(revision::wire_of(191));
        o.write_short(index).write_short(x).write_short(y).write_byte(sprite);
        Ok(())
    }

    /// A player shown, kept or new (GameStateUpdater.java:340-345, :368-373).
    fn player_added(&mut self, o: &mut Outbox, _viewer: &dyn ViewPlayer, index: i32, dx: i32, dy: i32, sprite: i32) {
        position(o, index, dx, dy, sprite);
    }

    /// No count of the NPCs known (GameStateUpdater.java:150-198).
    fn npcs_begin(&mut self, o: &mut Outbox, _known: i32) {
        o.begin(revision::wire_of(79));
    }

    /// An NPC shown, kept or new, and its id in a byte (GameStateUpdater.java:163-171, :183-191).
    fn npc_added(&mut self, o: &mut Outbox, index: i32, dx: i32, dy: i32, sprite: i32, id: i32) {
        position(o, index, dx, dy, sprite);
        o.write_byte(id);
    }

    fn kept(&mut self, _o: &mut Outbox) {
        panic!("{RETRO_VIEW}");
    }

    fn moved(&mut self, _o: &mut Outbox, _sprite: i32) {
        panic!("{RETRO_VIEW}");
    }

    fn turned(&mut self, _o: &mut Outbox, _sprite: i32) {
        panic!("{RETRO_VIEW}");
    }

    fn removed(&mut self, _o: &mut Outbox) {
        panic!("{RETRO_VIEW}");
    }

    fn mobs_end(&mut self, o: &mut Outbox) {
        o.end();
    }

    /// Each index in a short (Payload38Generator.java:355-361).
    fn mobs_cleared(&mut self, o: &mut Outbox, npcs: bool, indices: &[i32]) -> Result<(), Fault> {
        o.begin(if npcs { revision::REMOVE_WORLD_NPC } else { revision::REMOVE_WORLD_PLAYER });
        for index in indices {
            o.write_short(*index);
        }
        o.end();
        Ok(())
    }

    /// SEND_UPDATE_PLAYERS_RETRO with the appearances, when there is one (:697-699, :1041-1043), then
    /// SEND_UPDATE_PLAYERS with every other update, counted, when there is one (:694-696, :1038-1040); a muted line a
    /// non-staff viewer is never sent is counted all the same (:799). The appearances' packet goes first, as every
    /// authentic client is sent its appearances first, a deliberate deviation (design §2, U103). Each packet stays
    /// within the client's buffer, the appearances past it waiting, a deliberate deviation (design §2, U101).
    fn player_updates<'a>(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        u: &mut PlayerUpdates<'a>,
        epoch: i32,
    ) -> Result<(), Fault> {
        let limit = viewer.profile().max_packet_length;
        let Self { tails, chats, staff_chats, frame: f, .. } = self;
        if !u.appearances.is_empty() {
            f.begin(o, revision::UPDATE_PLAYERS_RETRO, limit);
            f.appearances(o, viewer, u, epoch, 0, &mut |o, viewer, a, epoch| appearance(tails, o, viewer, a, epoch))?;
            f.end(o);
        }
        if u.count() - u.appearances.len() > 0 {
            f.begin(o, revision::wire_of(234), limit);
            for b in &u.bubbles {
                f.mark(o);
                o.write_short(b.index()).write_byte(0).write_short(b.action_bubble());
                f.entry(o);
            }
            let staff = viewer.has_elevated_privileges();
            let chat_cache = if staff { staff_chats } else { chats };
            for (i, s) in u.chats.iter().enumerate() {
                f.mark(o);
                if let Some(line) = u.waited(i) {
                    // A line that waited for room over the viewer's mobs, not the speaker's now: a deliberate deviation (design §2, U256).
                    chat(o, *s, line, staff);
                } else if !chat_cache.write_to(o, s.index(), epoch) {
                    let from = o.position();
                    chat(o, *s, s.chat(), staff);
                    chat_cache.keep(o, from, s.index(), epoch);
                }
                f.entry(o);
            }
            for d in &u.damages {
                f.mark(o);
                o.write_short(d.index())
                    .write_byte(2)
                    .write_byte(d.damage_update())
                    .write_byte(d.level(3))
                    .write_byte(d.max_level(3));
                f.entry(o);
            }
            for shot in &u.projectiles {
                f.mark(o);
                let victim = shot.victim;
                o.write_short(shot.caster)
                    .write_byte(if victim.npc { 3 } else { 4 })
                    .write_short(shot.kind)
                    .write_short(victim.index);
                f.entry(o);
            }
            f.end(o);
        }
        Ok(())
    }

    fn npc_updates(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        chats: &[&dyn ViewNpc],
        waited: &[Option<ChatLine<'_>>],
        damaged: &[&dyn ViewNpc],
        projectiles: &[&dyn ViewNpc],
        epoch: i32,
    ) -> Result<(), Fault> {
        self.shared.npc_updates(o, viewer, chats, waited, damaged, projectiles, epoch)
    }

    fn scenery_begin(&mut self, o: &mut Outbox) {
        self.shared.scenery_begin(o);
    }

    fn scenery_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32) {
        self.shared.scenery_added(o, id, dx, dy, direction);
    }

    fn scenery_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, direction: i32) {
        self.shared.scenery_removed(o, dx, dy, direction);
    }

    fn boundaries_begin(&mut self, o: &mut Outbox) {
        self.shared.boundaries_begin(o);
    }

    fn boundary_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32) {
        self.shared.boundary_added(o, id, dx, dy, direction);
    }

    fn boundary_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, direction: i32) -> bool {
        self.shared.boundary_removed(o, dx, dy, direction)
    }

    fn items_begin(&mut self, o: &mut Outbox) {
        self.shared.items_begin(o);
    }

    fn item_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool) {
        self.shared.item_added(o, id, dx, dy, noted);
    }

    fn item_removed(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool) {
        self.shared.item_removed(o, id, dx, dy, noted);
    }

    fn item_out_of_range(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool) {
        self.shared.item_out_of_range(o, id, dx, dy, noted);
    }

    fn handler_end(&mut self, o: &mut Outbox, changed: bool) {
        self.shared.handler_end(o, changed);
    }

    fn clears_begin(&mut self, o: &mut Outbox) {
        self.shared.clears_begin(o);
    }

    fn clear(&mut self, o: &mut Outbox, dx: i32, dy: i32) {
        self.shared.clear(o, dx, dy);
    }

    fn clears_end(&mut self, o: &mut Outbox) {
        self.shared.clears_end(o);
    }
}
