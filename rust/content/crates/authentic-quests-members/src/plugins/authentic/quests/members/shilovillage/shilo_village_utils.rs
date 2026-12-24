// Translated from fastrsc/content/plugins/authentic/quests/members/shilovillage/ShiloVillageUtils.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ShiloVillageUtils {
    me: Weak<ShiloVillageUtils>,
}
impl ShiloVillageUtils {
    pub fn new(cx: &Cx) -> Result<Rc<ShiloVillageUtils>> {
        Ok(Rc::new_cyclic(|me| ShiloVillageUtils { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShiloVillageUtils> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn bumpy_dirt_holder(cx: &Cx, player: Player) -> Result<()> {
        player.message(cx, Some("Do you want to try to crawl through the fissure?"))?;
        if player.get_cache(cx)?.has_key(cx, Some("SV_DIG_ROPE"))? {
            player.message(cx, Some("You see that a rope is attached nearby"))?;
        }
        let menu: i32 =
            multi_player_strs(cx, player, &["Yes, I'll give it a go!", "No thanks, it looks a bit dark!"]).await?;
        if menu == 0 {
            player.message(cx, Some("You start to contort your body..."))?;
            mes(cx, &["With some dificulty you manage to push your body"])?;
            delay(cx, 3).await?;
            mes(cx, &["through the small crack in the rock."])?;
            delay(cx, 3).await?;
            if !player.get_cache(cx)?.has_key(cx, Some("SV_DIG_ROPE"))? {
                ShiloVillageUtils::fissure_fall(cx, Some(player), 0).await?;
            } else {
                mes(cx, &["You squeeze through the fissure in the granite"])?;
                delay(cx, 3).await?;
                mes(cx, &["And once through, you cleverly use the rope to slowly lower"])?;
                delay(cx, 3).await?;
                mes(cx, &["yourself to the floor."])?;
                delay(cx, 3).await?;
                say(cx, Some(player), None, &["Yay!"]).await?;
                player.teleport(cx, 352, 3650)?;
                ShiloVillageUtils::fissure_floor(cx, Some(player))?;
            }
        } else if menu == 1 {
            player.message(cx, Some("You think better of attempting to squeeze your body into the fissure."))?;
            say(cx, Some(player), None, &["It looked very dangerous, and dark...", "scarey!"]).await?;
        }
        Ok(())
    }
    /// The fall through the fissure without the rope from {@code from} (ShiloVillageUtils.java:37-55, :66-69): before each
    /// step's waits the record names the next step, and it is cleared as the player is given the floor's experience. A
    /// deliberate deviation (design §2, D-resumable-crossings): a save part-way is run on from there at the next login.
    pub async fn fissure_fall(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                mes(cx, &["As you squeeze out of the hole..."])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 1)?;
                delay(cx, 3).await?;
                nn(&player)?.message(cx, Some("you realise that there is a huge drop underneath you"))?;
                nn(&player)?.message(cx, Some("You begin falling...."))?;
                nn(&player)?.teleport(cx, 380, 3692)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 2)?;
                delay_none(cx).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 3)?;
                say(cx, player, None, &["Ahhhhh!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                nn(&player)?.message(cx, Some("Your body is battered as you hit the cavern walls."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 4)?;
                say(cx, player, None, &["Ooooff!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 5)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 352, 3650)?;
                nn(&player)?.damage(
                    cx,
                    (((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                mes(cx, &["You hit the floor and it knocks the wind out of you!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 6)?;
                delay(cx, 3).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.message(cx, Some("you realise that there is a huge drop underneath you"))?;
                nn(&player)?.message(cx, Some("You begin falling...."))?;
                nn(&player)?.teleport(cx, 380, 3692)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 2)?;
                delay_none(cx).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 3)?;
                say(cx, player, None, &["Ahhhhh!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                nn(&player)?.message(cx, Some("Your body is battered as you hit the cavern walls."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 4)?;
                say(cx, player, None, &["Ooooff!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 5)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 352, 3650)?;
                nn(&player)?.damage(
                    cx,
                    (((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                mes(cx, &["You hit the floor and it knocks the wind out of you!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 6)?;
                delay(cx, 3).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 3)?;
                say(cx, player, None, &["Ahhhhh!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                nn(&player)?.message(cx, Some("Your body is battered as you hit the cavern walls."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 4)?;
                say(cx, player, None, &["Ooooff!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 5)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 352, 3650)?;
                nn(&player)?.damage(
                    cx,
                    (((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                mes(cx, &["You hit the floor and it knocks the wind out of you!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 6)?;
                delay(cx, 3).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                nn(&player)?.damage(cx, 1)?;
                nn(&player)?.message(cx, Some("Your body is battered as you hit the cavern walls."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 4)?;
                say(cx, player, None, &["Ooooff!"]).await?;
                nn(&player)?.damage(cx, 1)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 5)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 352, 3650)?;
                nn(&player)?.damage(
                    cx,
                    (((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                mes(cx, &["You hit the floor and it knocks the wind out of you!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 6)?;
                delay(cx, 3).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                nn(&player)?.damage(cx, 1)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 5)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 352, 3650)?;
                nn(&player)?.damage(
                    cx,
                    (((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                mes(cx, &["You hit the floor and it knocks the wind out of you!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 6)?;
                delay(cx, 3).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            5 => {
                nn(&player)?.teleport(cx, 352, 3650)?;
                nn(&player)?.damage(
                    cx,
                    (((get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 10.0) as i32,
                )?;
                mes(cx, &["You hit the floor and it knocks the wind out of you!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 6)?;
                delay(cx, 3).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            6 => {
                resumable_crossings::reached(cx, player, Crossing::SHILO_FISSURE_FALL, 7)?;
                say(cx, player, None, &["Ugghhhh!!"]).await?;
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            7 => {
                ShiloVillageUtils::fissure_floor(cx, player)?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    /// Down the fissure either way (ShiloVillageUtils.java:66-69).
    pub fn fissure_floor(cx: &Cx, player: Option<Player>) -> Result<()> {
        nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
        if nn(&player)?.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 2 {
            nn(&player)?.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE, 3)?;
        }
        Ok(())
    }
    pub fn succeed(cx: &Cx, player: Player, req: i32) -> Result<bool> {
        let mut level_difference: i32 = get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? - req;
        let percent: i32 = random(cx, 1, 100)?;
        if level_difference < 0 {
            return Ok(true);
        }
        if level_difference >= 15 {
            level_difference = 80;
        }
        if level_difference >= 20 {
            level_difference = 90;
        } else {
            level_difference = 30 + level_difference;
        }
        return Ok(percent <= level_difference);
    }
    // Zadimus: 589
    pub async fn drop_zadimus_corpse(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["You feel an uneartly compunction to bury this corpse!"])?;
        delay(cx, 3).await?;
        if nn(&player.get_location(cx)?)?.in_bounds(cx, 445, 749, 449, 753)? {
            mes(cx, &["You hear an unearthly moaning sound as you see"])?;
            delay(cx, 3).await?;
            mes(cx, &["an apparition materialises right in front of you."])?;
            delay(cx, 3).await?;
            let zadimus: Option<Npc> = addnpc(
                cx,
                player.get_world(cx)?,
                NpcId::ZADIMUS.id(),
                player.get_x(cx)?,
                player.get_y(cx)?,
                TimeUnit::SECONDS.to_millis(cx, 60)? as i32,
            )?;
            delay_none(cx).await?;
            if zadimus.is_some() {
                npcsay(cx, Some(player), zadimus, &["You have released me from my torture, and now I shall aid you"])
                    .await?;
                delay_none(cx).await?;
                npcsay(cx, Some(player), zadimus, &["You seek to dispell the one who tortured and killed me"]).await?;
                delay_none(cx).await?;
                npcsay(cx, Some(player), zadimus, &["Remember this..."]).await?;
                delay_none(cx).await?;
                npcsay(cx, Some(player), zadimus, &["'I am the key, but only kin may approach her.'"]).await?;
                mes(cx, &["The apparition disapears into the ground where you buried the corpse."])?;
                delay(cx, 3).await?;
                nn(&zadimus)?.remove(cx)?;
                mes(cx, &["You see the ground in front of you shake "])?;
                delay(cx, 3).await?;
                mes(cx, &["as a shard of bone forces its way to the surface."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("You take the bone shard and place it in your inventory."))?;
                // Buried, the corpse is gone by now: Bones takes the option too and removes it (Bones.java:22, :55).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ZADIMUS_CORPSE.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BONE_SHARD.id())?))?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 3 {
                    player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE, 4)?;
                }
            }
        } else {
            mes(cx, &["You hear a ghostly wailing sound coming from the corpse"])?;
            delay(cx, 3).await?;
            mes(cx, &["and a whispering voice says,"])?;
            delay(cx, 3).await?;
            player.message(cx, Some("'@yel@Zadimus: Let me rest in a sacred place and assist you I will'"))?;
        }
        Ok(())
    }
}
impl DropObjTrigger for ShiloVillageUtils {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::STONE_PLAQUE.id()),
                Obj::from(ItemId::CRUMPLED_SCROLL.id()),
                Obj::from(ItemId::TATTERED_SCROLL.id()),
                Obj::from(ItemId::ZADIMUS_CORPSE.id()),
                Obj::from(ItemId::BONE_KEY.id()),
                Obj::from(ItemId::BONE_BEADS.id()),
                Obj::from(ItemId::BONE_SHARD.id()),
                Obj::from(ItemId::LOCATING_CRYSTAL.id()),
                Obj::from(ItemId::BERVIRIUS_TOMB_NOTES.id()),
                Obj::from(ItemId::SWORD_POMMEL.id()),
                Obj::from(ItemId::RASHILIYA_CORPSE.id()),
                Obj::from(ItemId::BEADS_OF_THE_DEAD.id()),
            ],
        )?);
    }
    //533
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::RASHILIYA_CORPSE.id() {
                mes(cx, &["The remains of Rashiliyia look quite delicate."])?;
                delay(cx, 3).await?;
                mes(cx, &["You sense that a spirit needs to be put to rest."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("Are you sure that you want to drop the remains ?"))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I am sure.", "No, I'll keep hold of the remains."]).await?;
                if menu == 0 {
                    if player.get_cache(cx)?.has_key(cx, Some("dolmen_zombie"))? {
                        player.get_cache(cx)?.remove(cx, Some("dolmen_zombie"))?;
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("dolmen_skeleton"))? {
                        player.get_cache(cx)?.remove(cx, Some("dolmen_skeleton"))?;
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("dolmen_ghost"))? {
                        player.get_cache(cx)?.remove(cx, Some("dolmen_ghost"))?;
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::RASHILIYA_CORPSE.id())?))?;
                    mes(cx, &["You drop Rashiliyias remains on the ground."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The bones turn to dust and forms into the shape of a human figure."])?;
                    delay(cx, 3).await?;
                    let rash: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::RASHILIYIA.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        TimeUnit::SECONDS.to_millis(cx, 30)? as i32,
                    )?;
                    mes(cx, &["The figure turns to you and you hear a cackling, croaky voice on the air."])?;
                    delay(cx, 3).await?;
                    if rash.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            rash,
                            &["Many thanks for releasing me!", "Please excuse me, I must attend to my plans!"],
                        )
                        .await?;
                        nn(&rash)?.remove(cx)?;
                    }
                    player
                        .message(cx, Some("The figure turns and soars away quickly disapearing into the distance."))?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide to keep hold of Rashiliyias remains."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::BEADS_OF_THE_DEAD.id() {
                mes(cx, &["Are you sure you want to drop the Beads of the Dead?"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("It looks very rare and unique."))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'm sure.", "Nope, I've had second thoughts."]).await?;
                if menu == 0 {
                    mes(cx, &["As the necklace hits the floor, it disintigrates"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["into a puff of white powder."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("and you start to wonder if it ever really existed?"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::BEADS_OF_THE_DEAD.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide not to drop the Beads of the Dead."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::BONE_BEADS.id() {
                mes(cx, &["As the beads hit the floor, they disintegrate into"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("puffs of white powder."))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BONE_BEADS.id())?))?;
            } else if item.get_catalog_id(cx)? == ItemId::BERVIRIUS_TOMB_NOTES.id() {
                player.message(cx, Some("As you drop the delicate scrolls onto the floor, they"))?;
                player.message(cx, Some("disintegrate immediately."))?;
                if !player.get_cache(cx)?.has_key(cx, Some("dropped_writing"))? {
                    player.get_cache(cx)?.store(cx, Some("dropped_writing"), true)?;
                }
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::BERVIRIUS_TOMB_NOTES.id())?))?;
            } else if item.get_catalog_id(cx)? == ItemId::LOCATING_CRYSTAL.id() {
                player.message(cx, Some("Are you sure you want to drop this crystal?"))?;
                player.message(cx, Some("It looks very delicate and it may break."))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I am sure.", "No, I've reconsidered, I'll keep it!"]).await?;
                if menu == 0 {
                    mes(cx, &["As you drop the cystal, it hits a rock and explodes."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("You are lascerated by shards of glass."))?;
                    player.damage(cx, 10)?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::LOCATING_CRYSTAL.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide to keep the Locating Crystal "))?;
                    player.message(cx, Some("tucked into your inventory safe and sound."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::SWORD_POMMEL.id() {
                mes(cx, &["You drop the sword pommel on the floor."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("It turns to dust as soon as it hits the ground."))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SWORD_POMMEL.id())?))?;
            } else if item.get_catalog_id(cx)? == ItemId::BONE_KEY.id() {
                player.message(cx, Some("This looks quite valuable."))?;
                player.message(cx, Some("As you go to throw the item away"))?;
                player.message(cx, Some("Zadimus' words come to you again."))?;
                player.message(cx, Some("@yel@'I am the key, but only kin may approach her'"))?;
            } else if item.get_catalog_id(cx)? == ItemId::BONE_SHARD.id() {
                player.message(cx, Some("You cannot bring yourself to drop this item."))?;
                player.message(cx, Some("You remember the words that Zadimus said when he appeared"))?;
                player.message(cx, Some("in front of you."))?;
                player.message(cx, Some("@yel@'I am the key, but only kin may approach her."))?;
            } else if item.get_catalog_id(cx)? == ItemId::CRUMPLED_SCROLL.id() {
                player.message(cx, Some("This looks quite important, are you sure you want to drop it?"))?;
                let menu: i32 = multi_player_strs(cx, player, &["Yes, I'm sure.", "No, I think I'll keep it."]).await?;
                if menu == 0 {
                    player.message(cx, Some("As you drop the item, it gets carried off by the wind."))?;
                    player.message(cx, Some("never to be seen again."))?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CRUMPLED_SCROLL.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide against throwing the item away."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::TATTERED_SCROLL.id() {
                player.message(cx, Some("This looks quite important, are you sure you want to drop it?"))?;
                let menu: i32 = multi_player_strs(cx, player, &["Yes, I'm sure.", "No, I think I'll keep it."]).await?;
                if menu == 0 {
                    player.message(cx, Some("You decide to throw the item away."))?;
                    player.message(cx, Some("As you drop the item, it falls down a narrow crevice."))?;
                    player.message(cx, Some("never to be seen again."))?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TATTERED_SCROLL.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide against throwing the item away."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::ZADIMUS_CORPSE.id() {
                self.drop_zadimus_corpse(cx, player).await?;
            } else if item.get_catalog_id(cx)? == ItemId::STONE_PLAQUE.id() {
                player.message(cx, Some("This looks quite important, are you sure you want to drop it?"))?;
                let menu: i32 = multi_player_strs(cx, player, &["Yes, I'm sure.", "No, I think I'll keep it."]).await?;
                if menu == 0 {
                    player.message(cx, Some("As you drop the item, it bounces into a stream."))?;
                    player.message(cx, Some("never to be seen again."))?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::STONE_PLAQUE.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide against throwing the item away."))?;
                }
            }
            Ok(())
        })
    }
}
impl OpInvTrigger for ShiloVillageUtils {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::ZADIMUS_CORPSE.id()),
                Obj::from(ItemId::CRUMPLED_SCROLL.id()),
                Obj::from(ItemId::TATTERED_SCROLL.id()),
                Obj::from(ItemId::STONE_PLAQUE.id()),
                Obj::from(ItemId::BONE_SHARD.id()),
                Obj::from(ItemId::BERVIRIUS_TOMB_NOTES.id()),
                Obj::from(ItemId::LOCATING_CRYSTAL.id()),
                Obj::from(ItemId::BONE_KEY.id()),
                Obj::from(ItemId::RASHILIYA_CORPSE.id()),
            ],
        )?);
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // bury corpse
            if item.get_catalog_id(cx)? == ItemId::RASHILIYA_CORPSE.id() {
                player.message(cx, Some("Nothing interesting happens"))?;
            } else if item.get_catalog_id(cx)? == ItemId::BONE_KEY.id() {
                // bone key
                player.message(cx, Some("The key is intricately carved out of bone."))?;
            } else if item.get_catalog_id(cx)? == ItemId::LOCATING_CRYSTAL.id() {
                // activate crystal
                mes(cx, &["You feel the crystal trying to draw upon your spiritual energy."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("Do you want to let it."))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, that seems fine.", "No, it sounds a bit dangerous."]).await?;
                if menu == 0 {
                    if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? < 10 {
                        player.message(cx, Some("You have no spiritual energy that the crystal can draw from."))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You need to have at least 10 prayer points for it to work."))?;
                        return Ok(());
                    }
                    let object_x: i32 = 351;
                    //TODO: check ranges
                    if ((object_x - player.get_x(cx)?) <= 5) && ((object_x - player.get_x(cx)?) >= (-5)) {
                        player.message(cx, Some("The crystal blazes brilliantly."))?;
                        player.get_skills(cx)?.subtract_level(cx, skill::prayer(cx)?.id(cx)?, 1)?;
                    } else if ((object_x - player.get_x(cx)?) <= 7) && ((object_x - player.get_x(cx)?) >= (-7)) {
                        player.message(cx, Some("@yel@The crystal is very bright."))?;
                        player.get_skills(cx)?.subtract_level(cx, skill::prayer(cx)?.id(cx)?, 1)?;
                    } else if ((object_x - player.get_x(cx)?) <= 10) && ((object_x - player.get_x(cx)?) >= (-10)) {
                        player.message(cx, Some("@red@The crystal glows brightly"))?;
                        player.get_skills(cx)?.subtract_level(cx, skill::prayer(cx)?.id(cx)?, 1)?;
                    } else if ((object_x - player.get_x(cx)?) <= 20) && ((object_x - player.get_x(cx)?) >= (-20)) {
                        player.message(cx, Some("The crystal glows feintly"))?;
                        player.get_skills(cx)?.subtract_level(cx, skill::prayer(cx)?.id(cx)?, 1)?;
                    } else {
                        player.message(cx, Some("Nothing seems different about the Crystal."))?;
                        player.get_skills(cx)?.subtract_level(cx, skill::prayer(cx)?.id(cx)?, 2)?;
                    }
                } else if menu == 1 {
                    player.message(
                        cx,
                        Some("You decide not to allow the crystal to draw spiritual energy from your body."),
                    )?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::BERVIRIUS_TOMB_NOTES.id() {
                // read tomb notes
                player.message(cx, Some("This scroll is a collection of writings.."))?;
                delay(cx, 2).await?;
                player.message(
                    cx,
                    Some("Some of them are just scraps of papyrus with what looks like random scribblings."),
                )?;
                delay(cx, 2).await?;
                player.message(cx, Some("Which would you like to read?"))?;
                delay(cx, 2).await?;
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Tattered Yellow papyrus", "Decayed White papyrus", "Crusty Orange papyrus"],
                )
                .await?;
                if (menu >= 0) && (!player.get_cache(cx)?.has_key(cx, Some("read_tomb_notes"))?) {
                    player.get_cache(cx)?.store(cx, Some("read_tomb_notes"), true)?;
                }
                if menu == 0 {
                    action_sender::send_box(cx, Some(player), &"...and rest like your mother who is silent in the peace of her tomb far to the North of Ah Za Rhoon. Near the sea, and under the hills deep in the underground to watch all of nature from the darkness of her final resting place.".to_string(), false)?;
                } else if menu == 1 {
                    action_sender::send_box(cx, Some(player), &"...Rashiliyia did so love objects of beauty. Her tomb was adnorned with crystals that glowed brightly when near to each other.".to_string(), false)?;
                } else if menu == 2 {
                    action_sender::send_box(cx, Some(player), &"...the sphere is activated when power of a spiritual nature is expended upon it, this can be very draining on the body...".to_string(), false)?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::BONE_SHARD.id() {
                player.message(cx, Some("The words of Zadimus come back to you."))?;
                player.message(cx, Some("@yel@'I am the key, but only kin may approach her.'"))?;
            } else if item.get_catalog_id(cx)? == ItemId::ZADIMUS_CORPSE.id() {
                self.drop_zadimus_corpse(cx, player).await?;
            } else if item.get_catalog_id(cx)? == ItemId::CRUMPLED_SCROLL.id() {
                mes(cx, &["This looks like part of a scroll about Rashiliyia"])?;
                delay(cx, 3).await?;
                mes(cx, &["Would you like to read it?"])?;
                delay(cx, 3).await?;
                let menu: i32 = multi_player_strs(cx, player, &["Yes please!", "No thanks."]).await?;
                if menu == 0 {
                    action_sender::send_box(cx, Some(player), &"Rashiliyia's rage went unchecked.% %She killed without mercy for revenge of her sons life.% %Like a spectre through the night she entered houses and one by one quietly strangled life from the occupants.% %It is said that only a handful survived, protected by necklace wards to keep the Witch Queen at bay.".to_string(), true)?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide to leave the scroll well alone."))?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::TATTERED_SCROLL.id() {
                mes(cx, &["This looks like part of a scroll about someone called Berverius.."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("Would you like to read it?"))?;
                let menu: i32 = multi_player_strs(cx, player, &["Yes please.", "No thanks."]).await?;
                if menu == 0 {
                    action_sender::send_box(cx, Some(player), &"Bervirius, song of King Danthalas, was killed in battle.% %His devout Mother Rashiliyia was so heartbroken that she% swore fealty to Zamorak if he would return her son to her.% %Bervirius returned as an undead creature and terrorized the King and Queen. Many guards died fighting the Undead Berverious, eventually the undead Bervirius was set on fire and soon only the bones remained.% %His remains were taken far to the South, and then towards the setting sun to a tomb that is surrounded by and level with the sea. The only remedy for containing the spirits of witches and undead.".to_string(), true)?;
                } else if menu == 1 {
                    player.message(
                        cx,
                        Some(
                            "You decide not to open the scroll but instead put it carefully back into your inventory.",
                        ),
                    )?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::STONE_PLAQUE.id() {
                mes(cx, &["The markings are very intricate. It's a very strange language."])?;
                delay(cx, 3).await?;
                mes(cx, &["The meaning of it evades you though."])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for ShiloVillageUtils {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(((i.get_id(cx)? == ItemId::COINS.id()) && (i.get_x(cx)? == 358)) && (i.get_y(cx)? == 3626));
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((i.get_id(cx)? == ItemId::COINS.id()) && (i.get_x(cx)? == 358)) && (i.get_y(cx)? == 3626) {
                if player.get_cache(cx)?.has_key(cx, Some("coins_shilo_cave"))? {
                    i.remove(cx)?;
                    give(cx, Some(player), ItemId::COINS.id(), 10)?;
                    player.message(cx, Some("The coins turn to dust in your hand..."))?;
                } else {
                    mes(cx, &["As soon as you touch the coins..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You hear the grinding sound of bones"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("against stone as you see skeletons and "))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Zombies rising up out of the ground."))?;
                    addnpc(cx, player.get_world(cx)?, 40, player.get_x(cx)? - 1, player.get_y(cx)? + 1, 60000)?;
                    addnpc(cx, player.get_world(cx)?, 40, player.get_x(cx)? - 1, player.get_y(cx)? - 1, 60000)?;
                    addnpc(cx, player.get_world(cx)?, 542, player.get_x(cx)? + 2, player.get_y(cx)? + 1, 60000)?;
                    addnpc(cx, player.get_world(cx)?, 542, player.get_x(cx)? + 1, player.get_y(cx)? - 1, 60000)?;
                    player.message(cx, Some("The coins turn to dust in your hands."))?;
                    player.get_cache(cx)?.store(cx, Some("coins_shilo_cave"), true)?;
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for ShiloVillageUtils {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        //chisel and pommel sword / bone beads and wire / chisel and bone shard
        return Ok((compare_items_ids(cx, item1, item2, ItemId::CHISEL.id(), ItemId::SWORD_POMMEL.id())?
            || compare_items_ids(cx, item1, item2, ItemId::BONE_BEADS.id(), ItemId::BRONZE_WIRE.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::CHISEL.id(), ItemId::BONE_SHARD.id())?);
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
            if compare_items_ids(cx, item1, item2, ItemId::BONE_BEADS.id(), ItemId::BRONZE_WIRE.id())? {
                if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 20 {
                    player.message(cx, Some("You need a level of 20 Crafting to craft this."))?;
                    return Ok(());
                }
                mes(cx, &["You successfully craft the beads and Bronze Wire "])?;
                delay(cx, 3).await?;
                player.message(cx, Some("into a necklace which you name, 'Beads of the dead'"))?;
                // The wire or the beads may be gone by the end of the crafting, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::BRONZE_WIRE.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::BONE_BEADS.id(), 1)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BRONZE_WIRE.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BONE_BEADS.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BEADS_OF_THE_DEAD.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::CHISEL.id(), ItemId::BONE_SHARD.id())? {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.message(cx, Some("You're not quite sure what to make with this."))?;
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("can_chisel_bone"))? {
                    if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 20 {
                        player.message(cx, Some("You need a level of 20 Crafting to craft this."))?;
                        return Ok(());
                    }
                    mes(cx, &["Remembering Zadimus' words and the strange bone lock,"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you start to craft the bone."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("You succesfully make a key out of the bone shard."))?;
                    // The bone shard may be gone by the end of the crafting, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BONE_SHARD.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BONE_KEY.id())?))?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 35, true)?;
                } else {
                    mes(cx, &["You're not quite sure what to make with this."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("Perhaps it will come to you as you discover more about Rashiliyia?"))?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::CHISEL.id(), ItemId::SWORD_POMMEL.id())? {
                if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 20 {
                    player.message(cx, Some("You need a level of 20 Crafting to craft this."))?;
                    return Ok(());
                }
                mes(cx, &["You prepare the ivory pommel and the chisel to start crafting..."])?;
                delay(cx, 3).await?;
                mes(cx, &["You successfully craft some of the ivory into beads."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("They may look good as part of a necklace."))?;
                // The pommel may be gone by the end of the crafting, a deliberate deviation (design §2, U179).
                if !ifheld(cx, player, ItemId::SWORD_POMMEL.id(), 1)? {
                    return Ok(());
                }
                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 35, true)?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SWORD_POMMEL.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BONE_BEADS.id())?))?;
            }
            Ok(())
        })
    }
}
