//! The view updates as `GameStateUpdater` builds them for a 235 client and `Payload235Generator` packs them
//! (generators/impl/Payload235Generator.java): 5-bit mob offsets (GameStateUpdater.java:269-271, :437-439), enciphered
//! chat, the authentic appearance layout, no NPC projectiles, scenery without directions, no boundary removals, no
//! noted byte. Its player updates send every appearance first (design §2, U103), then upstream's grouping by type
//! (catalogue P3 and P5 in docs/authentic-replays.md §8). An appearance's tail and a chat entry are each the same for
//! every viewer, or for every staff and every other viewer, so each is encoded once an epoch.

use crate::fault::Fault;
use crate::protocol::chat_cipher;
use crate::protocol::client_profile::ClientProfile;
use crate::protocol::encoded::Encoded;
use crate::protocol::outbox::Outbox;
use crate::protocol::player_update_frame::PlayerUpdateFrame;
use crate::protocol::view_generator::{ChatLine, PlayerUpdates, ViewNpc, ViewPlayer, shown_skin};

/// `AppearanceId` sprites an authentic client is shown an invisible or invulnerable player in (AppearanceId.java).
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

#[derive(Default)]
pub struct ViewGenerator {
    /// Per player: the username zero-quoted, twice.
    names: Encoded,
    /// Per player: the appearance after its usernames.
    tails: Encoded,
    chats: Encoded,
    staff_chats: Encoded,
    npc_chats: Encoded,
    frame: PlayerUpdateFrame,
    npc_frame: PlayerUpdateFrame,
}

impl ViewGenerator {
    pub fn new() -> ViewGenerator {
        ViewGenerator::default()
    }
}

/// `DataConversions.getMobCoordOffset`: a byte, plus 64 when negative (DataConversions.java:398-404).
fn offset(d: i32) -> i32 {
    let mut o = d as i8;
    if o < 0 {
        o = o.wrapping_add(64);
    }
    i32::from(o)
}

impl crate::protocol::view_generator::ViewGenerator for ViewGenerator {
    fn appearance_keepalive(&mut self, o: &mut Outbox) {
        o.begin(213);
        o.end();
    }

    fn players_begin(&mut self, o: &mut Outbox, x: i32, y: i32, sprite: i32, known: i32) {
        o.begin(191);
        o.start_bits();
        o.write_bits(x, 11).write_bits(y, 13).write_bits(sprite, 4).write_bits(known, 8);
    }

    fn player_added(&mut self, o: &mut Outbox, _viewer: &dyn ViewPlayer, index: i32, dx: i32, dy: i32, sprite: i32) {
        o.write_bits(index, 11).write_bits(offset(dx), 5).write_bits(offset(dy), 5).write_bits(sprite, 4);
    }

    fn npcs_begin(&mut self, o: &mut Outbox, known: i32) {
        o.begin(79);
        o.start_bits();
        o.write_bits(known, 8);
    }

    fn npc_added(&mut self, o: &mut Outbox, index: i32, dx: i32, dy: i32, sprite: i32, id: i32) {
        o.write_bits(index, 12)
            .write_bits(offset(dx), 5)
            .write_bits(offset(dy), 5)
            .write_bits(sprite, 4)
            .write_bits(id, 10);
    }

    fn kept(&mut self, o: &mut Outbox) {
        o.write_bits(0, 1);
    }

    fn moved(&mut self, o: &mut Outbox, sprite: i32) {
        o.write_bits((2 << 3) | (sprite & 7), 5);
    }

    fn turned(&mut self, o: &mut Outbox, sprite: i32) {
        o.write_bits((3 << 4) | (sprite & 15), 6);
    }

    fn removed(&mut self, o: &mut Outbox) {
        o.write_bits(15, 4);
    }

    fn mobs_end(&mut self, o: &mut Outbox) {
        o.finish_bits();
        o.end();
    }

    /// 234 (`issuePlayerAppearanceUpdatePacket`, GameStateUpdater.java:677-1043). The count is every update in the
    /// packet, a muted line a non-staff viewer is never sent included (:799). Chat is enciphered, with the sender's
    /// authentic icon but for quest chat. Each appearance carries the viewer's appearance id, not its player's (:844,
    /// catalogue P4), its username twice, each worn sprite a byte (`writeAppearanceByte`, which lets every byte
    /// through at 235's limit of 229), and no clan, state or icon after the skull. No party hits.
    ///
    /// Every appearance goes before every other update, as Jagex's server sent them, a deliberate deviation (design §2, U103),
    /// so a player who comes into view as it speaks is named on a 235 client, which names a speaker from its appearance
    /// (docs/real-client.md §4.2). The other updates keep their grouping by type after them (catalogue P3). The packet
    /// stays within the client's 5,000 bytes, and the appearances past it wait for a later tick,
    /// a deliberate deviation (design §2, U101). Every second name is whole, a deliberate deviation (design §2, U102).
    fn player_updates<'a>(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        u: &mut PlayerUpdates<'a>,
        epoch: i32,
    ) -> Result<(), Fault> {
        let Self { names, tails, chats, staff_chats, frame: f, .. } = self;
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
                chat(e, *s, line, staff)?;
            } else if !chat_cache.write_to(e, s.index(), epoch) {
                let from = e.position();
                chat(e, *s, s.chat(), staff)?;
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
        f.begin(o, 234, viewer.profile().max_packet_length);
        let reserve = f.events_length();
        f.appearances(o, viewer, u, epoch, reserve, &mut |o, viewer, a, epoch| {
            appearance(names, tails, o, viewer, a, epoch)
        })?;
        f.append_events(o);
        f.end(o);
        Ok(())
    }

    /// Chat (type 1, with whom it speaks to, the line enciphered), then damage (type 2, the hits read as the packet is
    /// written); chat before damage stays upstream's grouping (catalogue P5). Projectiles are the custom client's.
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
        f.begin(o, 104, viewer.profile().max_packet_length);
        for (i, n) in chats.iter().enumerate() {
            f.mark(o);
            let w = waited.get(i).copied().flatten();
            let line = w.unwrap_or_else(|| n.chat());
            o.write_short(viewer.profile().npc_index(n.index())).write_byte(1);
            o.write_short(match line.recipient {
                None => -1,
                Some(recipient) => recipient.index,
            });
            if w.is_some() {
                // A line that waited for room over the viewer's mobs: a deliberate deviation (design §2, U256).
                o.write(&chat_cipher::encode(line.message)?);
            } else if !self.npc_chats.write_to(o, n.index(), epoch) {
                let from = o.position();
                o.write(&chat_cipher::encode(n.chat().message)?);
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
        o.begin(48);
    }

    /// No direction (Payload235Generator.java:646-653).
    fn scenery_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _direction: i32) {
        o.write_short(id).write_byte(dx).write_byte(dy);
    }

    fn scenery_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, _direction: i32) {
        o.write_short(60000).write_byte(dx).write_byte(dy);
    }

    fn boundaries_begin(&mut self, o: &mut Outbox) {
        o.begin(91);
    }

    /// Payload235Generator.java:655-663.
    fn boundary_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32) {
        o.write_short(id).write_byte(dx).write_byte(dy).write_byte(direction);
    }

    /// Never sent, nor counted a change (GameStateUpdater.java:1186-1221, catalogue P1).
    fn boundary_removed(&mut self, _o: &mut Outbox, _dx: i32, _dy: i32, _direction: i32) -> bool {
        false
    }

    fn items_begin(&mut self, o: &mut Outbox) {
        o.begin(99);
    }

    /// No noted byte (Payload235Generator.java:665-676).
    fn item_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _noted: bool) {
        o.write_short(id).write_byte(dx).write_byte(dy);
    }

    fn item_removed(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, _noted: bool) {
        o.write_short(id.wrapping_add(32768)).write_byte(dx).write_byte(dy);
    }

    fn item_out_of_range(&mut self, o: &mut Outbox, _id: i32, dx: i32, dy: i32, _noted: bool) {
        o.write_byte(255).write_byte(dx).write_byte(dy);
    }

    fn handler_end(&mut self, o: &mut Outbox, changed: bool) {
        if changed {
            o.end();
        } else {
            o.cancel();
        }
    }

    fn clears_begin(&mut self, o: &mut Outbox) {
        o.begin(211);
    }

    fn clear(&mut self, o: &mut Outbox, dx: i32, dy: i32) {
        o.write_short(dx).write_short(dy);
    }

    fn clears_end(&mut self, o: &mut Outbox) {
        o.end();
    }
}

/// An appearance entry (GameStateUpdater.java:831-1023).
fn appearance(
    names: &mut Encoded,
    tails: &mut Encoded,
    o: &mut Outbox,
    viewer: &dyn ViewPlayer,
    a: &dyn ViewPlayer,
    epoch: i32,
) -> Result<(), Fault> {
    o.write_short(a.index()).write_byte(5).write_short(viewer.appearance_id());
    if !names.write_to(o, a.index(), epoch) {
        let from = o.position();
        o.write_zero_quoted(a.username());
        o.write_zero_quoted(a.username());
        names.keep(o, from, a.index(), epoch);
    }
    if !tails.write_to(o, a.index(), epoch) {
        let from = o.position();
        tail(o, a, viewer.profile())?;
        tails.keep(o, from, a.index(), epoch);
    }
    Ok(())
}

/// A chat entry (GameStateUpdater.java:722-802): muted chat is shown staff with "(Muted) " before it as public or
/// quest chat, and is nobody else's.
fn chat(o: &mut Outbox, s: &dyn ViewPlayer, line: ChatLine<'_>, staff: bool) -> Result<(), Fault> {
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
        if r#type != 6 {
            o.write_byte(s.icon_authentic());
        }
        o.write(&chat_cipher::encode(&message)?);
    }
    Ok(())
}

/// The appearance after the usernames (GameStateUpdater.java:846-1023).
fn tail(o: &mut Outbox, a: &dyn ViewPlayer, viewer: &ClientProfile) -> Result<(), Fault> {
    let invisible = a.cache_bool("invisible", false);
    let invulnerable = a.cache_bool("invulnerable", false);
    let worn = a.worn_items();
    if a.possessing() {
        // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
        o.write_byte(0);
    } else if invisible || invulnerable {
        // GameStateUpdater.java:871-974: shadow boots unless the player wears boots, a shield only while
        // invulnerable, gloves with a weapon, and dark robes over an invisible body while only invulnerable.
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
