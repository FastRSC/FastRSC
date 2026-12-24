//! `ClientLimitations` (net/rsc/ClientLimitations.java): what a player's client can show, the engine's profile of
//! the connection.

use crate::api::net::rsc::client_limitations::ClientLimitations;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::Result;
use fastrsc_server::model::GameWorld;
use fastrsc_server::protocol::client_profile::ClientProfile;

fn read<R>(cx: &Cx, this: ClientLimitations, f: impl FnOnce(&ClientProfile) -> R) -> Result<R> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w: &mut GameWorld| f(&w.player(p).profile)))
}

pub fn client_limitations_max_animation_id(cx: &Cx, this: ClientLimitations) -> Result<i32> {
    read(cx, this, |c| c.max_animation_id)
}

pub fn client_limitations_max_boundary_id(cx: &Cx, this: ClientLimitations) -> Result<i32> {
    read(cx, this, |c| c.max_boundary_id)
}

pub fn client_limitations_max_item_id(cx: &Cx, this: ClientLimitations) -> Result<i32> {
    read(cx, this, |c| c.max_item_id)
}

pub fn client_limitations_max_npc_id(cx: &Cx, this: ClientLimitations) -> Result<i32> {
    read(cx, this, |c| c.max_npc_id)
}

pub fn client_limitations_max_scenery_id(cx: &Cx, this: ClientLimitations) -> Result<i32> {
    read(cx, this, |c| c.max_scenery_id)
}

pub fn client_limitations_supports_click_fish(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.click_fish)
}

pub fn client_limitations_supports_click_mine(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.click_mine)
}

pub fn client_limitations_supports_click_woodcut(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.click_woodcut)
}

pub fn client_limitations_supports_item_bank(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.item_bank)
}

pub fn client_limitations_supports_message_box(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.message_box)
}

pub fn client_limitations_supports_skill_update(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.skill_update_packet)
}

pub fn client_limitations_supports_typed_pickaxes(cx: &Cx, this: ClientLimitations) -> Result<bool> {
    read(cx, this, |c| c.typed_pickaxes)
}

/// `maxDialogueOptions` (ClientLimitations.java:28-30, :209-237): 5 for the versions `setKnownLimitations` knows
/// (38 to 40, 69, 115, 140, 177 to 235), else 0; what the login packet sent over it.
pub fn client_limitations_max_dialogue_options(cx: &Cx, this: ClientLimitations) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w: &mut GameWorld| {
        let player = w.player(p);
        if let Some(l) = &player.client_limits {
            return l.max_dialogue_options;
        }
        let v = player.profile.version;
        if (38..=40).contains(&v) || v == 69 || v == 115 || v == 140 || (177..=235).contains(&v) { 5 } else { 0 }
    }))
}

/// The fields `toString` writes, as `setKnownLimitations(version)` leaves them and the login packet's `apply`
/// overwrites them (ClientLimitations.java:31-208, :211-237; Player.java:68-69).
struct Known {
    max_animation_id: i32,
    max_item_id: i32,
    max_npc_id: i32,
    max_scenery_id: i32,
    max_prayer_id: i32,
    max_spell_id: i32,
    max_skill_id: i32,
    max_roof_id: i32,
    max_texture_id: i32,
    max_tile_id: i32,
    max_boundary_id: i32,
    max_tele_bubble_id: i32,
    max_projectile_sprite: i32,
    max_skin_color: i32,
    max_hair_color: i32,
    max_clothing_color: i32,
    max_quest_id: i32,
    max_dialogue_options: i32,
    max_bank_items: i32,
    map_hash: Option<String>,
    max_server_id: i32,
    max_friends: i32,
}

/// `setKnownLimitations(clientVersion)` (ClientLimitations.java:31-208), the fields `toString` reads.
fn known(v: i32) -> Known {
    let mut k = Known {
        max_animation_id: 0,
        max_item_id: 0,
        max_npc_id: 0,
        max_scenery_id: 0,
        max_prayer_id: 0,
        max_spell_id: 0,
        max_skill_id: 0,
        max_roof_id: 0,
        max_texture_id: 0,
        max_tile_id: 0,
        max_boundary_id: 0,
        max_tele_bubble_id: 0,
        max_projectile_sprite: 0,
        max_skin_color: 0,
        max_hair_color: 0,
        max_clothing_color: 0,
        max_quest_id: 0,
        max_dialogue_options: 0,
        max_bank_items: 0,
        map_hash: None,
        max_server_id: 0,
        max_friends: 50,
    };
    // Each era's table: animation, item, NPC, scenery, prayer, spell, skill, roof, texture, tile, boundary, tele
    // bubble, projectile sprite, quest, bank items, map hash, server id; skin 4, hair 9, clothing 14 and five
    // dialogue options in each.
    #[allow(clippy::type_complexity)]
    let era: Option<(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, &str, i32)> =
        if (38..=40).contains(&v) {
            let (skill, spell) = if v == 38 { (18, 10) } else { (15, 8) };
            Some((115, 306, 157, 179, -1, spell, skill, -1, -1, 2, 46, -1, 2, -1, 0, "14", 1000))
        } else if v == 69 {
            Some((122, 382, 173, 194, 13, 8, 15, -1, -1, 2, 47, -1, 2, 15, 0, "20", 1000))
        } else if v == 115 {
            Some((122, 581, 249, 260, 13, 8, 15, 2, 31, 10, 73, -1, 2, 16, 48, "27", 1500))
        } else if (177..=235).contains(&v) {
            Some((228, 1289, 793, 1188, 13, 47, 17, 5, 54, 24, 213, 1, 6, 49, 48 * 4, "63", 5000))
        } else {
            None
        };
    // 140 is set apart from the chain above (ClientLimitations.java:144-165).
    let era = if v == 140 {
        Some((174, 736, 371, 381, 13, 37, 16, 4, 34, 16, 112, 1, 6, 26, 48 * 2, "39", 2500))
    } else {
        era
    };
    if let Some((
        anim,
        item,
        npc,
        scenery,
        prayer,
        spell,
        skill,
        roof,
        texture,
        tile,
        boundary,
        bubble,
        projectile,
        quest,
        bank,
        hash,
        server,
    )) = era
    {
        k.max_animation_id = anim;
        k.max_item_id = item;
        k.max_npc_id = npc;
        k.max_scenery_id = scenery;
        k.max_prayer_id = prayer;
        k.max_spell_id = spell;
        k.max_skill_id = skill;
        k.max_roof_id = roof;
        k.max_texture_id = texture;
        k.max_tile_id = tile;
        k.max_boundary_id = boundary;
        k.max_tele_bubble_id = bubble;
        k.max_projectile_sprite = projectile;
        k.max_skin_color = 4;
        k.max_hair_color = 9;
        k.max_clothing_color = 14;
        k.max_quest_id = quest;
        k.max_dialogue_options = 5;
        k.max_bank_items = bank;
        k.map_hash = Some(hash.to_string());
        k.max_server_id = server;
    }
    if v >= 97 {
        k.max_friends = 100;
    }
    if v >= 196 {
        k.max_friends = 200;
    }
    k
}

/// `toString` (ClientLimitations.java:239-246): the limits of the version the facade's player was made with, the
/// login packet's over them.
pub fn client_limitations_to_string(cx: &Cx, this: ClientLimitations) -> Result<String> {
    let p = handles::part_owner(this.0);
    let k = world(cx, |w: &mut GameWorld| {
        let player = w.player(p);
        let mut k = known(player.profile.version);
        if let Some(l) = &player.client_limits {
            k.max_animation_id = l.max_animation_id;
            k.max_item_id = l.max_item_id;
            k.max_npc_id = l.max_npc_id;
            k.max_scenery_id = l.max_scenery_id;
            k.max_prayer_id = l.max_prayer_id;
            k.max_spell_id = l.max_spell_id;
            k.max_skill_id = l.max_skill_id;
            k.max_roof_id = l.max_roof_id;
            k.max_texture_id = l.max_texture_id;
            k.max_tile_id = l.max_tile_id;
            k.max_boundary_id = l.max_boundary_id;
            k.max_tele_bubble_id = l.max_tele_bubble_id;
            k.max_projectile_sprite = l.max_projectile_sprite;
            k.max_skin_color = l.max_skin_color;
            k.max_hair_color = l.max_hair_color;
            k.max_clothing_color = l.max_clothing_color;
            k.max_quest_id = l.max_quest_id;
            k.max_dialogue_options = l.max_dialogue_options;
            k.max_bank_items = l.max_bank_items;
            k.map_hash = Some(l.map_hash.clone());
        }
        k
    });
    Ok(format!(
        "@ora@Client Limitations%@gre@maxAnimationId: @whi@{}, @gre@maxItemId: @whi@{}, @gre@maxNpcId: @whi@{}, \
         @gre@maxSceneryId: @whi@{}, @gre@maxPrayerId: @whi@{}, @gre@maxSpellId: @whi@{}, @gre@maxSkillId: @whi@{}, \
         @gre@maxRoofId: @whi@{}, @gre@maxTextureId: @whi@{}, @gre@maxTileId: @whi@{}, @gre@maxBoundaryId: @whi@{}, \
         @gre@maxTeleBubbleId: @whi@{}, @gre@maxProjectileSprite: @whi@{}, @gre@maxSkinColor: @whi@{}, \
         @gre@maxHairColor: @whi@{}, @gre@maxClothingColor: @whi@{}, @gre@maxQuestId: @whi@{}, \
         @gre@maxDialogueOptions: @whi@{}, @gre@maxBankItems: @whi@{}, @gre@mapHash: @whi@{}, @gre@maxServerId: \
         @whi@{}, @gre@maxServerId: @whi@{}",
        k.max_animation_id,
        k.max_item_id,
        k.max_npc_id,
        k.max_scenery_id,
        k.max_prayer_id,
        k.max_spell_id,
        k.max_skill_id,
        k.max_roof_id,
        k.max_texture_id,
        k.max_tile_id,
        k.max_boundary_id,
        k.max_tele_bubble_id,
        k.max_projectile_sprite,
        k.max_skin_color,
        k.max_hair_color,
        k.max_clothing_color,
        k.max_quest_id,
        k.max_dialogue_options,
        k.max_bank_items,
        k.map_hash.as_deref().unwrap_or("null"),
        k.max_server_id,
        k.max_friends,
    ))
}
