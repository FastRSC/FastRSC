//! What a player looks like as its appearance block and the world feed show it (`fastrsc.server.player.Look`): the
//! [`SPRITES`] sprites shown (`Player.wornItems`), then the hair, top, trouser and skin colours. A look is kept in
//! an int array in that order, [`LENGTH`] long; [`token`] is the renderer's appearance token of one.

use crate::fault::Fault;
use crate::model::Player;
use crate::model::player::player::WORN_SLOTS;
use crate::persist::{Appearance, Slot};
use fastrsc_world::defs::{Definitions, ItemDef};

pub const SPRITES: usize = WORN_SLOTS;
pub const LENGTH: usize = SPRITES + 4;

/// `PlayerAppearance.getSprites` (PlayerAppearance.java): head, body, the legs' 3, the rest nothing.
pub fn base(worn: &mut [i32], head_sprite: i32, body_sprite: i32) {
    worn[..SPRITES].fill(0);
    worn[0] = head_sprite;
    worn[1] = body_sprite;
    worn[2] = 3;
}

/// `p`'s look as the world shows it now: its sprites and the colours its appearance block shows.
pub fn of(p: &Player, into: &mut [i32], at: usize) {
    into[at..at + SPRITES].copy_from_slice(&p.worn_items);
    into[at + SPRITES] = p.shown_hair_colour();
    into[at + SPRITES + 1] = p.shown_top_colour();
    into[at + SPRITES + 2] = p.shown_trouser_colour();
    into[at + SPRITES + 3] = p.shown_skin_colour(i32::MAX);
}

/// The renderer's appearance token (`Appearance.token`) of the look at `at`: the sprites comma-separated, left out
/// where `sprites` is false, then `|hair,top,trousers,skin`.
pub fn token(look: &[i32], at: usize, sprites: bool) -> String {
    let mut sb = String::with_capacity(64);
    if sprites {
        for s in 0..SPRITES {
            if s > 0 {
                sb.push(',');
            }
            sb.push_str(&look[at + s].to_string());
        }
    }
    let c = at + SPRITES;
    sb.push_str(&format!("|{},{},{},{}", look[c], look[c + 1], look[c + 2], look[c + 3]));
    sb
}

/// `Items.knownAppearance`, `AppearanceId.getById(id) != NOTHING` (AppearanceId.java:303-305): an id the enum names,
/// 0 aside (AppearanceId.java:10-287).
pub fn known_appearance(id: i32) -> bool {
    (1..=229).contains(&id)
        || (473..=476).contains(&id)
        || (484..=502).contains(&id)
        || (512..=531).contains(&id)
        || id == 542
}

/// `Items.morphAppearance`, an appearance whose slot is the morphing ring's: `BUNNY_MORPH`, `EGG_MORPH` and
/// `SKELETON_MORPH` (AppearanceId.java:242-243, :287).
pub fn morph_appearance(id: i32) -> bool {
    id == 475 || id == 476 || id == 542
}

/// A realm's rules of what a stored character shows: its item definitions, `want_equipment_tab` and
/// `want_custom_sprites`.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub definitions: &'a Definitions,
    pub equipment_tab: bool,
    pub custom_sprites: bool,
}

impl Rules<'_> {
    /// The look a world gives the stored character as it loads it: its appearance, then what it wears.
    pub fn stored(&self, a: &Appearance, inventory: &[Slot], equipment: &[Slot]) -> Result<[i32; LENGTH], Fault> {
        let mut look = [0; LENGTH];
        base(&mut look, a.head_sprite, a.body_sprite);
        self.wear(&mut look, inventory, equipment)?;
        look[SPRITES] = a.hair_colour;
        look[SPRITES + 1] = a.top_colour;
        look[SPRITES + 2] = a.trouser_colour;
        look[SPRITES + 3] = a.skin_colour;
        Ok(look)
    }

    /// `PlayerService.loadPlayerInventory` and `loadPlayerEquipment`'s worn items (PlayerService.java:225-291) on
    /// `worn`'s sprites: a wielded item shows, from the inventory on a world without the equipment tab
    /// (Inventory.java:45-60), from the tab on one with it. A worn item of a morph's appearance hides every other,
    /// and is put on last (PlayerService.java:252-281). A fault for an item of the tab that the world does not
    /// define, or one whose slot is under 0.
    pub fn wear(&self, worn: &mut [i32], inventory: &[Slot], equipment: &[Slot]) -> Result<(), Fault> {
        if !self.equipment_tab {
            for s in inventory {
                if let Some(d) = self.definitions.item(s.id)
                    && s.wielded
                    && d.is_wearable
                {
                    self.put_on(worn, d)?;
                }
            }
            return Ok(());
        }
        let mut morph = None;
        for s in equipment {
            let d = self.definitions.item(s.id).ok_or_else(Fault::null_pointer)?;
            if morph_appearance(d.appearance_id) {
                morph = Some(d);
            }
        }
        for s in equipment {
            let d = self.definitions.item(s.id).ok_or_else(Fault::null_pointer)?;
            if d.is_wearable && morph.is_none() && d.worn_item_index < 12 {
                self.put_on(worn, d)?;
            }
        }
        if let Some(d) = morph {
            self.put_on(worn, d)?;
        }
        Ok(())
    }

    /// `Player.updateWornItems(position, appearance, wearable, true)` (Player.java:3016-3043) while the player loads,
    /// when no ring is in the tab yet, so every shown slot is allowed (Player.java:3046-3056,
    /// PlayerService.java:55-56, :282): a ring of a morph's appearance clears the shown slots and is the body
    /// (`enterMorph`, Player.java:4053-4059), and what is wielded behind it in the inventory shows over the morph.
    fn put_on(&self, worn: &mut [i32], d: &ItemDef) -> Result<(), Fault> {
        if self.custom_sprites && d.wearable_id == 640 {
            worn[2] = 0;
        }
        if d.worn_item_index <= 11 {
            let Ok(slot) = usize::try_from(d.worn_item_index) else {
                return Err(Fault::index_out_of_bounds(format!(
                    "Index {} out of bounds for length {}",
                    d.worn_item_index,
                    worn.len()
                )));
            };
            worn[slot] = d.appearance_id;
        } else if d.worn_item_index == 13 {
            // A ring with no appearance loads as wielded and what is shown stands,
            // a deliberate deviation (design §2, U162).
            if known_appearance(d.appearance_id) {
                worn[..SPRITES].fill(0);
                worn[1] = d.appearance_id;
            }
        }
        Ok(())
    }
}
