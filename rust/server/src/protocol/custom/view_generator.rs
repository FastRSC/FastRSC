//! The view updates as `GameStateUpdater` builds them for the custom client and `PayloadCustomGenerator` packs them
//! (generators/impl/PayloadCustomGenerator.java): 6-bit mob offsets, every NPC update kind, scenery with its
//! direction, a ground item's noted byte on a bank-notes world. A player's appearance and chat entries are each the
//! same for every viewer, or for every admin and every other viewer, so each is encoded once an epoch.

use crate::fault::Fault;
use crate::login::skill_table;
use crate::protocol::client_profile::ClientProfile;
use crate::protocol::encoded::Encoded;
use crate::protocol::outbox::Outbox;
use crate::protocol::player_update_frame::PlayerUpdateFrame;
use crate::protocol::view_generator::{ChatLine, PlayerUpdates, Shot, ViewNpc, ViewPlayer, shown_skin};

/// `Point.onTutorialIsland` (Point.java:248-250), where a player's chat goes out as muted (GameStateUpdater.java:728).
const TUTORIAL: [i32; 4] = [190, 720, 240, 770];

pub struct ViewGenerator {
    notes: bool,
    appearances: Encoded,
    chats: Encoded,
    admin_chats: Encoded,
    npc_chats: Encoded,
    frame: PlayerUpdateFrame,
    npc_frame: PlayerUpdateFrame,
}

impl ViewGenerator {
    pub fn new(notes: bool) -> ViewGenerator {
        ViewGenerator {
            notes,
            appearances: Encoded::new(),
            chats: Encoded::new(),
            admin_chats: Encoded::new(),
            npc_chats: Encoded::new(),
            frame: PlayerUpdateFrame::new(),
            npc_frame: PlayerUpdateFrame::new(),
        }
    }

    fn noted(&self, o: &mut Outbox, noted: bool) {
        if self.notes {
            o.write_byte(i32::from(noted));
        }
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

/// [`appearance`], or the bytes kept for it this epoch.
fn cached_appearance(
    appearances: &mut Encoded,
    o: &mut Outbox,
    viewer: &dyn ViewPlayer,
    a: &dyn ViewPlayer,
    epoch: i32,
) -> Result<(), Fault> {
    // A custom client's limits are its own login's: a block it is sent changed for them, or an impersonating
    // player's, is the viewer's own (design §2, U260).
    let as_is = as_is(viewer.profile(), a);
    if !as_is || !appearances.write_to(o, a.index(), epoch) {
        let from = o.position();
        appearance(o, a, viewer.profile())?;
        if as_is {
            appearances.keep(o, from, a.index(), epoch);
        }
    }
    Ok(())
}

/// Whether `a` is not impersonating and `viewer`'s client has its own skin colour and every sprite it wears.
fn as_is(viewer: &ClientProfile, a: &dyn ViewPlayer) -> bool {
    if a.impersonating_npc() {
        return false;
    }
    !viewer.known_limits
        || (a.shown_skin_colour(i32::MAX) <= viewer.max_skin_color
            && a.worn_items().iter().all(|&w| viewer.worn(w) == w))
}

/// Update types 1, 6 and 7: public chat, a plugin's quest chat, muted chat (GameStateUpdater.java:722-775). Muted
/// chat's text is an admin's only.
fn chat(o: &mut Outbox, s: &dyn ViewPlayer, line: ChatLine<'_>, admin: bool) {
    let tutorial_player = tutorial_player(s);
    let recipient = line.recipient;
    let kind = match recipient {
        None => {
            if tutorial_player || line.muted {
                7
            } else {
                1
            }
        }
        Some(r) if !r.npc => {
            if tutorial_player || line.muted {
                7
            } else {
                6
            }
        }
        Some(_) => 6,
    };
    o.write_short(s.index()).write_byte(kind);
    if kind == 1 || kind == 7 {
        o.write_int(s.icon());
    }
    if kind == 7 {
        o.write_byte(i32::from(s.is_muted()));
        o.write_byte(i32::from(s.in_bounds(TUTORIAL[0], TUTORIAL[1], TUTORIAL[2], TUTORIAL[3])));
    }
    o.write_string(if kind != 7 || admin { line.message } else { "" });
}

/// Whether `s`'s chat goes out as muted for where it stands: on Tutorial Island, not staff (GameStateUpdater.java:728).
pub fn tutorial_player(s: &dyn ViewPlayer) -> bool {
    s.in_bounds(TUTORIAL[0], TUTORIAL[1], TUTORIAL[2], TUTORIAL[3]) && !s.has_elevated_privileges()
}

/// Update type 5, the appearance (GameStateUpdater.java:839-1023).
fn appearance(o: &mut Outbox, a: &dyn ViewPlayer, viewer: &ClientProfile) -> Result<(), Fault> {
    o.write_short(a.index()).write_byte(5).write_string(a.username());
    if a.possessing() {
        // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
        o.write_byte(0);
    } else {
        let worn = a.worn_items();
        o.write_byte(worn.len() as i32);
        for w in worn {
            o.write_short(viewer.worn(*w));
        }
    }
    // Colours and worn sprites the client lacks are sent as ones it has, a deliberate deviation (design §2, U260).
    o.write_byte(ClientProfile::hair_colour(a.shown_hair_colour()))
        .write_byte(ClientProfile::clothing_colour(a.shown_top_colour()))
        .write_byte(ClientProfile::clothing_colour(a.shown_trouser_colour()))
        .write_byte(shown_skin(a, viewer));
    let combat_level = a.combat_level()?;
    o.write_byte(combat_level).write_byte(i32::from(a.skulled()));
    let clan_tag = a.clan_tag();
    if let Some(clan_tag) = &clan_tag {
        o.write_byte(1).write_string(clan_tag);
    } else {
        o.write_byte(0);
    }
    o.write_byte(i32::from(a.cache_bool("invisible", false)));
    o.write_byte(i32::from(a.cache_bool("invulnerable", false)));
    o.write_byte(a.group_id());
    o.write_int(a.icon());
    Ok(())
}

/// `ViewGenerator.appearanceBytes`: the bytes [`appearance`] writes of `id`, with no viewer's limits applied, which the
/// hosted engine counts a seat's player updates against the custom client's buffer by (design §2, U101).
pub fn appearance_bytes(world: &crate::model::GameWorld, id: crate::model::PlayerId) -> i32 {
    let p = world.player(id);
    let tag = crate::player::clans::clan_tag(world, id);
    let worn = if p.mob.possessing.is_some() { 0 } else { p.worn_items.len() as i32 };
    3 + p.username.len() as i32 + 1 + 1 + 2 * worn + 4 + 2 + tag.map_or(1, |t| t.len() as i32 + 2) + 3 + 4
}

/// Update types 3 and 4, a projectile at an NPC or a player (GameStateUpdater.java:814-829): caster, type, victim.
fn projectile(o: &mut Outbox, shot: Shot) {
    let victim = shot.victim;
    o.write_short(shot.caster)
        .write_byte(if victim.npc { 3 } else { 4 })
        .write_short(shot.kind)
        .write_short(victim.index);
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
        o.write_bits(index, 11).write_bits(offset(dx), 6).write_bits(offset(dy), 6).write_bits(sprite, 4);
    }

    fn npcs_begin(&mut self, o: &mut Outbox, known: i32) {
        o.begin(79);
        o.start_bits();
        o.write_bits(known, 8);
    }

    fn npc_added(&mut self, o: &mut Outbox, index: i32, dx: i32, dy: i32, sprite: i32, id: i32) {
        o.write_bits(index, 12)
            .write_bits(offset(dx), 6)
            .write_bits(offset(dy), 6)
            .write_bits(sprite, 4)
            .write_bits(id, 10);
    }

    /// Needs no update (GameStateUpdater.java:409-410; PayloadCustomGenerator.java:815-823 packs each pair in order).
    fn kept(&mut self, o: &mut Outbox) {
        o.write_bits(0, 1);
    }

    /// Needs an update, a movement, the 3-bit direction.
    fn moved(&mut self, o: &mut Outbox, sprite: i32) {
        o.write_bits((2 << 3) | (sprite & 7), 5);
    }

    /// Needs an update, not moving, the 4-bit sprite.
    fn turned(&mut self, o: &mut Outbox, sprite: i32) {
        o.write_bits((3 << 4) | (sprite & 15), 6);
    }

    /// Needs an update, not moving, 3: removed.
    fn removed(&mut self, o: &mut Outbox) {
        o.write_bits(15, 4);
    }

    fn mobs_end(&mut self, o: &mut Outbox) {
        o.finish_bits();
        o.end();
    }

    /// The count takes in the party hits, which alone send nothing (GameStateUpdater.java:678-703). The appearances
    /// go after the other updates (:714-842): only an authentic client is sent them first
    /// (design §2, U103). The packet stays within the client's buffer, and the appearances past it wait for a later
    /// tick, a deliberate deviation (design §2, U101).
    fn player_updates<'a>(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        u: &mut PlayerUpdates<'a>,
        epoch: i32,
    ) -> Result<(), Fault> {
        let Self { frame: f, appearances, chats, admin_chats, .. } = self;
        f.begin(o, 234, viewer.profile().max_packet_length);
        // Update type 0, an action bubble (GameStateUpdater.java:714-720).
        for b in &u.bubbles {
            f.mark(o);
            o.write_short(b.index()).write_byte(0).write_short(b.action_bubble());
            f.entry(o);
        }
        let admin = viewer.is_admin();
        let chat_cache = if admin { admin_chats } else { chats };
        for (i, s) in u.chats.iter().enumerate() {
            f.mark(o);
            if let Some(line) = u.waited(i) {
                // A line that waited for room over the viewer's mobs, not the speaker's now: a deliberate deviation (design §2, U256).
                chat(o, *s, line, admin);
            } else if !chat_cache.write_to(o, s.index(), epoch) {
                let from = o.position();
                chat(o, *s, s.chat(), admin);
                chat_cache.keep(o, from, s.index(), epoch);
            }
            f.entry(o);
        }
        // Update type 2, damage (GameStateUpdater.java:804-812): the hits read as the packet is written.
        for d in &u.damages {
            f.mark(o);
            o.write_short(d.index())
                .write_byte(2)
                .write_byte(d.damage_update())
                .write_byte(d.level(3))
                .write_byte(d.max_level(3));
            f.entry(o);
        }
        for caster in &u.projectiles {
            f.mark(o);
            projectile(o, *caster);
            f.entry(o);
        }
        f.appearances(o, viewer, u, epoch, 0, &mut |o: &mut Outbox,
                                                    viewer: &dyn ViewPlayer,
                                                    a: &dyn ViewPlayer,
                                                    epoch: i32| {
            cached_appearance(appearances, o, viewer, a, epoch)
        })?;
        // Update type 9, a party member's hits, the custom client's own (GameStateUpdater.java:1025-1034).
        for h in &u.hp_updates {
            f.mark(o);
            o.write_short(h.hp_update())
                .write_byte(9)
                .write_byte(h.level(skill_table::HITS))
                .write_byte(h.max_level(skill_table::HITS));
            f.entry(o);
        }
        f.end(o);
        Ok(())
    }

    /// Chat (type 1, with whom it speaks to), damage (type 2), projectiles (3 and 4), in that order (catalogue P5).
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
        let count = (chats.len() + damaged.len() + projectiles.len()) as i32;
        if count == 0 {
            return Ok(());
        }
        // An update past the client's buffer goes on in another, a deliberate deviation (design §2, U258).
        let f = &mut self.npc_frame;
        f.begin(o, 104, viewer.profile().max_packet_length);
        for (i, n) in chats.iter().enumerate() {
            f.mark(o);
            o.write_short(viewer.profile().npc_index(n.index())).write_byte(1);
            let w = waited.get(i).copied().flatten();
            let line = w.unwrap_or_else(|| n.chat());
            o.write_short(match line.recipient {
                None => -1,
                Some(r) => r.index,
            });
            if w.is_some() {
                // A line that waited for room over the viewer's mobs: a deliberate deviation (design §2, U256).
                o.write_string(line.message);
            } else if !self.npc_chats.write_to(o, n.index(), epoch) {
                let from = o.position();
                o.write_string(line.message);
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
        for n in projectiles {
            f.mark(o);
            projectile(o, n.shot());
            f.entry(o);
        }
        f.end(o);
        Ok(())
    }

    fn scenery_begin(&mut self, o: &mut Outbox) {
        o.begin(48);
    }

    /// PayloadCustomGenerator.java:844-853.
    fn scenery_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32) {
        o.write_short(id).write_byte(dx).write_byte(dy).write_byte(direction);
    }

    /// Id 60000 at the tile (GameStateUpdater.java:1062-1066).
    fn scenery_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, direction: i32) {
        o.write_short(60000).write_byte(dx).write_byte(dy).write_byte(direction);
    }

    fn boundaries_begin(&mut self, o: &mut Outbox) {
        o.begin(91);
    }

    fn boundary_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32) {
        o.write_short(id).write_byte(dx).write_byte(dy).write_byte(direction);
    }

    fn boundary_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, direction: i32) -> bool {
        o.write_short(60000).write_byte(dx).write_byte(dy).write_byte(direction);
        true
    }

    fn items_begin(&mut self, o: &mut Outbox) {
        o.begin(99);
    }

    /// PayloadCustomGenerator.java:855-868: 255 for out of range, the noted byte on a bank-notes world.
    fn item_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool) {
        o.write_short(id).write_byte(dx).write_byte(dy);
        self.noted(o, noted);
    }

    fn item_removed(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool) {
        o.write_short(id.wrapping_add(32768)).write_byte(dx).write_byte(dy);
        self.noted(o, noted);
    }

    fn item_out_of_range(&mut self, o: &mut Outbox, _id: i32, dx: i32, dy: i32, noted: bool) {
        o.write_byte(255).write_byte(dx).write_byte(dy);
        self.noted(o, noted);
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

    /// PayloadCustomGenerator.java:870-876.
    fn clear(&mut self, o: &mut Outbox, dx: i32, dy: i32) {
        o.write_short(dx).write_short(dy);
    }

    fn clears_end(&mut self, o: &mut Outbox) {
        o.end();
    }
}
