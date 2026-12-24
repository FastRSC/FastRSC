//! `PlayerAppearance` (model/PlayerAppearance.java): a player's colours and sprites as content holds them, with
//! the NPC it is shown as.

use crate::api::external::npc_def::NPCDef;
use crate::api::model::player_appearance::PlayerAppearance;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result};
use crate::lang::Arr;
use fastrsc_server::model::player::NpcAppearance;
use fastrsc_server::model::{GameWorld, PlayerId};
use std::cell::Cell;

pub(crate) struct Appearance {
    hair_colour: i8,
    top_colour: i8,
    trouser_colour: i8,
    skin_colour: i8,
    head: i32,
    body: i32,
    /// The player whose impersonation this appearance shares: the one it was read of, or last set on.
    shares: Cell<Option<PlayerId>>,
    /// The impersonation of an appearance content made, until it is set on a player.
    npc: Cell<Option<NpcAppearance>>,
}

/// `PlayerAppearance.of` (PlayerAppearance.java:38-40): the player's, as it is now.
pub(crate) fn of(cx: &Cx, p: PlayerId) -> PlayerAppearance {
    let made = world(cx, |w: &mut GameWorld| {
        let q = w.player(p);
        Appearance {
            hair_colour: q.hair_colour as i8,
            top_colour: q.top_colour as i8,
            trouser_colour: q.trouser_colour as i8,
            skin_colour: q.skin_colour as i8,
            head: q.head_sprite,
            body: q.body_sprite,
            shares: Cell::new(Some(p)),
            npc: Cell::new(None),
        }
    });
    cx.content().heap.alloc(made)
}

/// `PlayerAppearance.applyTo` (PlayerAppearance.java:43-51).
pub(crate) fn apply_to(cx: &Cx, this: PlayerAppearance, p: PlayerId) -> Result<()> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    let npc = shown(cx, &a);
    world(cx, |w: &mut GameWorld| {
        let q = w.player_mut(p);
        q.hair_colour = i32::from(a.hair_colour);
        q.top_colour = i32::from(a.top_colour);
        q.trouser_colour = i32::from(a.trouser_colour);
        q.skin_colour = i32::from(a.skin_colour);
        q.head_sprite = a.head;
        q.body_sprite = a.body;
        q.impersonation.npc = npc;
    });
    a.shares.set(Some(p));
    Ok(())
}

/// The NPC the appearance is shown as.
fn shown(cx: &Cx, a: &Appearance) -> Option<NpcAppearance> {
    match a.shares.get() {
        Some(p) => world(cx, |w: &mut GameWorld| w.player(p).impersonation.npc),
        None => a.npc.get(),
    }
}

/// `new PlayerAppearance(...)` (PlayerAppearance.java:22-24): the colours as bytes.
pub fn player_appearance_new(
    cx: &Cx,
    hair_colour: i32,
    top_colour: i32,
    trouser_colour: i32,
    skin_colour: i32,
    head: i32,
    body: i32,
) -> Result<PlayerAppearance> {
    Ok(cx.content().heap.alloc(Appearance {
        hair_colour: hair_colour as i8,
        top_colour: top_colour as i8,
        trouser_colour: trouser_colour as i8,
        skin_colour: skin_colour as i8,
        head,
        body,
        shares: Cell::new(None),
        npc: Cell::new(None),
    }))
}

/// `PlayerAppearance.getSkinColour()` (PlayerAppearance.java:68-70): the shown NPC's nearest of the first four.
pub fn player_appearance_get_skin_colour(cx: &Cx, this: PlayerAppearance) -> Result<i8> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    Ok(shown(cx, &a).map_or(a.skin_colour, |n| n.shown_skin(4) as i8))
}

pub fn player_appearance_get_top_colour(cx: &Cx, this: PlayerAppearance) -> Result<i8> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    Ok(shown(cx, &a).map_or(a.top_colour, |n| n.shown_top() as i8))
}

pub fn player_appearance_get_trouser_colour(cx: &Cx, this: PlayerAppearance) -> Result<i8> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    Ok(shown(cx, &a).map_or(a.trouser_colour, |n| n.shown_trousers() as i8))
}

/// `PlayerAppearance.getSprite` (PlayerAppearance.java:110-117).
pub fn player_appearance_get_sprite(cx: &Cx, this: PlayerAppearance, pos: i32) -> Result<i32> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    Ok(match pos {
        0 => a.head,
        1 => a.body,
        2 => 3,
        _ => 0,
    })
}

/// `PlayerAppearance.getSprites` (PlayerAppearance.java:119-121).
pub fn player_appearance_get_sprites(cx: &Cx, this: PlayerAppearance) -> Result<Arr<i32>> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    Ok(Arr::from_vec(vec![a.head, a.body, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

/// `PlayerAppearance.setNpcAppearance` (PlayerAppearance.java:127-129): shown as the NPC of that definition.
pub fn player_appearance_set_npc_appearance(cx: &Cx, this: PlayerAppearance, n: Option<NPCDef>) -> Result<()> {
    let a = cx.content().heap.get::<Appearance>(this.0)?;
    let id = handles::payload(n.ok_or_else(Fault::null)?.0) as i32;
    let npc = world(cx, |w: &mut GameWorld| {
        w.image.definitions.npc(id).map(|d| NpcAppearance {
            hair_colour: d.hair_colour,
            top_colour: d.top_colour,
            bottom_colour: d.bottom_colour,
            skin_colour: d.skin_colour,
        })
    })
    .ok_or_else(Fault::null)?;
    match a.shares.get() {
        Some(p) => world(cx, |w: &mut GameWorld| w.player_mut(p).impersonation.npc = Some(npc)),
        None => a.npc.set(Some(npc)),
    }
    Ok(())
}
