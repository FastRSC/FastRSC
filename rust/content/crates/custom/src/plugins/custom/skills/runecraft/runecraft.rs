// Translated from fastrsc/content/plugins/custom/skills/runecraft/Runecraft.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::external::object_runecraft_def::ObjectRunecraftDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::say_player_str;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Runecraft {
    me: Weak<Runecraft>,
    pub runes: Field<Arr<i32>>,
    pub talismans: Field<Arr<i32>>,
    pub cursed_talismans: Field<Arr<i32>>,
    pub enfeebled_talismans: Field<Arr<i32>>,
    pub talisman_ids: Field<Map<i32, i32>>,
    pub level_index: Field<i32>,
    pub exp_index: Field<i32>,
    pub talisman_information: Field<Map<i32, Arr<i32>>>,
    pub air_altar: Field<i32>,
    pub mind_altar: Field<i32>,
    pub water_altar: Field<i32>,
    pub earth_altar: Field<i32>,
    pub fire_altar: Field<i32>,
    pub body_altar: Field<i32>,
    pub cosmic_altar: Field<i32>,
    pub chaos_altar: Field<i32>,
    pub nature_altar: Field<i32>,
    pub law_altar: Field<i32>,
    pub death_altar: Field<i32>,
    pub blood_altar: Field<i32>,
    pub altar_talismans: Field<Map<i32, Arr<i32>>>,
    pub bind_altars: Field<Arr<i32>>,
}
impl Runecraft {
    pub fn new(cx: &Cx) -> Result<Rc<Runecraft>> {
        #[allow(unused_mut)]
        let mut this_runes: Arr<i32> = arr![
            ItemId::FIRE_RUNE.id(),
            ItemId::WATER_RUNE.id(),
            ItemId::AIR_RUNE.id(),
            ItemId::EARTH_RUNE.id(),
            ItemId::MIND_RUNE.id(),
            ItemId::BODY_RUNE.id(),
            ItemId::CHAOS_RUNE.id(),
            ItemId::COSMIC_RUNE.id(),
            ItemId::NATURE_RUNE.id(),
        ];
        #[allow(unused_mut)]
        let mut this_talismans: Arr<i32> = arr![
            ItemId::AIR_TALISMAN.id(),
            ItemId::MIND_TALISMAN.id(),
            ItemId::WATER_TALISMAN.id(),
            ItemId::EARTH_TALISMAN.id(),
            ItemId::FIRE_TALISMAN.id(),
            ItemId::BODY_TALISMAN.id(),
            ItemId::COSMIC_TALISMAN.id(),
            ItemId::CHAOS_TALISMAN.id(),
            ItemId::NATURE_TALISMAN.id(),
            ItemId::LAW_TALISMAN.id(),
            ItemId::DEATH_TALISMAN.id(),
            ItemId::BLOOD_TALISMAN.id(),
        ];
        #[allow(unused_mut)]
        let mut this_cursed_talismans: Arr<i32> = arr![
            ItemId::CURSED_AIR_TALISMAN.id(),
            ItemId::CURSED_MIND_TALISMAN.id(),
            ItemId::CURSED_WATER_TALISMAN.id(),
            ItemId::CURSED_EARTH_TALISMAN.id(),
            ItemId::CURSED_FIRE_TALISMAN.id(),
            ItemId::CURSED_BODY_TALISMAN.id(),
            ItemId::CURSED_COSMIC_TALISMAN.id(),
            ItemId::CURSED_CHAOS_TALISMAN.id(),
            ItemId::CURSED_NATURE_TALISMAN.id(),
            ItemId::CURSED_LAW_TALISMAN.id(),
            ItemId::CURSED_DEATH_TALISMAN.id(),
            ItemId::CURSED_BLOOD_TALISMAN.id(),
        ];
        #[allow(unused_mut)]
        let mut this_enfeebled_talismans: Arr<i32> = arr![
            ItemId::ENFEEBLED_AIR_TALISMAN.id(),
            ItemId::ENFEEBLED_MIND_TALISMAN.id(),
            ItemId::ENFEEBLED_WATER_TALISMAN.id(),
            ItemId::ENFEEBLED_EARTH_TALISMAN.id(),
            ItemId::ENFEEBLED_FIRE_TALISMAN.id(),
            ItemId::ENFEEBLED_BODY_TALISMAN.id(),
            ItemId::ENFEEBLED_COSMIC_TALISMAN.id(),
            ItemId::ENFEEBLED_CHAOS_TALISMAN.id(),
            ItemId::ENFEEBLED_NATURE_TALISMAN.id(),
            ItemId::ENFEEBLED_LAW_TALISMAN.id(),
            ItemId::ENFEEBLED_DEATH_TALISMAN.id(),
            ItemId::ENFEEBLED_BLOOD_TALISMAN.id(),
        ];
        #[allow(unused_mut)]
        let mut this_talisman_ids: Map<i32, i32> = {
            let made = Map::hash();
            // TODO
            // ItemId.LAW_RUNE.id(),
            // ItemId.DEATH_RUNE.id(),
            // ItemId.BLOOD_RUNE.id()
            made.put(ItemId::FIRE_RUNE.id(), ItemId::FIRE_TALISMAN.id());
            made.put(ItemId::WATER_RUNE.id(), ItemId::WATER_TALISMAN.id());
            made.put(ItemId::AIR_RUNE.id(), ItemId::AIR_TALISMAN.id());
            made.put(ItemId::EARTH_RUNE.id(), ItemId::EARTH_TALISMAN.id());
            made.put(ItemId::MIND_RUNE.id(), ItemId::MIND_TALISMAN.id());
            made.put(ItemId::BODY_RUNE.id(), ItemId::BODY_TALISMAN.id());
            made.put(ItemId::COSMIC_RUNE.id(), ItemId::COSMIC_TALISMAN.id());
            made.put(ItemId::CHAOS_RUNE.id(), ItemId::CHAOS_TALISMAN.id());
            made.put(ItemId::NATURE_RUNE.id(), ItemId::NATURE_TALISMAN.id());
            // TODO
            // put(ItemId.LAW_RUNE.id(), ItemId.LAW_TALISMAN.id());
            // put(ItemId.DEATH_RUNE.id(), ItemId.DEATH_TALISMAN.id());
            // put(ItemId.BLOOD_RUNE.id(), ItemId.BLOOD_TALISMAN.id());
            made
        };
        #[allow(unused_mut)]
        let mut this_level_index: i32 = 0;
        #[allow(unused_mut)]
        let mut this_exp_index: i32 = 1;
        #[allow(unused_mut)]
        let mut this_talisman_information: Map<i32, Arr<i32>> = {
            let made = Map::hash();
            made.put(ItemId::AIR_TALISMAN.id(), arr![1, 16,]);
            made.put(ItemId::MIND_TALISMAN.id(), arr![2, 18,]);
            made.put(ItemId::WATER_TALISMAN.id(), arr![5, 20,]);
            made.put(ItemId::EARTH_TALISMAN.id(), arr![9, 22,]);
            made.put(ItemId::FIRE_TALISMAN.id(), arr![14, 24,]);
            made.put(ItemId::BODY_TALISMAN.id(), arr![20, 26,]);
            made.put(ItemId::COSMIC_TALISMAN.id(), arr![27, 28,]);
            made.put(ItemId::CHAOS_TALISMAN.id(), arr![35, 30,]);
            made.put(ItemId::NATURE_TALISMAN.id(), arr![44, 32,]);
            // TODO
            // put(ItemId.LAW_TALISMAN.id(), new int[]{54, 34});
            // put(ItemId.DEATH_TALISMAN.id(), new int[]{65, 36});
            // put(ItemId.BLOOD_TALISMAN.id(), new int[]{77, 38});
            made
        };
        #[allow(unused_mut)]
        let mut this_air_altar: i32 = 1190;
        #[allow(unused_mut)]
        let mut this_mind_altar: i32 = 1192;
        #[allow(unused_mut)]
        let mut this_water_altar: i32 = 1194;
        #[allow(unused_mut)]
        let mut this_earth_altar: i32 = 1196;
        #[allow(unused_mut)]
        let mut this_fire_altar: i32 = 1198;
        #[allow(unused_mut)]
        let mut this_body_altar: i32 = 1200;
        #[allow(unused_mut)]
        let mut this_cosmic_altar: i32 = 1202;
        #[allow(unused_mut)]
        let mut this_chaos_altar: i32 = 1204;
        #[allow(unused_mut)]
        let mut this_nature_altar: i32 = 1206;
        #[allow(unused_mut)]
        let mut this_law_altar: i32 = 1208;
        #[allow(unused_mut)]
        let mut this_death_altar: i32 = 1210;
        #[allow(unused_mut)]
        let mut this_blood_altar: i32 = 1212;
        #[allow(unused_mut)]
        let mut this_altar_talismans: Map<i32, Arr<i32>> = {
            let made = Map::hash();
            made.put(
                this_air_altar,
                arr![ItemId::AIR_TALISMAN.id(), ItemId::CURSED_AIR_TALISMAN.id(), ItemId::ENFEEBLED_AIR_TALISMAN.id(),],
            );
            made.put(
                this_mind_altar,
                arr![
                    ItemId::MIND_TALISMAN.id(),
                    ItemId::CURSED_MIND_TALISMAN.id(),
                    ItemId::ENFEEBLED_MIND_TALISMAN.id(),
                ],
            );
            made.put(
                this_water_altar,
                arr![
                    ItemId::WATER_TALISMAN.id(),
                    ItemId::CURSED_WATER_TALISMAN.id(),
                    ItemId::ENFEEBLED_WATER_TALISMAN.id(),
                ],
            );
            made.put(
                this_earth_altar,
                arr![
                    ItemId::EARTH_TALISMAN.id(),
                    ItemId::CURSED_EARTH_TALISMAN.id(),
                    ItemId::ENFEEBLED_EARTH_TALISMAN.id(),
                ],
            );
            made.put(
                this_fire_altar,
                arr![
                    ItemId::FIRE_TALISMAN.id(),
                    ItemId::CURSED_FIRE_TALISMAN.id(),
                    ItemId::ENFEEBLED_FIRE_TALISMAN.id(),
                ],
            );
            made.put(
                this_body_altar,
                arr![
                    ItemId::BODY_TALISMAN.id(),
                    ItemId::CURSED_BODY_TALISMAN.id(),
                    ItemId::ENFEEBLED_BODY_TALISMAN.id(),
                ],
            );
            made.put(
                this_cosmic_altar,
                arr![
                    ItemId::COSMIC_TALISMAN.id(),
                    ItemId::CURSED_COSMIC_TALISMAN.id(),
                    ItemId::ENFEEBLED_COSMIC_TALISMAN.id(),
                ],
            );
            made.put(
                this_chaos_altar,
                arr![
                    ItemId::CHAOS_TALISMAN.id(),
                    ItemId::CURSED_CHAOS_TALISMAN.id(),
                    ItemId::ENFEEBLED_CHAOS_TALISMAN.id(),
                ],
            );
            made.put(
                this_nature_altar,
                arr![
                    ItemId::NATURE_TALISMAN.id(),
                    ItemId::CURSED_NATURE_TALISMAN.id(),
                    ItemId::ENFEEBLED_NATURE_TALISMAN.id(),
                ],
            );
            made.put(
                this_law_altar,
                arr![ItemId::LAW_TALISMAN.id(), ItemId::CURSED_LAW_TALISMAN.id(), ItemId::ENFEEBLED_LAW_TALISMAN.id(),],
            );
            made.put(
                this_death_altar,
                arr![
                    ItemId::DEATH_TALISMAN.id(),
                    ItemId::CURSED_DEATH_TALISMAN.id(),
                    ItemId::ENFEEBLED_DEATH_TALISMAN.id(),
                ],
            );
            made.put(
                this_blood_altar,
                arr![
                    ItemId::BLOOD_TALISMAN.id(),
                    ItemId::CURSED_BLOOD_TALISMAN.id(),
                    ItemId::ENFEEBLED_BLOOD_TALISMAN.id(),
                ],
            );
            made
        };
        #[allow(unused_mut)]
        let mut this_bind_altars: Arr<i32> =
            arr![1191, 1193, 1195, 1197, 1199, 1201, 1203, 1205, 1207, 1209, 1211, 1213,];
        Ok(Rc::new_cyclic(|me| Runecraft {
            me: me.clone(),
            runes: Field::new(this_runes),
            talismans: Field::new(this_talismans),
            cursed_talismans: Field::new(this_cursed_talismans),
            enfeebled_talismans: Field::new(this_enfeebled_talismans),
            talisman_ids: Field::new(this_talisman_ids),
            level_index: Field::new(this_level_index),
            exp_index: Field::new(this_exp_index),
            talisman_information: Field::new(this_talisman_information),
            air_altar: Field::new(this_air_altar),
            mind_altar: Field::new(this_mind_altar),
            water_altar: Field::new(this_water_altar),
            earth_altar: Field::new(this_earth_altar),
            fire_altar: Field::new(this_fire_altar),
            body_altar: Field::new(this_body_altar),
            cosmic_altar: Field::new(this_cosmic_altar),
            chaos_altar: Field::new(this_chaos_altar),
            nature_altar: Field::new(this_nature_altar),
            law_altar: Field::new(this_law_altar),
            death_altar: Field::new(this_death_altar),
            blood_altar: Field::new(this_blood_altar),
            altar_talismans: Field::new(this_altar_talismans),
            bind_altars: Field::new(this_bind_altars),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Runecraft> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn chisel_talisman(&self, cx: &Cx, player: Player) -> Result<()> {
        let chisel: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                ItemId::CHISEL.id(),
                Some(false),
            )?,
        )?;
        if chisel.is_none() {
            return Ok(());
        }
        let repeat: i32 =
            player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::RUNE_STONE.id(), Some(false))?;
        if repeat <= 0 {
            return Ok(());
        }
        startbatch(cx, repeat)?;
        self.batch_chisel(cx, player, chisel).await?;
        Ok(())
    }
    pub async fn batch_chisel(&self, cx: &Cx, player: Player, chisel: Option<Item>) -> Result<()> {
        if self.check_fatigued(cx, player)? {
            return Ok(());
        }
        let runestone: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                ItemId::RUNE_STONE.id(),
                Some(false),
            )?,
        )?;
        if runestone.is_none() {
            return Ok(());
        }
        thinkbubble(cx, chisel)?;
        let _ = player.get_carried_items(cx)?.remove(cx, runestone)?;
        delay_none(cx).await?;
        player.message(cx, Some("You chisel the rune stone into a talisman."))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new(cx, ItemId::UNCHARGED_TALISMAN.id())?))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 20, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_chisel(cx, player, chisel)).await?;
        }
        Ok(())
    }
    pub async fn imbue_talisman(&self, cx: &Cx, player: Player, rune: Item) -> Result<()> {
        let repeat: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
            cx,
            ItemId::UNCHARGED_TALISMAN.id(),
            Some(false),
        )?;
        if repeat <= 0 {
            return Ok(());
        }
        startbatch(cx, repeat)?;
        self.batch_imbue(cx, player, Some(rune)).await?;
        Ok(())
    }
    pub async fn batch_imbue(&self, cx: &Cx, player: Player, mut rune: Option<Item>) -> Result<()> {
        if self.check_fatigued(cx, player)? {
            return Ok(());
        }
        let talisman_id: i32 = self.talisman_ids.get().get_or_default(&nn(&rune)?.get_catalog_id(cx)?, -1);
        if talisman_id <= 0 {
            return Ok(());
        }
        if player.get_level(cx, skill::runecraft(cx)?.id(cx)?)?
            < nn(&self.talisman_information.get().get(&talisman_id))?.get(self.level_index.get())?
        {
            mes(
                cx,
                &[format!(
                    "You must be at least level {} to imbue that",
                    nn(&self.talisman_information.get().get(&talisman_id))?.get(self.level_index.get())?
                )
                .as_str()],
            )?;
            delay(cx, 3).await?;
            return Ok(());
        }
        let talisman: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                ItemId::UNCHARGED_TALISMAN.id(),
                Some(false),
            )?,
        )?;
        rune = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&rune)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if talisman.is_none() || rune.is_none() {
            return Ok(());
        }
        if nn(&rune)?.get_amount(cx)? < 10 {
            // 10 runes to imbue a talisman.
            mes(cx, &["You do not have enough runes to imbue that talisman!"])?;
            delay(cx, 3).await?;
            return Ok(());
        }
        let imbued: Item = Item::new(cx, talisman_id)?;
        thinkbubble(cx, talisman)?;
        let _ = player.get_carried_items(cx)?.remove(cx, talisman)?;
        let _ = player
            .get_carried_items(cx)?
            .remove(cx, Some(Item::new_i32_i32(cx, nn(&rune)?.get_catalog_id(cx)?, 10)?))?;
        delay_none(cx).await?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(imbued))?;
        player.inc_exp(
            cx,
            skill::runecraft(cx)?.id(cx)?,
            nn(&self.talisman_information.get().get(&talisman_id))?.get(self.exp_index.get())?,
            true,
        )?;
        player.message(
            cx,
            Some(&format!(
                "You imbue the uncharged talisman and create a {}",
                nn(&imbued.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
            )),
        )?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_imbue(cx, player, rune)).await?;
        }
        Ok(())
    }
    pub fn check_fatigued(&self, cx: &Cx, player: Player) -> Result<bool> {
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too fatigued to do that."))?;
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub fn get_rune_multiplier(&self, cx: &Cx, player: Player, rune_id: i32) -> Result<i32> {
        let mut ret_val: i32 = 1;
        match ItemId::get_by_id(cx, rune_id)? {
            ItemId::AIR_RUNE => {
                ret_val = (((get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? as f64) / 11.0).floor()
                    as i32)
                    + 1;
                if ret_val > 10 {
                    ret_val = 10;
                }
            }
            ItemId::MIND_RUNE => {
                ret_val = (((get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? as f64) / 14.0).floor()
                    as i32)
                    + 1;
                if ret_val > 8 {
                    ret_val = 8;
                }
            }
            ItemId::WATER_RUNE => {
                ret_val = (((get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? as f64) / 19.0).floor()
                    as i32)
                    + 1;
                if ret_val > 6 {
                    ret_val = 6;
                }
            }
            ItemId::EARTH_RUNE => {
                ret_val = (((get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? as f64) / 26.0).floor()
                    as i32)
                    + 1;
                if ret_val > 4 {
                    ret_val = 4;
                }
            }
            ItemId::FIRE_RUNE => {
                ret_val = (((get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? as f64) / 35.0).floor()
                    as i32)
                    + 1;
                if ret_val > 3 {
                    ret_val = 3;
                }
            }
            ItemId::BODY_RUNE => {
                ret_val = (((get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? as f64) / 46.0).floor()
                    as i32)
                    + 1;
                if ret_val > 3 {
                    ret_val = 3;
                }
            }
            ItemId::COSMIC_RUNE => {
                ret_val = if get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? >= 59 { 2 } else { 1 };
            }
            ItemId::CHAOS_RUNE => {
                ret_val = if get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? >= 74 { 2 } else { 1 };
            }
            ItemId::NATURE_RUNE => {
                ret_val = if get_current_level(cx, Some(player), skill::runecraft(cx)?.id(cx)?)? >= 91 { 2 } else { 1 };
            }
            _ => {}
        }
        return Ok(ret_val);
    }
}
impl OpLocTrigger for Runecraft {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        if (obj.get_id(cx)? < 1190) || (obj.get_id(cx)? > 1213) {
            return Ok(false);
        }
        let def: Option<ObjectRunecraftDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_runecraft_def(cx, obj.get_id(cx)?)?;
        if def.is_some() {
            match ItemId::get_by_id(cx, nn(&def)?.get_rune_id(cx)?)? {
                ItemId::AIR_RUNE
                | ItemId::MIND_RUNE
                | ItemId::WATER_RUNE
                | ItemId::EARTH_RUNE
                | ItemId::FIRE_RUNE
                | ItemId::BODY_RUNE
                | ItemId::COSMIC_RUNE
                | ItemId::CHAOS_RUNE
                | ItemId::NATURE_RUNE
                | ItemId::LAW_RUNE
                | ItemId::DEATH_RUNE
                | ItemId::BLOOD_RUNE => {
                    return Ok(true);
                }
                _ => {
                    return Ok(false);
                }
            }
        } else {
            if fastrsc_java::string::equals_ignore_case(&command, "enter") {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let def: Option<ObjectRunecraftDef> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_object_runecraft_def(cx, obj.get_id(cx)?)?;
            if fastrsc_java::string::equals_ignore_case(&command, "enter") {
                let mut held_talisman: i32 = -1;
                if self.altar_talismans.get().get(&obj.get_id(cx)?).is_none() {
                    return Ok(());
                }
                for talisman_id in nn(&self.altar_talismans.get().get(&obj.get_id(cx)?))?.to_vec() {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, talisman_id, Some(false))? {
                        held_talisman = talisman_id;
                        break;
                    }
                }
                if held_talisman != (-1) {
                    self.on_use_loc(cx, player, obj, Item::new_i32_i32(cx, held_talisman, 1)?).await?;
                } else {
                    player.message(cx, Some("You can't enter this place"))?;
                }
            } else if def.is_some() {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? != (-1) {
                    player.message(cx, Some("You need to complete Rune Mysteries first. How did you get here?"))?;
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RUNE_STONE.id(), Some(false))? {
                    player.message(cx, Some("You have no rune stones to bind."))?;
                    return Ok(());
                }
                // Get the proper talisman type for the altar
                let mut talisman_index: i32 = -1;
                {
                    let mut i: i32 = 0;
                    while i < self.bind_altars.get().len() {
                        if obj.get_id(cx)? == self.bind_altars.get().get(i)? {
                            talisman_index = i;
                            break;
                        }
                        i += 1;
                    }
                }
                // Check to see if the player has one of the fancy talismans
                let mut multiplier: i32 = 1;
                let mut level_add: i32 = 0;
                let mut cursed: bool = false;
                let mut enfeebled: bool = false;
                if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    self.enfeebled_talismans.get().get(talisman_index)?,
                    Some(false),
                )? {
                    multiplier = 5;
                    level_add = 14;
                    enfeebled = true;
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    self.cursed_talismans.get().get(talisman_index)?,
                    Some(false),
                )? {
                    multiplier = 2;
                    level_add = 7;
                    cursed = true;
                }
                // Check to see if they have a talisman
                // cursed == enfeebled would mean both are false,
                // thus they are not carrying either special type.
                if (cursed == enfeebled)
                    && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        self.talismans.get().get(talisman_index)?,
                        Some(false),
                    )? <= 0)
                {
                    player.message(cx, Some("You need a talisman to use the power of this altar"))?;
                    return Ok(());
                }
                if player.get_skills(cx)?.get_level(cx, skill::runecraft(cx)?.id(cx)?)?
                    < nn(&def)?.get_required_lvl(cx)?
                {
                    player.message(cx, Some("You require more skill to use this altar."))?;
                    return Ok(());
                }
                if cursed || enfeebled {
                    if player.get_skills(cx)?.get_level(cx, skill::runecraft(cx)?.id(cx)?)?
                        < (nn(&def)?.get_required_lvl(cx)? + level_add)
                    {
                        player.message(cx, Some("You require more skill to use this talisman with this altar."))?;
                        return Ok(());
                    }
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::CROWN_OF_THE_ARTISAN.id())?
                    {
                        player.message(
                            cx,
                            Some(&format!(
                                "As you attempt to bind the temple's power into {} runes",
                                nn(&def)?.get_rune_name(cx)?
                            )),
                        )?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("You feel a conflict between the magic of your crown and talisman"))?;
                        return Ok(());
                    }
                }
                player.message(
                    cx,
                    Some(&format!("You bind the temple's power into {} runes.", nn(&def)?.get_rune_name(cx)?)),
                )?;
                let mut success_count: i32 = 0;
                let repeat_times: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    ItemId::RUNE_STONE.id(),
                    Some(false),
                )?;
                for loop_ in 0..repeat_times {
                    let mut i: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                        cx,
                        player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                            cx,
                            ItemId::RUNE_STONE.id(),
                            Some(false),
                        )?,
                    )?;
                    if i.is_none() {
                        break;
                    }
                    let _ = player.get_carried_items(cx)?.remove(cx, i)?;
                    // Don't get any runes if they have an enfeebled talisman
                    if !enfeebled {
                        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(
                            cx,
                            Some(Item::new_i32_i32(
                                cx,
                                nn(&def)?.get_rune_id(cx)?,
                                self.get_rune_multiplier(cx, player, nn(&def)?.get_rune_id(cx)?)?,
                            )?),
                        )?;
                    }
                    success_count += 1;
                }
                if cursed {
                    let talisman: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                        cx,
                        player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                            cx,
                            self.cursed_talismans.get().get(talisman_index)?,
                            Some(false),
                        )?,
                    )?;
                    // If they try to pull a fast one and not have the talisman,
                    // we'll just put the multiplier back to 1.
                    if talisman.is_none() {
                        multiplier = 1;
                    } else {
                        // Cursed talisman gets destroyed.
                        let _ = player.get_carried_items(cx)?.remove(cx, talisman)?;
                        player.message(cx, Some("Your talisman crumbles to dust"))?;
                    }
                } else if enfeebled {
                    let talisman: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                        cx,
                        player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                            cx,
                            self.enfeebled_talismans.get().get(talisman_index)?,
                            Some(false),
                        )?,
                    )?;
                    // If they try to pull a fast one and not have the talisman,
                    // we'll just put the multiplier back to 1.
                    if talisman.is_none() {
                        multiplier = 1;
                    } else {
                        // Enfeebled talisman gets destroyed.
                        // Player's Runecraft level is lowered by 15%.
                        let _ = player.get_carried_items(cx)?.remove(cx, talisman)?;
                        player.message(cx, Some("The runes crumble to dust"))?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("And your talisman explodes!"))?;
                        say_player_str(cx, player, "ouch").await?;
                        player.message(cx, Some("You feel strange"))?;
                        let subtract_level: i32 = fastrsc_java::number::round(
                            (player.get_skills(cx)?.get_level(cx, skill::runecraft(cx)?.id(cx)?)? as f64) * 0.15,
                        ) as i32;
                        let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                        player.get_skills(cx)?.set_level_i32_i32_bool(
                            cx,
                            skill::runecraft(cx)?.id(cx)?,
                            (player.get_skills(cx)?.get_level(cx, skill::runecraft(cx)?.id(cx)?)? - subtract_level),
                            send_update,
                        )?;
                        player.damage(cx, 3)?;
                        if !send_update {
                            player.get_skills(cx)?.send_update_all(cx)?;
                        }
                    }
                }
                player.inc_exp(
                    cx,
                    skill::runecraft(cx)?.id(cx)?,
                    (nn(&def)?.get_exp(cx)? * success_count) * multiplier,
                    true,
                )?;
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for Runecraft {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        let chisel: bool =
            (item1.get_catalog_id(cx)? == ItemId::CHISEL.id()) || (item2.get_catalog_id(cx)? == ItemId::CHISEL.id());
        let runestone: bool = (item1.get_catalog_id(cx)? == ItemId::RUNE_STONE.id())
            || (item2.get_catalog_id(cx)? == ItemId::RUNE_STONE.id());
        let rune: bool = data_conversions::in_array(cx, Some(self.runes.get()), item1.get_catalog_id(cx)?)?
            || data_conversions::in_array(cx, Some(self.runes.get()), item2.get_catalog_id(cx)?)?;
        let talisman: bool = (item1.get_catalog_id(cx)? == ItemId::UNCHARGED_TALISMAN.id())
            || (item2.get_catalog_id(cx)? == ItemId::UNCHARGED_TALISMAN.id());
        return Ok((chisel && runestone) || (rune && talisman));
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let chisel: bool = (item1.get_catalog_id(cx)? == ItemId::CHISEL.id())
                || (item2.get_catalog_id(cx)? == ItemId::CHISEL.id());
            let runestone: bool = (item1.get_catalog_id(cx)? == ItemId::RUNE_STONE.id())
                || (item2.get_catalog_id(cx)? == ItemId::RUNE_STONE.id());
            if chisel && runestone {
                self.chisel_talisman(cx, player).await?;
                return Ok(());
            }
            let rune: bool = data_conversions::in_array(cx, Some(self.runes.get()), item1.get_catalog_id(cx)?)?
                || data_conversions::in_array(cx, Some(self.runes.get()), item2.get_catalog_id(cx)?)?;
            let talisman: bool = (item1.get_catalog_id(cx)? == ItemId::UNCHARGED_TALISMAN.id())
                || (item2.get_catalog_id(cx)? == ItemId::UNCHARGED_TALISMAN.id());
            if rune && talisman {
                if item1.get_catalog_id(cx)? == ItemId::UNCHARGED_TALISMAN.id() {
                    self.imbue_talisman(cx, player, item2).await?;
                } else {
                    self.imbue_talisman(cx, player, item1).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for Runecraft {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        if self.altar_talismans.get().get(&obj.get_id(cx)?).is_none() {
            return Ok(false);
        }
        for talisman_id in nn(&self.altar_talismans.get().get(&obj.get_id(cx)?))?.to_vec() {
            if item.get_catalog_id(cx)? == talisman_id {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? != (-1) {
                player.message(cx, Some("You need to complete Rune Mysteries first."))?;
                return Ok(());
            }
            player.message(cx, Some("You feel a powerful force take hold of you..."))?;
            delay_none(cx).await?;
            match obj.get_id(cx)? {
1190 /* AIR_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 985, 19, false)?;
}
1192 /* MIND_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 934, 14, false)?;
}
1194 /* WATER_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 986, 63, false)?;
}
1196 /* EARTH_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 934, 70, false)?;
}
1198 /* FIRE_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 887, 26, false)?;
}
1200 /* BODY_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 893, 71, false)?;
}
1202 /* COSMIC_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 839, 26, false)?;
}
1204 /* CHAOS_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 826, 90, false)?;
}
1206 /* NATURE_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 787, 29, false)?;
}
1208 /* LAW_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 790, 69, false)?;
}
1210 /* DEATH_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 934, 14, false)?;
}
1212 /* BLOOD_ALTAR */ => {
player.teleport_i32_i32_bool(cx, 743, 22, false)?;
}
_ => {}
}
            Ok(())
        })
    }
}
// Air
// Mind
// Water
// Earth
// Fire
// Body
// Cosmic
// Chaos
// Nature
// Law
// Death
// Blood
