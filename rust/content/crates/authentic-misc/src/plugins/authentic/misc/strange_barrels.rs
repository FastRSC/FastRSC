// Translated from fastrsc/content/plugins/authentic/misc/StrangeBarrels.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::addloc_game_object;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::delloc;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct StrangeBarrels {
    me: Weak<StrangeBarrels>,
}
impl StrangeBarrels {
    pub const STRANGE_BARREL: i32 = 1178;
    pub const FOOD: &'static [i32] = &[
        ItemId::BREAD.id(),
        ItemId::SPINACH_ROLL.id(),
        ItemId::SLICE_OF_CAKE.id(),
        ItemId::HALF_A_MEAT_PIE.id(),
        ItemId::CHEESE.id(),
        ItemId::HALF_A_REDBERRY_PIE.id(),
        ItemId::HALF_AN_APPLE_PIE.id(),
        ItemId::FRESH_PINEAPPLE.id(),
    ];
    pub const POTION: &'static [i32] = &[
        ItemId::ONE_DEFENSE_POTION.id(),
        ItemId::ONE_STRENGTH_POTION.id(),
        ItemId::ONE_RESTORE_PRAYER_POTION.id(),
        ItemId::ONE_ATTACK_POTION.id(),
    ];
    pub const OTHER: &'static [i32] = &[
        ItemId::ROPE.id(),
        ItemId::ROCKS.id(),
        ItemId::SHIP_TICKET.id(),
        ItemId::UNIDENTIFIED_SNAKE_WEED.id(),
        ItemId::COINS.id(),
        ItemId::BOW_STRING.id(),
        ItemId::BRONZE_PICKAXE.id(),
        ItemId::CASKET.id(),
        ItemId::GOLD_BAR.id(),
        ItemId::LOGS.id(),
        ItemId::PARAMAYA_REST_TICKET.id(),
        ItemId::STEEL_PICKAXE.id(),
        ItemId::TINDERBOX.id(),
        ItemId::LIT_TORCH.id(),
    ];
    pub const WEAPON: &'static [i32] = &[
        ItemId::BRONZE_THROWING_DART.id(),
        ItemId::BRONZE_THROWING_KNIFE.id(),
        ItemId::RUNE_THROWING_KNIFE.id(),
        ItemId::MITHRIL_THROWING_KNIFE.id(),
        ItemId::STEEL_THROWING_DART.id(),
        ItemId::IRON_THROWING_DART.id(),
        ItemId::MITHRIL_THROWING_DART.id(),
        ItemId::IRON_THROWING_KNIFE.id(),
        ItemId::STEEL_THROWING_KNIFE.id(),
        ItemId::ADAMANTITE_THROWING_KNIFE.id(),
        ItemId::ADAMANTITE_THROWING_DART.id(),
    ];
    pub const RUNES: &'static [i32] =
        &[ItemId::EARTH_RUNE.id(), ItemId::WATER_RUNE.id(), ItemId::AIR_RUNE.id(), ItemId::FIRE_RUNE.id()];
    pub const CERTIFICATE: &'static [i32] = &[
        ItemId::COAL_CERTIFICATE.id(),
        ItemId::MITHRIL_ORE_CERTIFICATE.id(),
        ItemId::RAW_BASS_CERTIFICATE.id(),
        ItemId::RAW_LOBSTER_CERTIFICATE.id(),
        ItemId::SWORDFISH_CERTIFICATE.id(),
        ItemId::RAW_SHARK_CERTIFICATE.id(),
        ItemId::SHARK_CERTIFICATE.id(),
        ItemId::WILLOW_LOGS_CERTIFICATE.id(),
        ItemId::YEW_LOGS_CERTIFICATE.id(),
    ];
    // TODO CHECK IDS ON AMBIGUOUS NPCS
    pub const MONSTER: &'static [i32] = &[
        NpcId::CHAOS_DWARF.id(),
        NpcId::DARK_WARRIOR.id(),
        NpcId::DARKWIZARD_LVL13.id(),
        NpcId::DEADLY_RED_SPIDER.id(),
        NpcId::DEATH_WING.id(),
        NpcId::GIANT.id(),
        NpcId::GIANT_BAT.id(),
        NpcId::MUGGER.id(),
        NpcId::GIANT_SPIDER_LVL8.id(),
        NpcId::ZOMBIE_LVL24_GEN.id(),
        NpcId::SKELETON_LVL25.id(),
        NpcId::SKELETON_LVL21.id(),
        NpcId::RAT_LVL13.id(),
        NpcId::HOBGOBLIN_LVL32.id(),
        NpcId::MOSS_GIANT.id(),
        NpcId::BLACK_KNIGHT.id(),
        NpcId::SKELETON_LVL31.id(),
        NpcId::RAT_LVL8.id(),
        NpcId::SCORPION.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<StrangeBarrels>> {
        Ok(Rc::new_cyclic(|me| StrangeBarrels { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<StrangeBarrels> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn spawn_monster(&self, cx: &Cx, player: Player, x: i32, y: i32) -> Result<()> {
        let randomize_monster: i32 = data_conversions::random(cx, 0, (Arr::of(StrangeBarrels::MONSTER).len() - 1))?;
        let selected_monster: i32 = Arr::of(StrangeBarrels::MONSTER).get(randomize_monster)?;
        let monster: Option<Npc> = addnpc(cx, player.get_world(cx)?, selected_monster, x, y, 60000 * 3)?; // 3 minutes
        delay_none(cx).await?;
        if monster.is_some() {
            nn(&monster)?.start_combat(cx, Some(player.into()))?;
        }
        Ok(())
    }
    pub fn spawn_item(&self, cx: &Cx, player: Player, x: i32, y: i32) -> Result<()> {
        let randomize_reward: i32 = data_conversions::random(cx, 0, 100)?;
        let mut select_item_array: Arr<i32> = Arr::of(StrangeBarrels::OTHER);
        if (randomize_reward >= 0) && (randomize_reward <= 14) {
            // 15%
            select_item_array = Arr::of(StrangeBarrels::FOOD);
        } else if (randomize_reward >= 15) && (randomize_reward <= 29) {
            // 15%
            select_item_array = Arr::of(StrangeBarrels::POTION);
        } else if (randomize_reward >= 30) && (randomize_reward <= 44) {
            // 15%
            select_item_array = Arr::of(StrangeBarrels::RUNES);
        } else if (randomize_reward >= 45) && (randomize_reward <= 59) {
            // 15%
            select_item_array = Arr::of(StrangeBarrels::CERTIFICATE);
        } else if (randomize_reward >= 60) && (randomize_reward <= 89) {
            // 30%
            select_item_array = Arr::of(StrangeBarrels::OTHER);
        } else if (randomize_reward >= 90) && (randomize_reward <= 100) {
            // 11%
            select_item_array = Arr::of(StrangeBarrels::WEAPON);
        }
        let randomize_item: i32 = data_conversions::random(cx, 0, (select_item_array.len() - 1))?;
        let selected_item: i32 = select_item_array.get(randomize_item)?;
        if selected_item == 10 {
            addobject(cx, selected_item, 100, x, y, player)?;
        } else {
            addobject(cx, selected_item, 1, x, y, player)?;
        }
        Ok(())
    }
}
impl OpLocTrigger for StrangeBarrels {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == StrangeBarrels::STRANGE_BARREL);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == StrangeBarrels::STRANGE_BARREL {
                let action: i32 = data_conversions::random(cx, 0, 4)?;
                if action != 0 {
                    player.message(cx, Some("You smash the barrel open."))?;
                    delloc(cx, Some(obj))?;
                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                player.get_world(cx)?,
                                None,
                                40000,
                                "Smash Strange Barrel",
                                Rc::new(StrangeBarrelsAnon1 {
                                    outer: self.rc(),
                                    player: player.clone(),
                                    obj: obj.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?; // 40 seconds

                    /*
                     Out comes a NPC only.
                    */
                    if action == 1 {
                        self.spawn_monster(cx, player, obj.get_x(cx)?, obj.get_y(cx)?).await?;
                    } else {
                        /*
                         Out comes an item only.
                        */
                        if action == 2 {
                            self.spawn_item(cx, player, obj.get_x(cx)?, obj.get_y(cx)?)?;
                        } else {
                            /*
                             Out comes both a NPC and an ITEM.
                            */
                            if action == 3 {
                                self.spawn_item(cx, player, obj.get_x(cx)?, obj.get_y(cx)?)?;
                                self.spawn_monster(cx, player, obj.get_x(cx)?, obj.get_y(cx)?).await?;
                            } else {
                                /*
                                 Smash the barrel and get randomly hit from 0-14 damage.
                                */
                                if action == 4 {
                                    player.message(cx, Some("The barrel explodes..."))?;
                                    player.message(cx, Some("...you take some damage..."))?;
                                    display_teleport_bubble(cx, player, obj.get_x(cx)?, obj.get_y(cx)?, true)?;
                                    player.damage(cx, data_conversions::random(cx, 0, 14)?)?;
                                }
                            }
                        }
                    }
                } else {
                    /*
                     Smash the barrel open but nothing happens.
                    */
                    if data_conversions::random(cx, 0, 1)? != 1 {
                        player.message(cx, Some("You smash the barrel open."))?;
                        delloc(cx, Some(obj))?;
                        addloc(cx, obj.get_world(cx)?, obj.get_loc(cx)?, 40000)?; // 40 seconds
                    } else {
                        if data_conversions::random(cx, 0, 1)? != 0 {
                            player.message(cx, Some("You were unable to smash this barrel open."))?;
                            mes(cx, &["You hit the barrel at the wrong angle."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You're heavily jarred from the vibrations of the blow."])?;
                            delay(cx, 2).await?;
                            let reduce_attack: i32 = data_conversions::random(cx, 1, 3)?;
                            let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                            player.message(cx, Some(&format!("Your attack is reduced by {}.", reduce_attack)))?;
                            player.get_skills(cx)?.set_level_i32_i32_bool(
                                cx,
                                skill::attack(cx)?.id(cx)?,
                                player.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)? - reduce_attack,
                                send_update,
                            )?;
                            if !send_update {
                                player.get_skills(cx)?.send_update_all(cx)?;
                            }
                        } else {
                            player.message(cx, Some("You were unable to smash this barrel open."))?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
pub struct StrangeBarrelsAnon1 {
    outer: Rc<StrangeBarrels>,
    player: Player,
    obj: GameObject,
}
impl SingleEventHooks for StrangeBarrelsAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let new_object_x: i32 = data_conversions::random(&cx.detached(), 467, 476)?;
        let new_object_y: i32 = data_conversions::random(&cx.detached(), 3699, 3714)?;
        if nn(&self.player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, new_object_x, new_object_y)?))?
            .get_game_object(cx, point::location(cx, new_object_x, new_object_y)?, self.player.into())?
            .is_some()
        {
            addloc_game_object(
                cx,
                Some(GameObject::new_world_game_object_loc(cx, self.obj.get_world(cx)?, self.obj.get_loc(cx)?)?),
            )?;
        } else {
            addloc_game_object(
                cx,
                Some(GameObject::new(
                    cx,
                    self.obj.get_world(cx)?,
                    Some(point::location(cx, new_object_x, new_object_y)?),
                    1178,
                    0,
                    0,
                )?),
            )?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.misc.StrangeBarrels$1"
    }
}
/*
 * What I have discovered from barrels is the food, potions, misc, weapon, runes, certificates and monsters.
 * There are 8 ways that the barrel behave - more comment below.
 * The barrel is smashed and then after 40 seconds it adds on a new randomized coord in the cave area.
 */
