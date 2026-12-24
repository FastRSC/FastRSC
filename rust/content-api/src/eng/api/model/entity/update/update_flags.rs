//! `UpdateFlags` (model/entity/update/UpdateFlags.java): what a mob's next update tells, the engine's own fields.

use crate::api::model::entity::update::chat_message::ChatMessage;
use crate::api::model::entity::update::damage::Damage;
use crate::api::model::entity::update::update_flags::UpdateFlags;
use crate::cx::Cx;
use crate::eng::api::model::entity::update::chat_message::Line;
use crate::eng::api::model::entity::update::damage::Splat;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_server::model::mob::ChatLine;
use fastrsc_server::model::{GameWorld, MobRef, NpcId};
use fastrsc_server::not_built::unreachable;

/// The flags of `m`.
pub(crate) fn of(m: MobRef) -> UpdateFlags {
    match m {
        MobRef::Player(p) => handles::part(handles::player(p), Tag::UpdateFlags),
        MobRef::Npc(n) => UpdateFlags(handles::make(Tag::NpcUpdateFlags, u64::from(n.0))),
    }
}

fn mob(this: UpdateFlags) -> Result<MobRef> {
    if handles::is(this.0, Tag::UpdateFlags) {
        Ok(MobRef::Player(handles::part_owner(this.0)))
    } else if handles::is(this.0, Tag::NpcUpdateFlags) {
        Ok(MobRef::Npc(NpcId(handles::payload(this.0) as u32)))
    } else {
        Err(Fault::null())
    }
}

/// `UpdateFlags.setAppearanceChanged` (UpdateFlags.java:71-73): a player's.
pub fn update_flags_set_appearance_changed(cx: &Cx, this: UpdateFlags, b: bool) -> Result<()> {
    let MobRef::Player(p) = mob(this)? else {
        return Err(unreachable("content changes the appearance of players only (UpdateFlags.java:71-73)").into());
    };
    world(cx, |w: &mut GameWorld| w.player_mut(p).appearance_changed = b);
    Ok(())
}

/// `UpdateFlags.setChatMessage` (UpdateFlags.java:77-79): a second line in a tick replaces the first; null takes
/// the line back.
pub fn update_flags_set_chat_message(cx: &Cx, this: UpdateFlags, message: Option<ChatMessage>) -> Result<()> {
    let m = mob(this)?;
    let line = match message {
        None => None,
        Some(message) => {
            let line = cx.content().heap.get::<Line>(message.0)?;
            let recipient = line.recipient.map(handles::mob_ref).transpose()?;
            Some(ChatLine { message: line.message.clone(), recipient, muted: false, typed: line.typed })
        }
    };
    world(cx, |w: &mut GameWorld| w.mob_mut(m).chat = line);
    Ok(())
}

/// `UpdateFlags.setDamage` (UpdateFlags.java:85-87): a second splat in a tick replaces the first.
pub fn update_flags_set_damage(cx: &Cx, this: UpdateFlags, damage: Damage) -> Result<()> {
    let m = mob(this)?;
    let splat = cx.content().heap.get::<Splat>(damage.0)?;
    if splat.mob != m {
        return Err(
            unreachable("content sets a damage update only on the mob it names (UpdateFlags.java:85-87)").into()
        );
    }
    world(cx, |w: &mut GameWorld| w.mob_mut(m).damage_update = splat.damage);
    Ok(())
}

/// `UpdateFlags.setHpUpdate` (UpdateFlags.java:118-120): a player's, of itself.
pub fn update_flags_set_hp_update(
    cx: &Cx,
    this: UpdateFlags,
    update: crate::api::model::entity::update::hp_update::HpUpdate,
) -> Result<()> {
    let shown = cx.content().heap.get::<crate::eng::api::model::entity::update::hp_update::Shown>(update.0)?;
    match mob(this)? {
        MobRef::Player(p) if p == shown.player => {
            world(cx, |w: &mut GameWorld| w.player_mut(p).hp_update = shown.index);
            Ok(())
        }
        _ => Err(unreachable("content sets an HP update only on the player it is of (Eating.java:227)").into()),
    }
}
