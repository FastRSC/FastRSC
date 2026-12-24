// Translated from fastrsc/content/plugins/authentic/skills/thieving/Thieving.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc_player_i32_i32s;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npc_yell;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_chest_game_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::concurrent::atomic::atomic_reference::AtomicReference;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Thieving {
    me: Weak<Thieving>,
}
impl Thieving {
    pub const PIECE_OF: &'static str = "piece of ";
    pub fn new(cx: &Cx) -> Result<Rc<Thieving>> {
        Ok(Rc::new_cyclic(|me| Thieving { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Thieving> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn succeed_pick_lock_thieving(cx: &Cx, player: Player, req_level: i32) -> Result<bool> {
        //lockpick said to make picking a bit easier
        let effective_level: i32 = player.get_skills(cx)?.get_level(cx, skill::thieving(cx)?.id(cx)?)?
            + (if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCKPICK.id(), Some(false))? {
                10
            } else {
                0
            });
        return Ok(formulae::calc_gathering_successful_legacy_i32_i32(cx, req_level, effective_level)?);
    }
    pub fn succeed_thieving(&self, cx: &Cx, player: Player, req_level: i32) -> Result<bool> {
        return Ok(formulae::calc_gathering_successful_legacy(
            cx,
            req_level,
            player.get_skills(cx)?.get_level(cx, skill::thieving(cx)?.id(cx)?)?,
            40,
        )?);
    }
    pub async fn stall_thieving(
        &self,
        cx: &Cx,
        player: Player,
        object: GameObject,
        stall: Option<Stall>,
    ) -> Result<()> {
        let object_name: String =
            fastrsc_java::string::to_lower_case(&nn(&nn(&object.get_game_object_def(cx)?)?.get_name(cx)?)?);
        if nn(&stall)? == Stall::BAKERS_STALL {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You attempt to steal some cake from the {}", object_name)),
            )?;
        } else if nn(&stall)? == Stall::TEA_STALL {
            let chance_player_caught: i32 = 60;
            let teaseller: Option<Npc> = ifnearvisnpc(cx, Some(player), nn(&stall)?.get_owner_id(cx)?, 8)?;
            let caught: bool = (chance_player_caught > data_conversions::random(cx, 0, 100)?);
            if caught && teaseller.is_some() {
                npcsay(
                    cx,
                    Some(player),
                    teaseller,
                    &[
                        "Oi what do you think you are doing ?",
                        "I'm not like those stallholders in Al Kharid",
                        "No one steals from my stall..",
                    ],
                )
                .await?;
                return Ok(());
            } else {
                player.player_server_message(cx, MessageType::QUEST, Some("You attempt to steal a cup of tea..."))?;
            }
        } else if nn(&stall)? == Stall::GEMS_STALL {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You attempt to steal gem from the {}", object_name)),
            )?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You attempt to steal some {} from the {}",
                    fastrsc_java::string::trim(&text::replace_all(&object_name, "stall", "")?).to_string(),
                    object_name
                )),
            )?;
        }
        delay(cx, 3).await?;
        let mut fail_noun: String = if nn(&stall)? == Stall::BAKERS_STALL {
            "cake".to_string()
        } else {
            fastrsc_java::string::trim(&text::replace_all(&object_name, "stall", "")?).to_string()
        };
        if !fail_noun.ends_with("s") {
            fail_noun = format!("{}s", fail_noun.clone());
        }
        if player.get_skills(cx)?.get_level(cx, skill::thieving(cx)?.id(cx)?)? < nn(&stall)?.get_required_level(cx)? {
            player.message(cx, Some(&format!("You are not a high enough level to steal the {}", fail_noun)))?;
            return Ok(());
        }
        let shopkeeper: Option<Npc> = ifnearvisnpc(cx, Some(player), nn(&stall)?.get_owner_id(cx)?, 8)?;
        let mut guard: Option<Npc> = None;
        if nn(&stall)? == Stall::BAKERS_STALL {
            guard = ifnearvisnpc(cx, Some(player), NpcId::GUARD_ARDOUGNE.id(), 5)?;
        } else if (nn(&stall)? == Stall::SILK_STALL) || (nn(&stall)? == Stall::FUR_STALL) {
            guard = ifnearvisnpc_player_i32_i32s(cx, player, 5, &[NpcId::KNIGHT.id(), NpcId::GUARD_ARDOUGNE.id()])?;
        } else if (nn(&stall)? == Stall::SILVER_STALL) || (nn(&stall)? == Stall::SPICES_STALL) {
            guard = ifnearvisnpc_player_i32_i32s(
                cx,
                player,
                5,
                &[NpcId::PALADIN.id(), NpcId::KNIGHT.id(), NpcId::GUARD_ARDOUGNE.id()],
            )?;
        } else if nn(&stall)? == Stall::GEMS_STALL {
            guard = ifnearvisnpc_player_i32_i32s(
                cx,
                player,
                5,
                &[NpcId::HERO.id(), NpcId::PALADIN.id(), NpcId::KNIGHT.id(), NpcId::GUARD_ARDOUGNE.id()],
            )?;
        }
        if shopkeeper.is_some() {
            if self.can_be_seen(
                cx,
                player.get_world(cx)?,
                nn(&shopkeeper)?.get_x(cx)?,
                nn(&shopkeeper)?.get_y(cx)?,
                player.get_x(cx)?,
                player.get_y(cx)?,
            )? {
                npc_yell(cx, player, shopkeeper, &["Hey thats mine"])?;
                if !player.get_cache(cx)?.has_key(cx, Some(&format!("stolenFrom{}", nn(&stall)?.get_owner_id(cx)?)))? {
                    player.get_cache(cx)?.store(
                        cx,
                        Some(&format!("stolenFrom{}", nn(&stall)?.get_owner_id(cx)?)),
                        true,
                    )?;
                }
                return Ok(());
            }
        }
        if guard.is_some() {
            if self.can_be_seen(
                cx,
                player.get_world(cx)?,
                nn(&guard)?.get_x(cx)?,
                nn(&guard)?.get_y(cx)?,
                player.get_x(cx)?,
                player.get_y(cx)?,
            )? {
                npc_yell(cx, player, guard, &["Hey! Get your hands off there!"])?;
                player.set_attribute(cx, &format!("stolenFrom{}", nn(&stall)?.get_owner_id(cx)?), Obj::from(true))?;
                nn(&guard)?.set_chasing(cx, Some(player))?;
                return Ok(());
            }
        }
        let random: i32 = data_conversions::random(cx, 1, 100)?;
        let mut selected_loot: Option<Item> = None;
        let mut cumm_chance: i32 = 0;
        for loot in nn(&nn(&stall)?.d(cx)?.loot_table.get())?.to_vec() {
            if (cumm_chance + loot.get_chance(cx)?) >= random {
                selected_loot = Some(Item::new_i32_i32(cx, loot.get_id(cx)?, loot.get_amount(cx)?)?);
                break;
            }
            cumm_chance += loot.get_chance(cx)?;
        }
        if selected_loot.is_none() {
            selected_loot = Some(Item::new_i32_i32(
                cx,
                nn(&nn(&stall)?.d(cx)?.loot_table.get())?.get(0)?.get_id(cx)?,
                nn(&nn(&stall)?.d(cx)?.loot_table.get())?.get(0)?.get_amount(cx)?,
            )?);
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to thieve here"))?;
                return Ok(());
            }
        }
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, selected_loot)?;
        let loot: String = if nn(&stall)? == Stall::GEMS_STALL {
            "gem".to_string()
        } else {
            fastrsc_java::string::to_lower_case(
                &nn(&nn(&selected_loot)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
            )
        };
        player.message(cx, Some(&format!("You steal a {}{}", jstr(&nn(&stall)?.get_loot_prefix(cx)?), loot)))?;
        let stall_xp: i32 =
            if player.get_config(cx)?.want_corrected_skilling_xp(cx)? && (nn(&stall)? == Stall::GEMS_STALL) {
                640
            } else {
                nn(&stall)?.get_xp(cx)?
            };
        player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, stall_xp, true)?;
        if nn(&stall)? == Stall::BAKERS_STALL {
            // Cake
            player.get_cache(cx)?.put(cx, "cakeStolen", Obj::from((player.get_world(cx)?.wall_time(cx)? / 1000)))?;
        } else if nn(&stall)? == Stall::SILK_STALL {
            // Silk
            player.get_cache(cx)?.put(cx, "silkStolen", Obj::from((player.get_world(cx)?.wall_time(cx)? / 1000)))?;
        } else if nn(&stall)? == Stall::FUR_STALL {
            // Fur
            player.get_cache(cx)?.put(cx, "furStolen", Obj::from((player.get_world(cx)?.wall_time(cx)? / 1000)))?;
        } else if nn(&stall)? == Stall::SILVER_STALL {
            // Silver
            player.get_cache(cx)?.put(cx, "silverStolen", Obj::from((player.get_world(cx)?.wall_time(cx)? / 1000)))?;
        } else if nn(&stall)? == Stall::SPICES_STALL {
            // Spice
            player.get_cache(cx)?.put(cx, "spiceStolen", Obj::from((player.get_world(cx)?.wall_time(cx)? / 1000)))?;
        } else if nn(&stall)? == Stall::GEMS_STALL {
            // Gem
            player.get_cache(cx)?.put(cx, "gemStolen", Obj::from((player.get_world(cx)?.wall_time(cx)? / 1000)))?;
        }
        // Replace stall with empty version
        object.get_world(cx)?.replace_game_object(
            cx,
            Some(object),
            Some(GameObject::new(
                cx,
                player.get_world(cx)?,
                object.get_location(cx)?,
                341,
                object.get_direction(cx)?,
                object.get_type(cx)?,
            )?),
        )?;
        object.get_world(cx)?.delayed_spawn_object(
            cx,
            object.get_loc(cx)?,
            nn(&config(cx)?)?.scaled_game_ms(cx, nn(&stall)?.get_respawn_time(cx)? as i64)? as i32,
        )?;
        Ok(())
    }
    pub async fn handle_chest_thieving(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        let mut reqtemp: i32 = 1;
        let mut respawn_timetmep: i32 = 0;
        let mut loottemp: List<Rc<LootItem>> = List::new();
        let mut tele_loctemp: Option<Point> = None;
        let mut xptemp: i32 = 0;
        match obj.get_id(cx)? {
            334 => {
                // 10gp Chest
                reqtemp = 13;
                xptemp = 30;
                respawn_timetmep = 10000;
                loottemp.add(LootItem::new(cx, ItemId::COINS.id(), 10, 100)?);
            }
            335 => {
                // Nature-rune Chest
                reqtemp = 28;
                xptemp = 100;
                respawn_timetmep = 25000;
                loottemp = self.get_loot_as_list(
                    cx,
                    arr![
                        LootItem::new(cx, ItemId::COINS.id(), 3, 100)?,
                        LootItem::new(cx, ItemId::NATURE_RUNE.id(), 1, 100)?,
                    ],
                )?;
            }
            336 => {
                // 50gp Chest
                reqtemp = 43;
                xptemp = 500;
                respawn_timetmep = 100000;
                loottemp.add(LootItem::new(cx, ItemId::COINS.id(), 50, 100)?);
            }
            337 => {
                // blood Chest
                reqtemp = 59;
                xptemp = 1000;
                respawn_timetmep = 250000;
                loottemp = self.get_loot_as_list(
                    cx,
                    arr![
                        LootItem::new(cx, ItemId::COINS.id(), 500, 100)?,
                        LootItem::new(cx, ItemId::BLOOD_RUNE.id(), 2, 100)?,
                    ],
                )?;
                tele_loctemp = Some(point::location(cx, 614, 568)?);
            }
            338 => {
                // paladin Chest
                reqtemp = 72;
                xptemp = 2000;
                respawn_timetmep = 500000;
                loottemp = self.get_loot_as_list(
                    cx,
                    arr![
                        LootItem::new(cx, ItemId::COINS.id(), 1000, 100)?,
                        LootItem::new(cx, ItemId::RAW_SHARK.id(), 1, 100)?,
                        LootItem::new(cx, ItemId::ADAMANTITE_ORE.id(), 1, 100)?,
                        LootItem::new(cx, ItemId::UNCUT_SAPPHIRE.id(), 1, 100)?,
                    ],
                )?;
                tele_loctemp = Some(point::location(cx, 523, 606)?);
            }
            _ => {}
        }
        let req: i32 = reqtemp;
        let respawn_time: i32 = nn(&config(cx)?)?.scaled_game_ms(cx, respawn_timetmep as i64)? as i32;
        let loot: List<Rc<LootItem>> = loottemp.clone();
        let tele_loc: Option<Point> = tele_loctemp;
        let xp: i32 = xptemp;
        player.message(cx, Some("You search the chest for traps"))?;
        let make_chest_stuck: bool = nn(&config(cx)?)?.looted_chests_stuck(cx)?;
        let temp_chest: AtomicReference = AtomicReference::new(cx)?;
        if player.get_skills(cx)?.get_level(cx, skill::thieving(cx)?.id(cx)?)? < req {
            player.message(cx, Some("You find nothing"))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            // On OG thieving chests not thievable on 100% fatigue
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to thieve here"))?;
                return Ok(());
            }
        }
        //check if the chest is still same
        let check_obj: Option<GameObject> =
            nn(&player.get_view_area(cx)?)?.get_game_object(cx, obj.get_id(cx)?, obj.get_x(cx)?, obj.get_y(cx)?)?;
        if check_obj.is_none() {
            player.message(cx, Some("You find nothing"))?;
            return Ok(());
        }
        player.message(cx, Some("You find a trap on the chest"))?;
        let mut chest_validation_event: Option<SingleEvent> = None;
        if !make_chest_stuck {
            let total_time: i32 =
                (player.get_world(cx)?.get_server(cx)?.get_config(cx)?.game_tick(cx)? * 8) + respawn_time;
            chest_validation_event =
                Some(self.schedule_chest_validation(cx, player.get_world(cx)?, total_time, obj)?);
            temp_chest.set(
                cx,
                Some(GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    obj.get_location(cx)?,
                    340,
                    obj.get_direction(cx)?,
                    obj.get_type(cx)?,
                )?),
            )?;
            changeloc_game_object_game_object(cx, Some(obj), temp_chest.get::<GameObject>(cx)?)?;
        }
        delay(cx, 2).await?;
        player.message(cx, Some("You disable the trap"))?;
        mes(cx, &["You open the chest"])?;
        delay(cx, 3).await?;
        if (!make_chest_stuck) && temp_chest.get::<GameObject>(cx)?.is_some() {
            open_chest_game_object(cx, temp_chest.get::<GameObject>(cx)?)?;
        } else {
            changeloc(cx, Some(obj), respawn_time, 339)?;
        }
        let random: i32 = data_conversions::random(cx, 1, 100)?;
        loot.sort_by(|a, b| a.compare_to_loot_item(cx, b.clone()))?;
        for l in loot.to_vec() {
            if l.get_chance(cx)? >= random {
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new_i32_i32(cx, l.get_id(cx)?, l.get_amount(cx)?)?))?;
            }
        }
        player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, xp, true)?;
        mes(cx, &["You find treasure inside!"])?;
        delay(cx, 3).await?;
        if !make_chest_stuck {
            if chest_validation_event.is_some() {
                nn(&chest_validation_event)?.stop(cx)?;
            }
            changeloc(cx, Some(obj), respawn_time, 340)?;
        }
        if tele_loc.is_some() {
            mes(cx, &["suddenly a second magical trap triggers"])?;
            delay(cx, 3).await?;
            player.teleport_i32_i32_bool(cx, nn(&tele_loc)?.get_x(cx)?, nn(&tele_loc)?.get_y(cx)?, true)?;
        }
        Ok(())
    }
    pub fn schedule_chest_validation(
        &self,
        cx: &Cx,
        world: World,
        total_spawn_time: i32,
        chest: GameObject,
    ) -> Result<SingleEvent> {
        let new_chest: GameObject = GameObject::new_world_point_i32_i32_i32_str(
            cx,
            world,
            Some(Point::new(cx, chest.get_loc(cx)?.get_x(cx)?, chest.get_loc(cx)?.get_y(cx)?)?),
            chest.get_id(cx)?,
            chest.get_direction(cx)?,
            chest.get_type(cx)?,
            chest.get_owner(cx)?.as_deref(),
        )?;
        let chest_validation_event: SingleEvent = SingleEvent::new_with(
            cx,
            world,
            None,
            total_spawn_time,
            "Delayed chest validation",
            Rc::new(ThievingAnon1 { outer: self.rc(), new_chest: new_chest.clone(), world: world.clone() }),
        )?;
        world.get_server(cx)?.get_game_event_handler(cx)?.submit(
            cx,
            {
                let world = world;
                let chest_validation_event = chest_validation_event;
                let this = self.rc();
                move |cx: &Cx| -> Result<_> {
                    world.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(chest_validation_event.into()))?;
                    Ok(())
                }
            },
            "Register chest validation",
        )?;
        return Ok(chest_validation_event);
    }
    pub fn get_loot_as_list(&self, cx: &Cx, loot_item: Arr<Rc<LootItem>>) -> Result<List<Rc<LootItem>>> {
        let l: List<Rc<LootItem>> = List::new();
        for loot in loot_item.to_vec() {
            l.add(loot.clone());
        }
        return Ok(l.clone());
    }
    pub async fn do_pickpocket(&self, cx: &Cx, player: Player, npc: Npc, pickpocket: Pickpocket) -> Result<()> {
        if npc.in_combat(cx)? {
            player.message(cx, Some("I can't get close enough"))?;
            return Ok(());
        }
        if npc.get_id(cx)? == NpcId::WORKMAN_UNDERGROUND.id() {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &["Hey! trying to steal from me are you ?", "What do you think I am - stupid or something !?"],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["Err...sorry"]).await?;
            return Ok(());
        }
        let loot_table: List<Rc<LootItem>> = List::from_vec(pickpocket.get_loot_table(cx)?.to_vec());
        let thieved_mob_name: String = fastrsc_java::string::to_lower_case(&nn(&nn(&npc.get_def(cx)?)?.get_name(cx)?)?);
        //gnome local, child, trainer, waiter and barman all known as gnome for the thiev messages
        //yanille watchman known simply as watchman
        let thieved_mob_string: String =
            if (thieved_mob_name.contains("gnome") || thieved_mob_name.contains("blurberry")) {
                "gnome".to_string()
            } else {
                if thieved_mob_name.contains("watchman") { "watchman".to_string() } else { thieved_mob_name.clone() }
            };
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::thieving(cx)?.id(cx)?)?;
            npc.set_busy(cx, true)?;
        }
        startbatch(cx, repeat)?;
        self.batch_pickpocket(cx, player, npc, pickpocket, loot_table.clone(), thieved_mob_string.clone()).await?;
        Ok(())
    }
    pub async fn batch_pickpocket(
        &self,
        cx: &Cx,
        player: Player,
        npc: Npc,
        pickpocket: Pickpocket,
        loot_table: List<Rc<LootItem>>,
        thieved_mob_string: String,
    ) -> Result<()> {
        if npc.in_combat(cx)? {
            npc.set_busy(cx, false)?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::thieving(cx)?.id(cx)?)? < pickpocket.get_required_level(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need to be a level {} thief to pick the {}'s pocket",
                    pickpocket.get_required_level(cx)?,
                    thieved_mob_string
                )),
            )?;
            npc.set_busy(cx, false)?;
            return Ok(());
        }
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!("You attempt to pick the {}'s pocket", thieved_mob_string)),
        )?;
        delay_none(cx).await?;
        let mut succeeded_pickpocket: bool = self.succeed_thieving(cx, player, pickpocket.get_required_level(cx)?)?;
        if skill_capes::should_activate_player_item_id_bool(cx, player, ItemId::THIEVING_CAPE, succeeded_pickpocket)? {
            succeeded_pickpocket = true;
            thinkbubble(cx, Some(Item::new(cx, ItemId::THIEVING_CAPE.id())?))?;
            mes(
                cx,
                &[format!(
                    "@mag@Your Thieving cape activates, and you successfully pick the {}'s pocket",
                    thieved_mob_string
                )
                .as_str()],
            )?;
        }
        if succeeded_pickpocket {
            if nn(&config(cx)?)?.want_fatigue(cx)? {
                if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                {
                    player.message(cx, Some("You are too tired to pickpocket this mob"))?;
                    npc.set_busy(cx, false)?;
                    return Ok(());
                }
            }
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You pick the {}'s pocket", thieved_mob_string)),
            )?;
            let mut selected_loot: Option<Item> = None;
            let mut total: i32 = 0;
            for loot in loot_table.to_vec() {
                total += loot.get_chance(cx)?;
            }
            let hit: i32 = data_conversions::random(cx, 0, total)?;
            total = 0;
            for loot in loot_table.to_vec() {
                if loot.get_chance(cx)? >= 100 {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, loot.get_id(cx)?, loot.get_amount(cx)?)?))?;
                    continue;
                }
                if (hit >= total) && (hit < (total + loot.get_chance(cx)?)) {
                    if loot.get_id(cx)? == (-1) {
                        player.player_server_message(cx, MessageType::QUEST, Some("You find nothing to steal"))?;
                        npc.set_busy(cx, false)?;
                        return Ok(());
                    }
                    selected_loot = Some((Item::new_i32_i32(cx, loot.get_id(cx)?, loot.get_amount(cx)?)?));
                    break;
                }
                total += loot.get_chance(cx)?;
            }
            if selected_loot.is_some() {
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, selected_loot)?;
            }
            player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, pickpocket.get_xp(cx)?, true)?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You fail to pick the {}'s pocket", thieved_mob_string)),
            )?;
            npc.get_update_flags(cx)?.set_chat_message(
                cx,
                Some(ChatMessage::new(
                    cx,
                    Some(npc.into()),
                    &pickpocket.d(cx)?.shout_message.get(),
                    Some(player.into()),
                )?),
            )?;
            delay_none(cx).await?;
            npc.start_combat(cx, Some(player.into()))?;
            npc.set_busy(cx, false)?;
            return Ok(());
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            if !player.within_range_entity_i32(cx, Some(npc.into()), 1)? {
                player.message(cx, Some(&format!("The {} has moved.", thieved_mob_string)))?;
                npc.set_busy(cx, false)?;
                return Ok(());
            }
            delay(cx, 2).await?;
            Box::pin(self.batch_pickpocket(
                cx,
                player,
                npc,
                pickpocket,
                loot_table.clone(),
                thieved_mob_string.clone(),
            ))
            .await?;
        } else {
            npc.set_busy(cx, false)?;
        }
        Ok(())
    }
    pub fn can_be_seen(
        &self,
        cx: &Cx,
        world: World,
        mut from_x: i32,
        mut from_y: i32,
        target_x: i32,
        target_y: i32,
    ) -> Result<bool> {
        let mut count: i32 = 0;
        let mut stop: bool = false;
        while !stop {
            if {
                let old = count;
                count += 1;
                old
            } > 10
            {
                break;
            }
            if from_y < target_y {
                // Target is at South
                from_y += 1;
            }
            if from_y > target_y {
                // Target is north
                from_y -= 1;
            }
            if from_x >= target_x {
                // Target is at West
                from_x -= 1;
            }
            if from_x <= target_x {
                // Target is East
                from_x += 1;
            }
            /* If there is no unwalkable object in the way */
            if ((nn(&world.get_tile(cx, from_x, from_y)?)?.traversal_mask(cx)? as i32) & 64) != 0 {
                stop = true;
                return Ok(false);
            }
            if (from_x == target_x) && (from_y == target_y) {
                stop = true;
                return Ok(true);
            }
        }
        return Ok(true);
    }
    pub async fn handle_picklock(&self, cx: &Cx, obj: GameObject, player: Player, click: i32) -> Result<()> {
        let mut req: i32 = 1;
        let mut exp: i32 = 0;
        let mut go_through: bool = false; // no need for picklock again.
        let mut requires_lockpick: bool = false;
        match obj.get_id(cx)? {
            93 => {
                // 10gp chest door id (93)
                req = 7;
                exp = 15;
                if player.get_y(cx)? <= 591 {
                    go_through = true;
                }
            }
            94 => {
                // Nature rune chest + 50 gp chest door id and Yanille anvil hut (94)
                if ((((obj.get_x(cx)? == 586) && (obj.get_y(cx)? == 581))
                    || ((obj.get_x(cx)? == 539) && (obj.get_y(cx)? == 599)))
                    || ((obj.get_x(cx)? == 581) && (obj.get_y(cx)? == 580)))
                    || ((obj.get_x(cx)? == 581) && (obj.get_y(cx)? == 761))
                {
                    req = 16;
                    exp = 60;
                    if (player.get_x(cx)? == 539) && (player.get_y(cx)? >= 599) {
                        go_through = true;
                    } else if (player.get_x(cx)? <= 585) && (player.get_y(cx)? == 581) {
                        go_through = true;
                    } else if (player.get_x(cx)? >= 581) && (player.get_y(cx)? == 580) {
                        go_through = true;
                    } else if ((player.get_x(cx)? == 582) && (player.get_y(cx)? >= 761))
                        || ((player.get_x(cx)? == 581) && (player.get_y(cx)? >= 762))
                    {
                        go_through = true;
                    }
                }
            }
            95 => {
                // Ardougne Sewer mine (95)
                req = 31;
                exp = 100;
                if player.get_x(cx)? <= 556 {
                    go_through = true;
                }
            }
            96 => {
                // Chaos druid tower door id (96)
                req = 46;
                exp = 150;
                if player.get_y(cx)? <= 555 {
                    go_through = true;
                }
            }
            162 => {
                // yanille druid door id(162)
                req = 82;
                exp = 200;
                requires_lockpick = true;
            }
            100 => {
                // axe huts door id (100)
                req = 32;
                exp = 100;
                requires_lockpick = true;
                if (player.get_y(cx)? >= 103) && (player.get_y(cx)? <= 107) {
                    go_through = true;
                }
            }
            99 => {
                // pirate hut door id (99)
                req = 39;
                exp = 140;
                requires_lockpick = true;
                if (((player.get_x(cx)? >= 263) && (player.get_x(cx)? <= 269)) && (player.get_y(cx)? == 104))
                    || ((player.get_x(cx)? == 266) && (player.get_y(cx)? >= 100))
                {
                    go_through = true;
                }
            }
            97 => {
                // Ardougne Paladin 2nd floor door id (97)
                req = 61;
                exp = 200;
                if (player.get_y(cx)? >= 1548) && (player.get_x(cx)? == 609) {
                    go_through = true;
                }
            }
            _ => {}
        }
        if click == 0 {
            if go_through || nn(&config(cx)?)?.want_openpk_points(cx)? {
                player.message(cx, Some("You go through the door"))?;
                do_door(cx, obj, player)?;
            } else {
                player.message(cx, Some("The door is locked"))?;
            }
        } else if click == 1 {
            if go_through {
                player.message(cx, Some("You have already unlocked the door"))?;
                return Ok(());
            }
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = formulae::get_repeat_times(cx, player, skill::thieving(cx)?.id(cx)?)?;
            }
            startbatch(cx, repeat)?;
            self.batch_picklock(cx, player, obj, req, exp, go_through, requires_lockpick).await?;
        }
        Ok(())
    }
    pub async fn batch_picklock(
        &self,
        cx: &Cx,
        player: Player,
        obj: GameObject,
        req: i32,
        exp: i32,
        go_through: bool,
        requires_lockpick: bool,
    ) -> Result<()> {
        player.player_server_message(cx, MessageType::QUEST, Some("you attempt to pick the lock"))?;
        if get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? < req {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You are not a high enough level to pick this lock"),
            )?;
            return Ok(());
        }
        if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCKPICK.id(), Some(false))?) && requires_lockpick
        {
            player.player_server_message(cx, MessageType::QUEST, Some("You need a lockpick for this lock"))?;
            return Ok(());
        }
        //		// commented since may get people stuck behind door otherwise
        //		if (config().WANT_FATIGUE) {
        //			if (config().STOP_SKILLING_FATIGUED >= 2
        //				&& player.getFatigue() >= player.MAX_FATIGUE) {
        //				player.message("You are too tired to pick the lock");
        //				return;
        //			}
        //		}
        if Thieving::succeed_pick_lock_thieving(cx, player, req)? && (!go_through) {
            player.player_server_message(cx, MessageType::QUEST, Some("You manage to pick the lock"))?;
            do_door(cx, obj, player)?;
            player.message(cx, Some("You go through the door"))?;
            player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, exp, true)?;
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You fail to pick the lock"))?;
            // Repeat on failure
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                delay_none(cx).await?;
                Box::pin(self.batch_picklock(cx, player, obj, req, exp, go_through, requires_lockpick)).await?;
            }
        }
        Ok(())
    }
}
impl OpBoundTrigger for Thieving {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        if (((obj.get_id(cx)? >= 93) && (obj.get_id(cx)? <= 97))
            || ((obj.get_id(cx)? >= 99) & (obj.get_id(cx)? <= 100)))
            || (obj.get_id(cx)? == 162)
        {
            if !player.get_config(cx)?.member_world(cx)? {
                player.message(cx, Some(&player.member_message(cx)?))?;
                return Ok(false);
            }
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.handle_picklock(cx, obj, player, click).await?;
            Ok(())
        })
    }
}
impl OpLocTrigger for Thieving {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        let formatted_name: String = text::replace_all(
            &fastrsc_java::string::to_upper_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?),
            " ",
            "_",
        )?;
        if formatted_name.contains("STALL") {
            if fastrsc_java::string::equals_ignore_case(
                &nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?,
                "empty stall",
            ) {
                return Ok(false);
            }
            if !player.get_config(cx)?.member_world(cx)? {
                player.message(cx, Some(&player.member_message(cx)?))?;
                return Ok(false);
            }
            let stall: Option<Stall> = Some(Stall::value_of(&formatted_name)?);
            if stall.is_some() {
                return Ok(true);
            }
        } else if (obj.get_id(cx)? >= 334) && (obj.get_id(cx)? <= 339) {
            if !player.get_config(cx)?.member_world(cx)? {
                player.message(cx, Some(&player.member_message(cx)?))?;
                return Ok(false);
            }
            return Ok(true);
        } else if obj.get_id(cx)? == 340 {
            player.message(cx, Some("It looks like this chest has already been looted"))?;
            return Ok(true);
        } else if obj.get_id(cx)? == 379 {
            // hemenster chest
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let formatted_name: String = text::replace_all(
                &fastrsc_java::string::to_upper_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?),
                " ",
                "_",
            )?;
            if formatted_name.contains("STALL") {
                if fastrsc_java::string::equals_ignore_case(
                    &nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?,
                    "empty stall",
                ) {
                    return Ok(());
                }
                let stall: Option<Stall> = Some(Stall::value_of(&formatted_name)?);
                if stall.is_some() {
                    self.stall_thieving(cx, player, obj, stall).await?;
                }
            } else if (obj.get_id(cx)? >= 334) && (obj.get_id(cx)? < 339) {
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You have activated a trap on the chest"),
                    )?;
                    player.damage(cx, data_conversions::random(cx, 0, 8)?)?;
                } else {
                    self.handle_chest_thieving(cx, player, obj).await?;
                }
            } else if obj.get_id(cx)? == 339 {
                player.message(cx, Some("You search the chest for traps"))?;
                player.message(cx, Some("You find nothing"))?;
            } else if obj.get_id(cx)? == 379 {
                // HEMENSTER CHEST HARDCODE
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    player.player_server_message(cx, MessageType::QUEST, Some("This chest is locked"))?;
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some("you attempt to pick the lock"))?;
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                            && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                        {
                            player.message(cx, Some("You are too tired to pick the lock"))?;
                            return Ok(());
                        }
                    }
                    if player.get_skills(cx)?.get_level(cx, skill::thieving(cx)?.id(cx)?)? < 47 {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You are not a high enough level to pick this lock"),
                        )?;
                        return Ok(());
                    }
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCKPICK.id(), Some(false))? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You need a lockpick for this lock"),
                        )?;
                        return Ok(());
                    }
                    player.player_server_message(cx, MessageType::QUEST, Some("You manage to pick the lock"))?;
                    open_chest_game_object(cx, Some(obj))?;
                    mes(cx, &["You open the chest"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You find a treasure inside!"])?;
                    delay(cx, 3).await?;
                    player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, 600, true)?;
                    give(cx, Some(player), ItemId::COINS.id(), 20)?;
                    give(cx, Some(player), ItemId::STEEL_ARROW_HEADS.id(), 5)?;
                    player.get_world(cx)?.replace_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            player.get_world(cx)?,
                            obj.get_location(cx)?,
                            340,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 150000)? as i32,
                    )?;
                }
            }
            Ok(())
        })
    }
}
impl OpNpcTrigger for Thieving {
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        if fastrsc_java::string::equals_ignore_case(&command, "pickpocket") {
            let mut pickpocket: Option<Pickpocket> = None;
            let caught3: Result<()> = (|| -> Result<()> {
                pickpocket = Some(Pickpocket::value_of(
                    &fastrsc_java::string::to_upper_case(&nn(&nn(&n.get_def(cx)?)?.get_name(cx)?)?).replace(" ", "_"),
                )?);
                Ok(())
            })();
            if let Err(e) = caught3 {
                if e.is(Throwable::Exception) {
                    //Ignore..
                } else {
                    return Err(e);
                }
            }
            if pickpocket.is_some() {
                if !player.get_config(cx)?.member_world(cx)? {
                    player.message(cx, Some(&player.member_message(cx)?))?;
                    return Ok(false);
                }
                return Ok(true);
            } else if n.get_id(cx)? == NpcId::CIVILLIAN_PICKPOCKET.id() {
                player.message(cx, Some("Nothing interesting happens"))?;
            } else {
                player.message(cx, Some("You can't pickpocket that person, it has not been implemented yet"))?;
            }
        }
        return Ok(false);
    }
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if fastrsc_java::string::equals_ignore_case(&command, "pickpocket") {
                let npc: Option<Npc> = player.get_world(cx)?.get_npc(
                    cx,
                    n.get_id(cx)?,
                    player.get_x(cx)? - 2,
                    player.get_x(cx)? + 2,
                    player.get_y(cx)? - 2,
                    player.get_y(cx)? + 2,
                )?;
                if npc.is_none() {
                    return Ok(());
                }
                let pickpocket: Pickpocket = Pickpocket::value_of(
                    &fastrsc_java::string::to_upper_case(&nn(&nn(&n.get_def(cx)?)?.get_name(cx)?)?).replace(" ", "_"),
                )?;
                self.do_pickpocket(cx, player, n, pickpocket).await?;
            }
            Ok(())
        })
    }
}
pub struct ThievingAnon1 {
    outer: Rc<Thieving>,
    new_chest: GameObject,
    world: World,
}
impl SingleEventHooks for ThievingAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        self.world.register_game_object(cx, Some(self.new_chest))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.skills.thieving.Thieving$1"
    }
}
java_enum!(Pickpocket {
    MAN,
    FARMER,
    WARRIOR,
    WORKMAN,
    ROGUE,
    GUARD,
    KNIGHT,
    YANILLE_WATCHMAN,
    PALADIN,
    GNOME_LOCAL,
    GNOME_CHILD,
    GNOME_TRAINER,
    GNOME_WAITER,
    BLURBERRY_BARMAN,
    HERO
});
/// The fields of a constant of `Pickpocket`.
pub struct PickpocketData {
    pub loot_table: Field<List<Rc<LootItem>>>,
    pub xp: Field<i32>,
    pub required_level: Field<i32>,
    pub shout_message: Field<String>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct PickpocketConstants(Vec<Rc<PickpocketData>>);
impl Statics for PickpocketConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(PickpocketConstants(vec![
            Pickpocket::make(
                cx,
                1,
                32,
                "Oi what do you think you're doing".to_string(),
                arr![LootItem::new(cx, ItemId::COINS.id(), 3, 100)?,],
            )?,
            Pickpocket::make(
                cx,
                10,
                58,
                "What do you think you're doing".to_string(),
                arr![LootItem::new(cx, ItemId::COINS.id(), 9, 100)?,],
            )?,
            Pickpocket::make(
                cx,
                25,
                104,
                "Hey what do you think you're doing".to_string(),
                arr![LootItem::new(cx, ItemId::COINS.id(), 18, 100)?,],
            )?,
            Pickpocket::make(
                cx,
                25,
                0,
                "Hey what do you think you're doing".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 10, 30)?,
                    LootItem::new(cx, ItemId::SPADE.id(), 1, 20)?,
                    LootItem::new(cx, ItemId::BUCKET.id(), 1, 18)?,
                    LootItem::new(cx, ItemId::ROPE.id(), 1, 16)?,
                    LootItem::new(cx, ItemId::SPECIMEN_BRUSH.id(), 1, 14)?,
                    LootItem::new(cx, ItemId::ROCK_SAMPLE_GREEN.id(), 1, 12)?,
                    LootItem::new(cx, ItemId::LEATHER_GLOVES.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::NOTHING.id(), 0, 8)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                32,
                146,
                "Hey what do you think you're doing".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 25, 40)?,
                    LootItem::new(cx, ItemId::COINS.id(), 40, 30)?,
                    LootItem::new(cx, ItemId::WINE.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::AIR_RUNE.id(), 8, 10)?,
                    LootItem::new(cx, ItemId::LOCKPICK.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::POISONED_IRON_DAGGER.id(), 1, 3)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                40,
                187,
                "Err what do you think you're doing".to_string(),
                arr![LootItem::new(cx, ItemId::COINS.id(), 30, 100)?,],
            )?,
            Pickpocket::make(
                cx,
                55,
                337,
                "Err what do you think you're doing".to_string(),
                arr![LootItem::new(cx, ItemId::COINS.id(), 50, 100)?,],
            )?,
            Pickpocket::make(
                cx,
                65,
                550,
                "Oi you nasty little thief".to_string(),
                arr![LootItem::new(cx, ItemId::COINS.id(), 60, 100)?, LootItem::new(cx, ItemId::BREAD.id(), 1, 100)?,],
            )?,
            Pickpocket::make(
                cx,
                70,
                607,
                "Get your hands off my valuables".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 80, 100)?,
                    LootItem::new(cx, ItemId::CHAOS_RUNE.id(), 1, 100)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                75,
                793,
                "Get your hands off my valuables human".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 200, 22)?,
                    LootItem::new(cx, ItemId::COINS.id(), 400, 18)?,
                    LootItem::new(cx, ItemId::GOLD.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::EARTH_RUNE.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::SWAMP_TOAD.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::KING_WORM.id(), 1, 20)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                75,
                793,
                "Get your hands off my valuables human".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 200, 22)?,
                    LootItem::new(cx, ItemId::COINS.id(), 400, 18)?,
                    LootItem::new(cx, ItemId::GOLD.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::EARTH_RUNE.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::SWAMP_TOAD.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::KING_WORM.id(), 1, 20)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                75,
                793,
                "Get your hands off my valuables human".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 200, 22)?,
                    LootItem::new(cx, ItemId::COINS.id(), 400, 18)?,
                    LootItem::new(cx, ItemId::GOLD.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::EARTH_RUNE.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::SWAMP_TOAD.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::KING_WORM.id(), 1, 20)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                75,
                793,
                "Get your hands off my valuables human".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 200, 22)?,
                    LootItem::new(cx, ItemId::COINS.id(), 400, 18)?,
                    LootItem::new(cx, ItemId::GOLD.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::EARTH_RUNE.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::SWAMP_TOAD.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::KING_WORM.id(), 1, 20)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                75,
                793,
                "Get your hands off my valuables human".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 200, 22)?,
                    LootItem::new(cx, ItemId::COINS.id(), 400, 18)?,
                    LootItem::new(cx, ItemId::GOLD.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::EARTH_RUNE.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::SWAMP_TOAD.id(), 1, 15)?,
                    LootItem::new(cx, ItemId::KING_WORM.id(), 1, 20)?,
                ],
            )?,
            Pickpocket::make(
                cx,
                80,
                1093,
                "Get your hands off my valuables".to_string(),
                arr![
                    LootItem::new(cx, ItemId::COINS.id(), 100, 25)?,
                    LootItem::new(cx, ItemId::COINS.id(), 200, 15)?,
                    LootItem::new(cx, ItemId::COINS.id(), 300, 10)?,
                    LootItem::new(cx, ItemId::FIRE_ORB.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::WINE.id(), 1, 14)?,
                    LootItem::new(cx, ItemId::GOLD.id(), 1, 5)?,
                    LootItem::new(cx, ItemId::DEATH_RUNE.id(), 2, 10)?,
                    LootItem::new(cx, ItemId::BLOOD_RUNE.id(), 1, 5)?,
                    LootItem::new(cx, ItemId::DIAMOND.id(), 1, 1)?,
                ],
            )?,
        ]))
    }
}
impl Pickpocket {
    fn make(
        cx: &Cx,
        req: i32,
        xp: i32,
        shout_message: String,
        possible_loot: Arr<Rc<LootItem>>,
    ) -> Result<Rc<PickpocketData>> {
        #[allow(unused_mut)]
        let mut this_loot_table: List<Rc<LootItem>>;
        #[allow(unused_mut)]
        let mut this_xp: i32 = 0;
        #[allow(unused_mut)]
        let mut this_required_level: i32 = 0;
        #[allow(unused_mut)]
        let mut this_shout_message: String;
        this_xp = xp;
        this_required_level = req;
        this_shout_message = shout_message.clone();
        this_loot_table = List::new();
        for loot_item in possible_loot.to_vec() {
            this_loot_table.add(loot_item.clone());
        }
        this_loot_table.sort_by(|a, b| a.compare_to_loot_item(cx, b.clone()))?;
        Ok(Rc::new(PickpocketData {
            loot_table: Field::new(this_loot_table),
            xp: Field::new(this_xp),
            required_level: Field::new(this_required_level),
            shout_message: Field::new(this_shout_message),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<PickpocketData>> {
        Ok(cx.statics::<PickpocketConstants>()?.0[self as usize].clone())
    }
    pub fn get_required_level(self, cx: &Cx) -> Result<i32> {
        return Ok(self.d(cx)?.required_level.get());
    }
    pub fn get_loot_table(self, cx: &Cx) -> Result<List<Rc<LootItem>>> {
        return Ok(self.d(cx)?.loot_table.get());
    }
    pub fn get_xp(self, cx: &Cx) -> Result<i32> {
        return Ok(self.d(cx)?.xp.get());
    }
}
java_enum!(Stall { TEA_STALL, BAKERS_STALL, SILK_STALL, FUR_STALL, SILVER_STALL, SPICES_STALL, GEMS_STALL });
/// The fields of a constant of `Stall`.
pub struct StallData {
    pub loot_table: Field<Option<List<Rc<LootItem>>>>,
    pub loot_prefix: Field<Option<String>>,
    pub xp: Field<i32>,
    pub required_level: Field<i32>,
    pub respawn_time: Field<i32>,
    pub owner_id: Field<i32>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct StallConstants(Vec<Rc<StallData>>);
impl Statics for StallConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(StallConstants(vec![
            Stall::make(
                cx,
                5,
                64,
                NpcId::TEA_SELLER.id(),
                5000,
                "".to_string(),
                arr![LootItem::new(cx, ItemId::CUP_OF_TEA.id(), 1, 100)?,],
            )?,
            Stall::make(
                cx,
                5,
                64,
                NpcId::BAKER.id(),
                5000,
                "".to_string(),
                arr![LootItem::new(cx, ItemId::CAKE.id(), 1, 100)?,],
            )?,
            Stall::make(
                cx,
                20,
                96,
                NpcId::SILK_MERCHANT.id(),
                8000,
                Thieving::PIECE_OF.to_string(),
                arr![LootItem::new(cx, ItemId::SILK.id(), 1, 100)?,],
            )?,
            Stall::make(
                cx,
                35,
                144,
                NpcId::FUR_TRADER.id(),
                15000,
                Thieving::PIECE_OF.to_string(),
                arr![LootItem::new(cx, ItemId::GREY_WOLF_FUR.id(), 1, 100)?,],
            )?,
            Stall::make(
                cx,
                50,
                216,
                NpcId::SILVER_MERCHANT.id(),
                30000,
                Thieving::PIECE_OF.to_string(),
                arr![LootItem::new(cx, ItemId::SILVER.id(), 1, 100)?,],
            )?,
            Stall::make(
                cx,
                65,
                324,
                NpcId::SPICE_MERCHANT.id(),
                80000,
                "pot of ".to_string(),
                arr![LootItem::new(cx, ItemId::SPICE.id(), 1, 100)?,],
            )?,
            Stall::make(
                cx,
                75,
                64,
                NpcId::GEM_MERCHANT.id(),
                180000,
                "".to_string(),
                arr![
                    LootItem::new(cx, ItemId::UNCUT_SAPPHIRE.id(), 1, 65)?,
                    LootItem::new(cx, ItemId::UNCUT_EMERALD.id(), 1, 20)?,
                    LootItem::new(cx, ItemId::UNCUT_RUBY.id(), 1, 10)?,
                    LootItem::new(cx, ItemId::UNCUT_DIAMOND.id(), 1, 5)?,
                ],
            )?,
        ]))
    }
}
impl Stall {
    fn make(
        cx: &Cx,
        req: i32,
        xp: i32,
        owner_id: i32,
        respawn_time: i32,
        loot_prefix: String,
        loot: Arr<Rc<LootItem>>,
    ) -> Result<Rc<StallData>> {
        #[allow(unused_mut)]
        let mut this_loot_table: Option<List<Rc<LootItem>>> = None;
        #[allow(unused_mut)]
        let mut this_loot_prefix: Option<String> = None;
        #[allow(unused_mut)]
        let mut this_xp: i32 = 0;
        #[allow(unused_mut)]
        let mut this_required_level: i32 = 0;
        #[allow(unused_mut)]
        let mut this_respawn_time: i32 = 0;
        #[allow(unused_mut)]
        let mut this_owner_id: i32 = 0;
        {
            #[allow(unused_mut)]
            let (xp,): (i32,) = (xp,);
            this_xp = xp;
        }
        {
            #[allow(unused_mut)]
            let (respawn_time,): (i32,) = (respawn_time,);
            this_respawn_time = respawn_time;
        }
        {
            #[allow(unused_mut)]
            let (required_level,): (i32,) = (req,);
            this_required_level = required_level;
        }
        this_owner_id = owner_id;
        {
            #[allow(unused_mut)]
            let (loot_prefix,): (String,) = (loot_prefix.clone(),);
            this_loot_prefix = Some(loot_prefix.clone());
        }
        this_loot_table = Some(List::new());
        for loot_item in loot.to_vec() {
            nn(&this_loot_table)?.add(loot_item.clone());
        }
        nn(&this_loot_table)?.sort_by(|a, b| a.compare_to_loot_item(cx, b.clone()))?;
        Ok(Rc::new(StallData {
            loot_table: Field::new(this_loot_table),
            loot_prefix: Field::new(this_loot_prefix),
            xp: Field::new(this_xp),
            required_level: Field::new(this_required_level),
            respawn_time: Field::new(this_respawn_time),
            owner_id: Field::new(this_owner_id),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<StallData>> {
        Ok(cx.statics::<StallConstants>()?.0[self as usize].clone())
    }
    pub fn get_required_level(self, cx: &Cx) -> Result<i32> {
        return Ok(self.d(cx)?.required_level.get());
    }
    pub fn set_required_level(self, cx: &Cx, required_level: i32) -> Result<()> {
        self.d(cx)?.required_level.set(required_level);
        Ok(())
    }
    pub fn get_respawn_time(self, cx: &Cx) -> Result<i32> {
        return Ok(self.d(cx)?.respawn_time.get());
    }
    pub fn set_respawn_time(self, cx: &Cx, respawn_time: i32) -> Result<()> {
        self.d(cx)?.respawn_time.set(respawn_time);
        Ok(())
    }
    pub fn get_xp(self, cx: &Cx) -> Result<i32> {
        return Ok(self.d(cx)?.xp.get());
    }
    pub fn set_xp(self, cx: &Cx, xp: i32) -> Result<()> {
        self.d(cx)?.xp.set(xp);
        Ok(())
    }
    pub fn get_owner_id(self, cx: &Cx) -> Result<i32> {
        return Ok(self.d(cx)?.owner_id.get());
    }
    pub fn get_loot_prefix(self, cx: &Cx) -> Result<Option<String>> {
        return Ok(self.d(cx)?.loot_prefix.get());
    }
    pub fn set_loot_prefix(self, cx: &Cx, loot_prefix: String) -> Result<()> {
        self.d(cx)?.loot_prefix.set(Some(loot_prefix.clone()));
        Ok(())
    }
}
pub struct LootItem {
    me: Weak<LootItem>,
    pub id: Field<i32>,
    pub amount: Field<i32>,
    pub chance: Field<i32>,
}
impl LootItem {
    pub fn new(cx: &Cx, id: i32, amount: i32, chance: i32) -> Result<Rc<LootItem>> {
        #[allow(unused_mut)]
        let mut this_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_amount: i32 = 0;
        #[allow(unused_mut)]
        let mut this_chance: i32 = 0;
        this_id = id;
        this_amount = amount;
        this_chance = chance;
        Ok(Rc::new_cyclic(|me| LootItem {
            me: me.clone(),
            id: Field::new(this_id),
            amount: Field::new(this_amount),
            chance: Field::new(this_chance),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LootItem> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_chance(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.chance.get());
    }
    pub fn compare_to_loot_item(&self, cx: &Cx, arg0: Rc<LootItem>) -> Result<i32> {
        if self.get_chance(cx)? > arg0.get_chance(cx)? {
            return Ok(1);
        } else {
            return Ok(-1);
        }
    }
    pub fn get_amount(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.amount.get());
    }
    pub fn get_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.id.get());
    }
}
