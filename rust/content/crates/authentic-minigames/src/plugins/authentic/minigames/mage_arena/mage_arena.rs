// Translated from fastrsc/content/plugins/authentic/minigames/mage_arena/MageArena.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::constants::spells::Spells;
use fastrsc_content_api::api::event::delayed_event::DelayedEvent;
use fastrsc_content_api::api::event::delayed_event::DelayedEventHooks;
use fastrsc_content_api::api::event::rsc::impl_::object_remover::ObjectRemover;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::equipment::EquipmentSlot;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::mob::Mob;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc_i32_i32_i32_i32_player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::set_current_level;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::player_death_trigger::PlayerDeathTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_api::rt::detached;

pub struct MageArena {
    me: Weak<MageArena>,
    pub staves: Field<Arr<i32>>,
    pub stat_boosting_potions: Field<Arr<i32>>,
}
impl MageArena {
    pub const SARADOMIN_STONE: i32 = 1152;
    pub const GUTHIX_STONE: i32 = 1153;
    pub const ZAMORAK_STONE: i32 = 1154;
    pub fn new(cx: &Cx) -> Result<Rc<MageArena>> {
        #[allow(unused_mut)]
        let mut this_staves: Arr<i32> = arr![
            ItemId::STAFF.id(),
            ItemId::MAGIC_STAFF.id(),
            ItemId::STAFF_OF_AIR.id(),
            ItemId::STAFF_OF_WATER.id(),
            ItemId::STAFF_OF_EARTH.id(),
            ItemId::STAFF_OF_FIRE.id(),
            ItemId::STAFF_OF_SARADOMIN.id(),
            ItemId::STAFF_OF_ZAMORAK.id(),
            ItemId::STAFF_OF_GUTHIX.id(),
        ];
        #[allow(unused_mut)]
        let mut this_stat_boosting_potions: Arr<i32> = arr![
            ItemId::FULL_ATTACK_POTION.id(),
            ItemId::TWO_ATTACK_POTION.id(),
            ItemId::ONE_ATTACK_POTION.id(),
            ItemId::FULL_STRENGTH_POTION.id(),
            ItemId::THREE_STRENGTH_POTION.id(),
            ItemId::TWO_STRENGTH_POTION.id(),
            ItemId::ONE_STRENGTH_POTION.id(),
            ItemId::FULL_SUPER_ATTACK_POTION.id(),
            ItemId::TWO_SUPER_ATTACK_POTION.id(),
            ItemId::ONE_SUPER_ATTACK_POTION.id(),
            ItemId::FULL_SUPER_STRENGTH_POTION.id(),
            ItemId::TWO_SUPER_STRENGTH_POTION.id(),
            ItemId::ONE_SUPER_STRENGTH_POTION.id(),
            ItemId::FULL_STAT_RESTORATION_POTION.id(),
            ItemId::TWO_STAT_RESTORATION_POTION.id(),
            ItemId::ONE_STAT_RESTORATION_POTION.id(),
        ];
        Ok(Rc::new_cyclic(|me| MageArena {
            me: me.clone(),
            staves: Field::new(this_staves),
            stat_boosting_potions: Field::new(this_stat_boosting_potions),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MageArena> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn canifight(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "my arena is open to any high level wizard",
                "but this is no game traveller, wizards fall in this arena..",
                "..never to rise again, the strongest of mage's have been destroyed",
                "but if you're sure you want in?",
            ],
        )
        .await?;
        let choice: i32 = multi(cx, player, Some(n), &["yes indeedy", "no, i don't"]).await?;
        if choice == 0 {
            self.joinfight(cx, player, n).await?;
        } else if choice == 1 {
            npcsay(cx, Some(player), Some(n), &["your loss"]).await?;
        }
        Ok(())
    }
    pub async fn whatsthepoint(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "we learn how to use our magic to it fullest...",
                "..,how to channel forces of the cosmos into our world..",
                "..,but mainly I just like blasting people into dust",
            ],
        )
        .await?;
        let choice: i32 = multi(cx, player, Some(n), &["can i fight here?", "that's barbaric"]).await?;
        if choice == 0 {
            self.canifight(cx, player, n).await?;
        } else if choice == 1 {
            self.barbaric(cx, player, n).await?;
        }
        Ok(())
    }
    pub async fn barbaric(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["nope, it's magic, but I know what you mean", "so do you want to join us?"],
        )
        .await?;
        let choice: i32 = multi(cx, player, Some(n), &["yes indeedy", "no, i don't"]).await?;
        if choice == 0 {
            self.joinfight(cx, player, n).await?;
        } else if choice == 1 {
            npcsay(cx, Some(player), Some(n), &["your loss"]).await?;
        }
        Ok(())
    }
    pub async fn joinfight(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "good..good, you have a healthy sense of competition",
                "remember traveller in my arena hand to hand combat is useless",
                "your strength will diminish as you enter the arena",
                "but the spells you can learn are amongst the most powerful in runescape",
                "before i can accept you in, we must duel",
                "you may not take armour or weapons into the arena",
            ],
        )
        .await?;
        if self.cant_go(cx, player)? {
            self.cant_go_message(cx, player).await?;
        } else {
            let choice: i32 = multi(cx, player, Some(n), &["ok let's fight", "no thanks"]).await?;
            if choice == 0 {
                npcsay(cx, Some(player), Some(n), &["I must check that you're up to scratch"]).await?;
                say(cx, Some(player), Some(n), &["you don't need to worry about that"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "not just any magician can enter traveller",
                        "only the most powerful, the most feared",
                        "before you use the power of this arena",
                        "you must prove yourself against me",
                        "now!",
                    ],
                )
                .await?;
                if !player.get_cache(cx)?.has_key(cx, Some("mage_arena"))? {
                    player.get_cache(cx)?.set(cx, "mage_arena", 1)?;
                }
                teleport(cx, player, 229, 130)?;
                delay_none(cx).await?;
                set_current_level(cx, player, skill::attack(cx)?.id(cx)?, 0)?;
                set_current_level(cx, player, skill::strength(cx)?.id(cx)?, 0)?;
                // first time
                self.spawn_kolodion_player_i32_bool(cx, player, NpcId::KOLODION_HUMAN.id(), false)?;
            } else if choice == 1 {
                npcsay(cx, Some(player), Some(n), &["your loss"]).await?;
            }
        }
        Ok(())
    }
    pub fn learn_spell_event(&self, cx: &Cx, player: Player) -> Result<()> {
        let mage_arena: Option<DelayedEvent> = player.get_attribute::<_>(cx, "mageArenaEvent", None)?;
        let mage_arena_event: DelayedEvent = DelayedEvent::new_with(
            cx,
            player.get_world(cx)?,
            Some(player),
            (nn(&config(cx)?)?.game_tick(cx)? * 3) as i64,
            "Mage Arena Learn Spell Event",
            Rc::new(MageArenaAnon1 { outer: self.rc(), player: player.clone() }),
        )?;
        if mage_arena.is_some() {
            if nn(&mage_arena)?.should_remove(cx)? {
                player.set_attribute(cx, "mageArenaEvent", Obj::from(mage_arena_event))?;
                player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_game_event_handler(cx)?
                    .add(cx, Some(mage_arena_event.into()))?;
            }
        } else {
            player.set_attribute(cx, "mageArenaEvent", Obj::from(mage_arena_event))?;
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(mage_arena_event.into()))?;
        }
        Ok(())
    }
    pub fn start_kolodion_event(&self, cx: &Cx, player: Player) -> Result<()> {
        let kol_e: Option<DelayedEvent> = player.get_attribute::<_>(cx, "kolodionEvent", None)?;
        let kolodion_event: DelayedEvent = DelayedEvent::new_with(
            cx,
            player.get_world(cx)?,
            Some(player),
            nn(&config(cx)?)?.game_tick(cx)? as i64,
            "Mage Arena Kolodion Event",
            Rc::new(MageArenaAnon2 { outer: self.rc(), player: player.clone() }),
        )?;
        if kol_e.is_some() {
            if nn(&kol_e)?.should_remove(cx)? {
                player.set_attribute(cx, "kolodionEvent", Obj::from(kolodion_event))?;
                player
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_game_event_handler(cx)?
                    .add(cx, Some(kolodion_event.into()))?;
            }
        } else {
            player.set_attribute(cx, "kolodionEvent", Obj::from(kolodion_event))?;
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(kolodion_event.into()))?;
        }
        Ok(())
    }
    // new kolodion stage
    pub fn spawn_kolodion(&self, cx: &Cx, player: Player, id: i32) -> Result<()> {
        self.spawn_kolodion_player_i32_bool(cx, player, id, false)?;
        Ok(())
    }
    // kolodion from new attempt
    pub fn spawn_kolodion_player_i32_bool(&self, cx: &Cx, player: Player, id: i32, is_continue: bool) -> Result<()> {
        player.set_attribute(
            cx,
            "spawned_kolodion",
            Obj::from(addnpc_i32_i32_i32_i32_player(
                cx,
                id,
                227,
                130,
                TimeUnit::SECONDS.to_millis(cx, 516)? as i32,
                player,
            )?),
        )?;
        if !is_continue {
            player.get_cache(cx)?.set(cx, "kolodion_stage", id)?;
            player.message(
                cx,
                Some(&format!(
                    "kolodion blasts you {}",
                    (if ((id == NpcId::KOLODION_HUMAN.id()) || (id == NpcId::KOLODION_OGRE.id())) {
                        "with his staff".to_string()
                    } else {
                        "again".to_string()
                    })
                )),
            )?;
            player.damage(cx, random(cx, 7, 15)?)?;
            action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, true)?;
        }
        self.start_kolodion_event(cx, player)?;
        Ok(())
    }
    pub fn is_not_allowed(&self, cx: &Cx, player: Player, item: Option<Item>) -> Result<bool> {
        let def: Option<ItemDefinition> = nn(&item)?.get_def(cx, player.get_world(cx)?)?;
        if nn(&def)?.is_wieldable(cx)? {
            // allow anything in necklace and cape slot
            if (nn(&def)?.get_wield_position(cx)? == EquipmentSlot::SLOT_NECK.get_index(cx)?)
                || (nn(&def)?.get_wield_position(cx)? == EquipmentSlot::SLOT_CAPE.get_index(cx)?)
            {
                return Ok(false);
            }
            // if is one of the allowed staves, then it's good
            if in_array(cx, nn(&item)?.get_catalog_id(cx)?, Some(self.staves.get()))? {
                return Ok(false);
            }
            // disallow any other weapon
            if (nn(&def)?.get_wield_position(cx)? == EquipmentSlot::SLOT_MAINHAND.get_index(cx)?)
                || (nn(&def)?.get_wield_position(cx)? == EquipmentSlot::SLOT_OFFHAND.get_index(cx)?)
            {
                return Ok(true);
            }
            // allow "low-tier" magic / prayer related equipment, with low melee bonus
            // per rs2 guides seems higher tier would not have been permitted
            if (((nn(&def)?.get_magic_bonus(cx)? > 0) && (nn(&def)?.get_magic_bonus(cx)? <= 10))
                || ((nn(&def)?.get_prayer_bonus(cx)? > 0) && (nn(&def)?.get_prayer_bonus(cx)? <= 10)))
                && (nn(&def)?.get_melee_bonus(cx)? <= 5)
            {
                return Ok(false);
            }
            // allow "very basic" armour, per rs2 guides seems leather boots and gloves
            // were ok in apr 2004
            if (((nn(&def)?.get_armour_bonus(cx)? <= 2) && (nn(&def)?.get_weapon_power_bonus(cx)? == 0))
                && (nn(&def)?.get_weapon_aim_bonus(cx)? == 0))
                || (nn(&item)?.get_catalog_id(cx)? == ItemId::ICE_GLOVES.id())
            {
                return Ok(false);
            }
            // disallow any other wearable
            return Ok(true);
        } else {
            // non wearables are ok
            // Unless we're on Cabbage
            if nn(&config(cx)?)?.want_combat_odyssey(cx)? {
                // Disallow stat boosting potions
                return Ok(in_array(cx, nn(&item)?.get_catalog_id(cx)?, Some(self.stat_boosting_potions.get()))?);
            }
        }
        return Ok(false);
    }
    pub async fn cant_go_message(&self, cx: &Cx, player: Player) -> Result<()> {
        if !nn(&config(cx)?)?.want_combat_odyssey(cx)? {
            // Authentic
            mes(cx, &["You cannot enter the arena..."])?;
            delay(cx, 3).await?;
            mes(cx, &["...while carrying weapons or armour"])?;
            delay(cx, 3).await?;
        } else {
            // Cabbage
            mes(cx, &["You cannot enter the arena..."])?;
            delay(cx, 3).await?;
            mes(cx, &["...while carrying weapons, armour, or melee potions"])?;
            delay(cx, 3).await?;
        }
        Ok(())
    }
    pub fn cant_go(&self, cx: &Cx, player: Player) -> Result<bool> {
        {
            for item in player.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?.to_vec() {
                if self.is_not_allowed(cx, player, Some(item))? {
                    return Ok(true);
                }
            }
            if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                let mut item: Option<Item> = None;
                {
                    let mut i: i32 = 0;
                    while i < fastrsc_content_api::api::model::container::equipment::SLOT_COUNT {
                        'next3: {
                            item = player.get_carried_items(cx)?.get_equipment(cx)?.get(cx, i)?;
                            if item.is_none() {
                                break 'next3;
                            }
                            if self.is_not_allowed(cx, player, item)? {
                                return Ok(true);
                            }
                        }
                        i += 1;
                    }
                }
            }
            return Ok(false);
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
    pub fn god_spell_object(&self, cx: &Cx, affected_mob: Option<Mob>, spell_enum: Spells) -> Result<()> {
        match spell_enum {
            Spells::CLAWS_OF_GUTHIX => {
                let guthix: GameObject = GameObject::new(
                    cx,
                    nn(&affected_mob)?.get_world(cx)?,
                    nn(&affected_mob)?.get_location(cx)?,
                    1142,
                    0,
                    0,
                )?;
                nn(&affected_mob)?.get_world(cx)?.register_game_object(cx, Some(guthix))?;
                nn(&affected_mob)?
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_game_event_handler(cx)?
                    .add(cx, Some(ObjectRemover::new(cx, nn(&affected_mob)?.get_world(cx)?, guthix, 2)?.into()))?;
            }
            Spells::SARADOMIN_STRIKE => {
                let sara: GameObject = GameObject::new(
                    cx,
                    nn(&affected_mob)?.get_world(cx)?,
                    nn(&affected_mob)?.get_location(cx)?,
                    1031,
                    0,
                    0,
                )?;
                nn(&affected_mob)?.get_world(cx)?.register_game_object(cx, Some(sara))?;
                nn(&affected_mob)?
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_game_event_handler(cx)?
                    .add(cx, Some(ObjectRemover::new(cx, nn(&affected_mob)?.get_world(cx)?, sara, 2)?.into()))?;
            }
            Spells::FLAMES_OF_ZAMORAK => {
                let zammy: GameObject = GameObject::new(
                    cx,
                    nn(&affected_mob)?.get_world(cx)?,
                    nn(&affected_mob)?.get_location(cx)?,
                    1036,
                    0,
                    0,
                )?;
                nn(&affected_mob)?.get_world(cx)?.register_game_object(cx, Some(zammy))?;
                nn(&affected_mob)?
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_game_event_handler(cx)?
                    .add(cx, Some(ObjectRemover::new(cx, nn(&affected_mob)?.get_world(cx)?, zammy, 2)?.into()))?;
            }
            Spells::CHARGE => {
                let charge: GameObject = GameObject::new(
                    cx,
                    nn(&affected_mob)?.get_world(cx)?,
                    nn(&affected_mob)?.get_location(cx)?,
                    1147,
                    0,
                    0,
                )?;
                nn(&affected_mob)?.get_world(cx)?.register_game_object(cx, Some(charge))?;
                nn(&affected_mob)?
                    .get_world(cx)?
                    .get_server(cx)?
                    .get_game_event_handler(cx)?
                    .add(cx, Some(ObjectRemover::new(cx, nn(&affected_mob)?.get_world(cx)?, charge, 2)?.into()))?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn already_has_cape(&self, cx: &Cx, player: Player) -> Result<bool> {
        let is_carrying_cape: bool =
            (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ZAMORAK_CAPE.id(), None)?
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SARADOMIN_CAPE.id(), None)?)
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GUTHIX_CAPE.id(), None)?;
        let has_banked_cape: bool = (nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::ZAMORAK_CAPE.id())?
            || nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::SARADOMIN_CAPE.id())?)
            || nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::GUTHIX_CAPE.id())?;
        return Ok(is_carrying_cape || has_banked_cape);
    }
}
impl MiniGameInterface for MageArena {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::MAGE_ARENA);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Mage Arena (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-quest complete handled already
    }
}
impl AttackNpcTrigger for MageArena {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array_object_objects(
                cx,
                Obj::from(affectedmob.get_id(cx)?),
                &[
                    Obj::from(NpcId::KOLODION_HUMAN.id()),
                    Obj::from(NpcId::KOLODION_OGRE.id()),
                    Obj::from(NpcId::KOLODION_SPIDER.id()),
                    Obj::from(NpcId::KOLODION_SOULESS.id()),
                    Obj::from(NpcId::KOLODION_DEMON.id()),
                ],
            )? {
                if !nn(&affectedmob.get_attribute::<Obj>(cx, "spawnedFor", None)?)?.equals(cx, Obj::from(player))? {
                    player.message(cx, Some("that mage is busy."))?;
                }
            } else if in_array_object_objects(
                cx,
                Obj::from(affectedmob.get_id(cx)?),
                &[
                    Obj::from(NpcId::BATTLE_MAGE_GUTHIX.id()),
                    Obj::from(NpcId::BATTLE_MAGE_ZAMORAK.id()),
                    Obj::from(NpcId::BATTLE_MAGE_SARADOMIN.id()),
                ],
            )? {
                if (!player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?)
                    || (player.get_cache(cx)?.get_int(cx, "mage_arena")? <= 2)
                {
                    player.message(cx, Some("you are not yet ready to fight the battle mages"))?;
                } else {
                    // Cabbage only
                    if nn(&config(cx)?)?.want_combat_odyssey(cx)? {
                        set_current_level(cx, player, skill::attack(cx)?.id(cx)?, 0)?;
                        set_current_level(cx, player, skill::strength(cx)?.id(cx)?, 0)?;
                        rune_script::npcattack(cx)?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::KOLODION_HUMAN.id()),
                Obj::from(NpcId::KOLODION_OGRE.id()),
                Obj::from(NpcId::KOLODION_SPIDER.id()),
                Obj::from(NpcId::KOLODION_SOULESS.id()),
                Obj::from(NpcId::KOLODION_DEMON.id()),
            ],
        )? {
            // A deliberate deviation (design §2, U76): a form summoned for no one is not blocked.
            let owner: Option<Obj> = n.get_attribute::<_>(cx, "spawnedFor", None)?;
            if owner.is_some() && (!nn(&owner)?.equals(cx, Obj::from(player))?) {
                return Ok(true);
            }
        } else if in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::BATTLE_MAGE_GUTHIX.id()),
                Obj::from(NpcId::BATTLE_MAGE_ZAMORAK.id()),
                Obj::from(NpcId::BATTLE_MAGE_SARADOMIN.id()),
            ],
        )? && ((player.get_config(cx)?.want_combat_odyssey(cx)?
            || (!player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?))
            || (player.get_cache(cx)?.get_int(cx, "mage_arena")? <= 2))
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl KillNpcTrigger for MageArena {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::KOLODION_HUMAN.id()),
                Obj::from(NpcId::KOLODION_OGRE.id()),
                Obj::from(NpcId::KOLODION_SPIDER.id()),
                Obj::from(NpcId::KOLODION_SOULESS.id()),
                Obj::from(NpcId::KOLODION_DEMON.id()),
            ],
        )?);
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array_object_objects(
                cx,
                Obj::from(n.get_id(cx)?),
                &[
                    Obj::from(NpcId::KOLODION_HUMAN.id()),
                    Obj::from(NpcId::KOLODION_OGRE.id()),
                    Obj::from(NpcId::KOLODION_SPIDER.id()),
                    Obj::from(NpcId::KOLODION_SOULESS.id()),
                    Obj::from(NpcId::KOLODION_DEMON.id()),
                ],
            )? {
                n.remove(cx)?;
                if n.get_id(cx)? == NpcId::KOLODION_HUMAN.id() {
                    mes(cx, &["kolodion slumps to the floor.."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["..his body begins to grow and he changes form"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["He becomes an intimidating ogre"])?;
                    delay(cx, 3).await?;
                    self.spawn_kolodion(cx, player, NpcId::KOLODION_OGRE.id())?;
                } else if n.get_id(cx)? == NpcId::KOLODION_OGRE.id() {
                    mes(cx, &["kolodion slumps to the floor once more.."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["..but again his body begins to grow and he changes form"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["He becomes an enormous spider"])?;
                    delay(cx, 3).await?;
                    self.spawn_kolodion(cx, player, NpcId::KOLODION_SPIDER.id())?;
                } else if n.get_id(cx)? == NpcId::KOLODION_SPIDER.id() {
                    mes(cx, &["kolodion again slumps to the floor.."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["..but again his body begins to grow as he changes form"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["He becomes an ethereal being"])?;
                    delay(cx, 3).await?;
                    self.spawn_kolodion(cx, player, NpcId::KOLODION_SOULESS.id())?;
                } else if n.get_id(cx)? == NpcId::KOLODION_SOULESS.id() {
                    mes(cx, &["kolodion again slumps to the floor..motionless"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["..but again his body begins to grow as he changes form"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["...larger this time"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["He becomes a vicious demon"])?;
                    delay(cx, 3).await?;
                    self.spawn_kolodion(cx, player, NpcId::KOLODION_DEMON.id())?;
                } else if n.get_id(cx)? == NpcId::KOLODION_DEMON.id() {
                    mes(cx, &["kolodion again slumps to the floor..motionless"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["..he slowly rises to his feet in his true form"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Kolodion: \"well done young adventurer\""])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Kolodion: \"you truly are a worthy battle mage\""])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("kolodion teleports you to his cave"))?;
                    player.teleport(cx, 446, 3370)?;
                    let kolodion: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KOLODION.id(), 8)?;
                    if kolodion.is_none() {
                        player.message(cx, Some("kolodion is currently busy"))?;
                    } else {
                        say(cx, Some(player), kolodion, &["what now kolodion? how can i learn some of those spells?"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            kolodion,
                            &[
                                "these spells are gifts from the gods",
                                "first you must choose which god...",
                                "...you will represent in the mage arena",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), kolodion, &["cool"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            kolodion,
                            &["step into the magic pool, it will carry you to the chamber"],
                        )
                        .await?;
                        say(cx, Some(player), kolodion, &["the chamber?"]).await?;
                        npcsay(cx, Some(player), kolodion, &["there you must decide your loyalty"]).await?;
                        say(cx, Some(player), kolodion, &["ok kolodion , thanks for the battle"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            kolodion,
                            &[
                                "remember young mage, you must use the spells...",
                                "...many times in the arena before you can use them outside",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), kolodion, &["no problem"]).await?;
                    }
                    player.get_cache(cx)?.set(cx, "mage_arena", 2)?;
                    player.get_cache(cx)?.remove(cx, Some("kolodion_stage"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for MageArena {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((((obj.get_id(cx)? == 1019) || (obj.get_id(cx)? == 1020)) || (obj.get_id(cx)? == 1027))
            || (obj.get_id(cx)? == MageArena::SARADOMIN_STONE))
            || (obj.get_id(cx)? == MageArena::GUTHIX_STONE))
            || (obj.get_id(cx)? == MageArena::ZAMORAK_STONE));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut first_time_enchant: bool = false;
            if (obj.get_id(cx)? == 1019) || (obj.get_id(cx)? == 1020) {
                player.message(cx, Some("you open the gate ..."))?;
                player.message(cx, Some("... and walk through"))?;
                do_gate_player_game_object(cx, player, obj).await?;
                if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                    && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 4)
                {
                    self.learn_spell_event(cx, player)?;
                }
            } else if obj.get_id(cx)? == 1027 {
                if player.get_y(cx)? >= 120 {
                    player.message(cx, Some("you pass through the mystical barrier"))?;
                    teleport(cx, player, 228, 118)?;
                    let kolodion: Option<Npc> = player.get_attribute::<_>(cx, "spawned_kolodion", None)?;
                    if kolodion.is_some() {
                        nn(&kolodion)?.remove(cx)?;
                    }
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                        && (player.get_cache(cx)?.get_int(cx, "mage_arena")? >= 4)
                    {
                        mes(cx, &["the barrier is checking your person for weapons"])?;
                        delay(cx, 3).await?;
                        if !self.cant_go(cx, player)? {
                            teleport(cx, player, 228, 120)?;
                        } else {
                            self.cant_go_message(cx, player).await?;
                        }
                    } else {
                        player.message(cx, Some("you cannot enter without the permission of kolodion"))?;
                    }
                }
            } else if obj.get_id(cx)? == MageArena::SARADOMIN_STONE {
                if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                    && (player.get_cache(cx)?.get_int(cx, "mage_arena")? >= 3)
                {
                    mes(cx, &["you kneel and chant to saradomin"])?;
                    delay(cx, 3).await?;
                    if !self.already_has_cape(cx, player)? {
                        mes(cx, &["you feel a rush of energy charge through your veins"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["...and a cape appears before you"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::SARADOMIN_CAPE.id(), 1)?;
                    } else {
                        mes(cx, &["but there is no response"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    // first time
                    if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                        && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 2)
                    {
                        mes(cx, &["you kneel and begin to chant to saradomin"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you feel a rush of energy charge through your veins"])?;
                        delay(cx, 3).await?;
                        action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, true)?;
                        give(cx, Some(player), ItemId::SARADOMIN_CAPE.id(), 1)?;
                        player.get_cache(cx)?.set(cx, "mage_arena", 3)?;
                        first_time_enchant = true;
                    }
                }
            } else if obj.get_id(cx)? == MageArena::GUTHIX_STONE {
                if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                    && (player.get_cache(cx)?.get_int(cx, "mage_arena")? >= 3)
                {
                    mes(cx, &["you kneel and chant to guthix"])?;
                    delay(cx, 3).await?;
                    if !self.already_has_cape(cx, player)? {
                        mes(cx, &["you feel a rush of energy charge through your veins"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["...and a cape appears before you"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::GUTHIX_CAPE.id(), 1)?;
                    } else {
                        mes(cx, &["but there is no response"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    // first time
                    if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                        && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 2)
                    {
                        mes(cx, &["you kneel and begin to chant to guthix"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you feel a rush of energy charge through your veins"])?;
                        delay(cx, 3).await?;
                        action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, true)?;
                        give(cx, Some(player), ItemId::GUTHIX_CAPE.id(), 1)?;
                        player.get_cache(cx)?.set(cx, "mage_arena", 3)?;
                        first_time_enchant = true;
                    }
                }
            } else if obj.get_id(cx)? == MageArena::ZAMORAK_STONE {
                if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                    && (player.get_cache(cx)?.get_int(cx, "mage_arena")? >= 3)
                {
                    mes(cx, &["you kneel and chant to zamorak"])?;
                    delay(cx, 3).await?;
                    if !self.already_has_cape(cx, player)? {
                        mes(cx, &["you feel a rush of energy charge through your veins"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["...and a cape appears before you"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::ZAMORAK_CAPE.id(), 1)?;
                    } else {
                        mes(cx, &["but there is no response"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    // first time
                    if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                        && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 2)
                    {
                        mes(cx, &["you kneel and begin to chant to zamorak"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you feel a rush of energy charge through your veins"])?;
                        delay(cx, 3).await?;
                        action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, true)?;
                        give(cx, Some(player), ItemId::ZAMORAK_CAPE.id(), 1)?;
                        player.get_cache(cx)?.set(cx, "mage_arena", 3)?;
                        first_time_enchant = true;
                    }
                }
            }
            if first_time_enchant {
                player.send_mini_game_complete(cx, self.get_mini_game_id(cx)?, None)?;
            }
            Ok(())
        })
    }
}
impl PlayerDeathTrigger for MageArena {
    fn on_player_death<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_attribute::<Obj>(cx, "spawned_kolodion", None)?.is_some() {
                player.set_attribute(cx, "spawned_kolodion", Obj::Null)?;
            }
            Ok(())
        })
    }
    fn block_player_death(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
impl SpellNpcTrigger for MageArena {
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array_object_objects(
                cx,
                Obj::from(n.get_id(cx)?),
                &[
                    Obj::from(NpcId::KOLODION_HUMAN.id()),
                    Obj::from(NpcId::KOLODION_OGRE.id()),
                    Obj::from(NpcId::KOLODION_SPIDER.id()),
                    Obj::from(NpcId::KOLODION_SOULESS.id()),
                    Obj::from(NpcId::KOLODION_DEMON.id()),
                ],
            )? {
                if !nn(&n.get_attribute::<Obj>(cx, "spawnedFor", None)?)?.equals(cx, Obj::from(player))? {
                    player.message(cx, Some("that mage is busy."))?;
                }
            } else if in_array_object_objects(
                cx,
                Obj::from(n.get_id(cx)?),
                &[
                    Obj::from(NpcId::BATTLE_MAGE_GUTHIX.id()),
                    Obj::from(NpcId::BATTLE_MAGE_ZAMORAK.id()),
                    Obj::from(NpcId::BATTLE_MAGE_SARADOMIN.id()),
                ],
            )? && ((!player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?)
                || (player.get_cache(cx)?.get_int(cx, "mage_arena")? < 2))
            {
                player.message(cx, Some("you are not yet ready to fight the battle mages"))?;
            }
            Ok(())
        })
    }
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::KOLODION_HUMAN.id()),
                Obj::from(NpcId::KOLODION_OGRE.id()),
                Obj::from(NpcId::KOLODION_SPIDER.id()),
                Obj::from(NpcId::KOLODION_SOULESS.id()),
                Obj::from(NpcId::KOLODION_DEMON.id()),
            ],
        )? {
            // A deliberate deviation (design §2, U76): a form summoned for no one, which only staff or a fixture makes, is
            // not blocked.
            let owner: Option<Obj> = n.get_attribute::<_>(cx, "spawnedFor", None)?;
            if owner.is_some() && (!nn(&owner)?.equals(cx, Obj::from(player))?) {
                return Ok(true);
            }
        } else if in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::BATTLE_MAGE_GUTHIX.id()),
                Obj::from(NpcId::BATTLE_MAGE_ZAMORAK.id()),
                Obj::from(NpcId::BATTLE_MAGE_SARADOMIN.id()),
            ],
        )? && ((!player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?)
            || (player.get_cache(cx)?.get_int(cx, "mage_arena")? < 2))
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
impl TakeObjTrigger for MageArena {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(((i.get_id(cx)? == ItemId::ZAMORAK_CAPE.id()) || (i.get_id(cx)? == ItemId::SARADOMIN_CAPE.id()))
            || (i.get_id(cx)? == ItemId::GUTHIX_CAPE.id()));
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((i.get_id(cx)? == ItemId::ZAMORAK_CAPE.id()) || (i.get_id(cx)? == ItemId::SARADOMIN_CAPE.id()))
                || (i.get_id(cx)? == ItemId::GUTHIX_CAPE.id())
            {
                if self.already_has_cape(cx, player)? {
                    player.message(cx, Some("you may only possess one sacred cape at a time"))?;
                } else {
                    let item: Item = Item::new_i32_i32(cx, i.get_id(cx)?, i.get_amount(cx)?)?;
                    player.get_world(cx)?.unregister_item(cx, Some(i))?;
                    player.play_sound(cx, "takeobject")?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(item))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for MageArena {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if get_max_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? < 60 {
                // TODO: Enter the arena game.
                say(cx, Some(player), Some(n), &["hello there", "what is this place?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "do not waste my time with trivial questions!",
                        "i am the great kolodion, master of battle magic",
                        "i have an arena to run",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["can i enter?"]).await?;
                npcsay(cx, Some(player), Some(n), &["hah, a wizard of your level..don't be absurd"]).await?;
            } else if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))? {
                let stage: i32 = player.get_cache(cx)?.get_int(cx, "mage_arena")?;
                /* Started but failed. */
                if stage == 1 {
                    say(cx, Some(player), Some(n), &["hi"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "you return young conjurer..",
                            "..you obviously have a taste for the darkside of magic",
                            "let us continue with the battle...now",
                        ],
                    )
                    .await?;
                    if self.cant_go(cx, player)? {
                        self.cant_go_message(cx, player).await?;
                        return Ok(());
                    }
                    teleport(cx, player, 229, 130)?;
                    delay_none(cx).await?;
                    set_current_level(cx, player, skill::attack(cx)?.id(cx)?, 0)?;
                    set_current_level(cx, player, skill::strength(cx)?.id(cx)?, 0)?;
                    // A deliberate deviation (design §2, U76): an unset stage, which only a fixture leaves, ends the return
                    // here.
                    if !player.get_cache(cx)?.has_key(cx, Some("kolodion_stage"))? {
                        return Ok(());
                    }
                    self.spawn_kolodion_player_i32_bool(
                        cx,
                        player,
                        player.get_cache(cx)?.get_int(cx, "kolodion_stage")?,
                        true,
                    )?;
                } else if stage == 2 {
                    say(cx, Some(player), Some(n), &["hello kolodion"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hello  young mage.. you're a tough one you"]).await?;
                    say(cx, Some(player), Some(n), &["what now?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "step into the magic pool, it will take you to the chamber",
                            "there you must decide which god you'll represent in the arena",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["ok .. thanks kolodion"]).await?;
                    npcsay(cx, Some(player), Some(n), &["that's what i'm here for"]).await?;
                } else if stage >= 3 {
                    say(cx, Some(player), Some(n), &["hello kolodion"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hey there, how are you?, enjoying the bloodshed?"]).await?;
                    say(cx, Some(player), Some(n), &["it's not bad, i've seen worse"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["i think i've had enough for now", "how can i use my new spells outside of the arena?"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["shame , you're a good battle mage", "hope to see you soon"],
                        )
                        .await?;
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "experience my friend, experience",
                                "once you've used the spell enough times in the arena...",
                                "...you'll be able to use them in the rest of runescape",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["good stuff"]).await?;
                        npcsay(cx, Some(player), Some(n), &["not so good for the citizens, they won't stand a chance"])
                            .await?;
                        say(cx, Some(player), Some(n), &["how am i doing so far?"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("Saradomin strike_casts"))?
                            && (player.get_cache(cx)?.get_int(cx, "Saradomin strike_casts")? >= 100)
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["you're fully trained to use the strike spell anywhere"],
                            )
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you still need to train with the strike spell...",
                                    "...inside the arena before you can use it outside",
                                ],
                            )
                            .await?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("Claws of Guthix_casts"))?
                            && (player.get_cache(cx)?.get_int(cx, "Claws of Guthix_casts")? >= 100)
                        {
                            npcsay(cx, Some(player), Some(n), &["you're fully trained to use the claw spell anywhere"])
                                .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you still need to train with the claw spell...",
                                    "...inside the arena before you can use it outside",
                                ],
                            )
                            .await?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("Flames of Zamorak_casts"))?
                            && (player.get_cache(cx)?.get_int(cx, "Flames of Zamorak_casts")? >= 100)
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["you're fully trained to use the flame spell anywhere"],
                            )
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you still need to train with the flame spell...",
                                    "...inside the arena before you can use it outside",
                                ],
                            )
                            .await?;
                        }
                    }
                }
            } else {
                say(cx, Some(player), Some(n), &["hello there", "what is this place?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "i am the great kolodion, master of battle magic ...",
                        "... and this is my battle arena",
                        "top wizards travel from all over to fight here",
                    ],
                )
                .await?;
                let choice: i32 =
                    multi(cx, player, Some(n), &["can i fight here?", "what's the point of that?", "that's barbaric"])
                        .await?;
                if choice == 0 {
                    self.canifight(cx, player, n).await?;
                } else if choice == 1 {
                    self.whatsthepoint(cx, player, n).await?;
                } else if choice == 2 {
                    self.barbaric(cx, player, n).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KOLODION.id());
    }
}
pub struct MageArenaAnon1 {
    outer: Rc<MageArena>,
    player: Player,
}
impl DelayedEventHooks for MageArenaAnon1 {
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        let recent_maged: bool =
            nn(&nn(&this.get_owner(cx)?)?.get_attribute::<bool>(cx, "maged_kolodion", Some(false))?)?;
        /* Player logged out. */
        if (!nn(&this.get_owner(cx)?)?.is_logged_in(cx)?) || nn(&this.get_owner(cx)?)?.is_removed(cx)? {
            this.stop(cx)?;
            return Ok(());
        }
        if !nn(&nn(&this.get_owner(cx)?)?.get_location(cx)?)?.in_mage_arena(cx)? {
            this.stop(cx)?;
            return Ok(());
        }
        if nn(&this.get_owner(cx)?)?.in_combat(cx)? {
            return Ok(());
        }
        if !recent_maged {
            return Ok(());
        }
        if detached::random(cx, 0, 1)? == 1 {
            nn(&this.get_owner(cx)?)?.set_attribute(cx, "maged_kolodion", Obj::from(false))?;
            return Ok(());
        }
        let send_update: bool = nn(&this.get_owner(cx)?)?.get_client_limitations(cx)?.supports_skill_update(cx)?;
        if (nn(&this.get_owner(cx)?)?.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)? > 0)
            || (nn(&this.get_owner(cx)?)?.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? > 0)
        {
            nn(&this.get_owner(cx)?)?.get_skills(cx)?.set_level_i32_i32_bool(
                cx,
                skill::attack(cx)?.id(cx)?,
                0,
                send_update,
            )?;
            nn(&this.get_owner(cx)?)?.get_skills(cx)?.set_level_i32_i32_bool(
                cx,
                skill::strength(cx)?.id(cx)?,
                0,
                send_update,
            )?;
            if !send_update {
                nn(&this.get_owner(cx)?)?.get_skills(cx)?.send_update_all(cx)?;
            }
        }
        let guthix: Option<Npc> = Some(detached::ifnearvisnpc(cx, self.player, NpcId::BATTLE_MAGE_GUTHIX.id(), 2)?);
        let zamorak: Option<Npc> = Some(detached::ifnearvisnpc(cx, self.player, NpcId::BATTLE_MAGE_ZAMORAK.id(), 2)?);
        let saradomin: Option<Npc> =
            Some(detached::ifnearvisnpc(cx, self.player, NpcId::BATTLE_MAGE_SARADOMIN.id(), 2)?);
        let random_message: Arr<String> = arr![
            "@yel@zamorak mage: feel the wrath of zamarok".to_string(),
            "@yel@Saradomin mage: feel the wrath of Saradomin".to_string(),
            "@yel@guthix mage: feel the wrath of guthix".to_string(),
        ];
        nn(&this.get_owner(cx)?)?.set_attribute(cx, "maged_kolodion", Obj::from(false))?;
        if guthix.is_some() && nn(&guthix)?.within_range_entity_i32(cx, this.get_owner(cx)?.map(Into::into), 1)? {
            self.outer.god_spell_object(cx, this.get_owner(cx)?.map(Into::into), Spells::CLAWS_OF_GUTHIX)?;
            self.player.message(cx, Some(&random_message.get(2)?))?;
            if get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? < 20 {
                nn(&this.get_owner(cx)?)?.damage(cx, 2)?;
            } else {
                nn(&this.get_owner(cx)?)?.damage(
                    cx,
                    ((get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64) * 0.08).ceil()
                        as i32,
                )?;
            }
        } else if zamorak.is_some()
            && nn(&zamorak)?.within_range_entity_i32(cx, this.get_owner(cx)?.map(Into::into), 1)?
        {
            self.outer.god_spell_object(cx, this.get_owner(cx)?.map(Into::into), Spells::FLAMES_OF_ZAMORAK)?;
            self.player.message(cx, Some(&random_message.get(0)?))?;
            if get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? < 20 {
                nn(&this.get_owner(cx)?)?.damage(cx, 2)?;
            } else {
                nn(&this.get_owner(cx)?)?.damage(
                    cx,
                    ((get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64) * 0.08).ceil()
                        as i32,
                )?;
            }
        } else if saradomin.is_some()
            && nn(&saradomin)?.within_range_entity_i32(cx, this.get_owner(cx)?.map(Into::into), 1)?
        {
            self.outer.god_spell_object(cx, this.get_owner(cx)?.map(Into::into), Spells::SARADOMIN_STRIKE)?;
            self.player.message(cx, Some(&random_message.get(1)?))?;
            if get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? < 20 {
                nn(&this.get_owner(cx)?)?.damage(cx, 2)?;
            } else {
                nn(&this.get_owner(cx)?)?.damage(
                    cx,
                    ((get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64) * 0.08).ceil()
                        as i32,
                )?;
            }
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.mage_arena.MageArena$1"
    }
}
pub struct MageArenaAnon2 {
    outer: Rc<MageArena>,
    player: Player,
}
impl DelayedEventHooks for MageArenaAnon2 {
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        let npc: Option<Npc> = nn(&this.get_owner(cx)?)?.get_attribute_str::<_>(cx, "spawned_kolodion")?;
        let recent_maged: bool =
            nn(&nn(&this.get_owner(cx)?)?.get_attribute::<bool>(cx, "maged_kolodion", Some(false))?)?;
        if npc.is_none() {
            return Ok(());
        }
        /* Player logged out. */
        if (!nn(&this.get_owner(cx)?)?.is_logged_in(cx)?) || nn(&this.get_owner(cx)?)?.is_removed(cx)? {
            nn(&npc)?.remove(cx)?;
            this.stop(cx)?;
            return Ok(());
        }
        /* Npc has been removed from the world. */
        if !self.player.get_world(cx)?.has_npc(cx, npc)? {
            this.stop(cx)?;
            return Ok(());
        }
        /* Player has left the area */
        if !nn(&npc)?.within_range_entity(cx, this.get_owner(cx)?.map(Into::into))? {
            nn(&npc)?.remove(cx)?;
            this.stop(cx)?;
            return Ok(());
        }
        if nn(&this.get_owner(cx)?)?.in_combat(cx)? {
            return Ok(());
        }
        if !nn(&npc)?.within_range_entity_i32(cx, this.get_owner(cx)?.map(Into::into), 8)? {
            return Ok(());
        }
        if ((detached::random(cx, 1, 100)? != 1) && (!recent_maged)) {
            return Ok(());
        }
        if (detached::random(cx, 0, 1)? == 1) && recent_maged {
            // just message
            nn(&this.get_owner(cx)?)?.message(
                cx,
                (if nn(&data_conversions::get_random(&cx.detached())?)?.next_boolean(cx)? {
                    Some("@yel@kolodion: die you foolish mortal".to_string())
                } else {
                    Some("@yel@kolodion: the bigger the better".to_string())
                })
                .as_deref(),
            )?;
            nn(&this.get_owner(cx)?)?.set_attribute(cx, "maged_kolodion", Obj::from(false))?;
            return Ok(());
        }
        let mut transform_stage: i32 = 0;
        match NpcId::get_by_id(cx, nn(&npc)?.get_id(cx)?)? {
            NpcId::KOLODION | NpcId::KOLODION_OGRE => {
                transform_stage = 0;
            }
            NpcId::KOLODION_SPIDER => {
                transform_stage = 1;
            }
            NpcId::KOLODION_SOULESS => {
                transform_stage = 2;
            }
            NpcId::KOLODION_DEMON => {
                transform_stage = 3;
            }
            _ => {}
        }
        let all_elems: bool = transform_stage >= 2;
        let spell_type: i32 = detached::random(cx, 0, 1 + (if all_elems { 1 } else { 0 }))?;
        match spell_type {
            0 => {
                //claws of guthix
                self.outer.god_spell_object(cx, this.get_owner(cx)?.map(Into::into), Spells::CLAWS_OF_GUTHIX)?;
            }
            1 => {
                //saradomin strike
                self.outer.god_spell_object(cx, this.get_owner(cx)?.map(Into::into), Spells::SARADOMIN_STRIKE)?;
            }
            2 => {
                //flames of zamorak
                self.outer.god_spell_object(cx, this.get_owner(cx)?.map(Into::into), Spells::FLAMES_OF_ZAMORAK)?;
            }
            _ => {}
        }
        // how many lvls needed for +1 dmg (min 16, max 25)
        let reciprocal_slope: i32 = (1.0
            / (0.06 - ((0.01 / 48.0) * (get_max_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64))))
            .floor() as i32;
        // what is the lvl "shift" per new transformation to calculate dmg
        let shift_per_phase: i32 = fastrsc_java::number::round(
            ((0.004 * (get_max_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64)) + 0.4)
                * (reciprocal_slope as f64),
        ) as i32;
        let messages: List<Arr<String>> = {
            let made = List::new();
            made.add(arr!["@yel@kolodion: roooaar".to_string(), "claws grab you from below".to_string(),]);
            made.add(arr![
                "@yel@kolodion: aaarrgghhh".to_string(),
                "@yel@kolodion: feel the power of the elements".to_string(),
                "you are hit by a lightning bolt".to_string(),
            ]);
            made.add(arr![
                "@yel@kolodion: feel the power of the elements mortal".to_string(),
                "you burst into flames".to_string(),
            ]);
            made
        };
        if ((transform_stage == 3) && (spell_type == 2))
            && nn(&data_conversions::get_random(&cx.detached())?)?.next_boolean(cx)?
        {
            // replace message of flames of zamorak
            messages
                .set(2, arr!["@yel@kolodion: burn fool ....burn".to_string(), "you burst into flames".to_string(),])?;
        }
        nn(&this.get_owner(cx)?)?.set_attribute(cx, "maged_kolodion", Obj::from(false))?;
        // mes throwing currently error here
        //mes(messages.get(spell_type));
        // temporary below
        for message in messages.get(spell_type)?.to_vec() {
            nn(&this.get_owner(cx)?)?.message(cx, Some(&message))?;
            detached::delay(cx, 2)?;
        }
        detached::delay(cx, 3)?;
        nn(&this.get_owner(cx)?)?.damage(
            cx,
            ((((get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64)
                + (((transform_stage as f64) - 1.0) * (shift_per_phase as f64)))
                .max(0.0)
                / (reciprocal_slope as f64))
                .ceil() as i32)
                + 1,
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.mage_arena.MageArena$2"
    }
}
