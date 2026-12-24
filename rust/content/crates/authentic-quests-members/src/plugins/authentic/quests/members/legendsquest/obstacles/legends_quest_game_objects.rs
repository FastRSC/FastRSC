// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_nezikchened::LegendsQuestNezikchened;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addnpc_player_i32_i32_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::create_ground_item_delayed_remove;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::skills::mining::mining::Mining;
use fastrsc_content_common::plugins::authentic::skills::thieving::thieving::Thieving;

pub struct LegendsQuestGameObjects {
    me: Weak<LegendsQuestGameObjects>,
    pub refillable: Field<Arr<i32>>,
    pub refilled: Field<Arr<i32>>,
}
impl LegendsQuestGameObjects {
    // Objects
    pub const LEGENDS_CUPBOARD: i32 = 1149;
    pub const GRAND_VIZIERS_DESK: i32 = 1177;
    pub const TOTEM_POLE: i32 = 1169;
    pub const ROCK: i32 = 1151;
    pub const TALL_REEDS: i32 = 1163;
    pub const SHALLOW_WATER: i32 = 582;
    pub const CRATE_: i32 = 1144;
    pub const CRUDE_BED: i32 = 1162;
    pub const CRUDE_DESK: i32 = 1032;
    pub const TABLE: i32 = 1161;
    pub const BOOKCASE: i32 = 931;
    pub const CAVE_ENTRANCE_LEAVE_DUNGEON: i32 = 1158;
    pub const CAVE_ENTRANCE_FROM_BOULDERS: i32 = 1159;
    pub const CAVE_ANCIENT_WOODEN_DOORS: i32 = 1160;
    pub const HEAVY_METAL_GATE: i32 = 1033;
    pub const HALF_BURIED_REMAINS: i32 = 1168;
    pub const CARVED_ROCK: i32 = 1037;
    pub const WOODEN_BEAM: i32 = 1156;
    pub const ROPE_UP: i32 = 1167;
    pub const RED_EYE_ROCK: i32 = 1148;
    pub const ANCIENT_LAVA_FURNACE: i32 = 1146;
    pub const CAVERNOUS_OPENING: i32 = 1145;
    pub const ECHNED_ZEKIN_ROCK: i32 = 1116;
    pub const FERTILE_EARTH: i32 = 1113;
    pub const SMASH_BOULDERS: &'static [i32] = &[1117, 1184, 1185];
    pub const BABY_YOMMI_TREE: i32 = 1112;
    pub const YOMMI_TREE: i32 = 1107;
    pub const DEAD_YOMMI_TREE: i32 = 1141;
    pub const GROWN_YOMMI_TREE: i32 = 1108;
    pub const ROTTEN_YOMMI_TREE: i32 = 1172;
    pub const CHOPPED_YOMMI_TREE: i32 = 1109;
    pub const TRIMMED_YOMMI_TREE: i32 = 1110;
    pub const CRAFTED_TOTEM_POLE: i32 = 1111;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestGameObjects>> {
        #[allow(unused_mut)]
        let mut this_refillable: Arr<i32> = arr![1188, 1266, 21, 140, 341, 465,];
        #[allow(unused_mut)]
        let mut this_refilled: Arr<i32> = arr![1189, 1267, 50, 141, 342, 464,];
        Ok(Rc::new_cyclic(|me| LegendsQuestGameObjects {
            me: me.clone(),
            refillable: Field::new(this_refillable),
            refilled: Field::new(this_refilled),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestGameObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn replace_totem_pole(&self, cx: &Cx, player: Player, obj: GameObject, called_gujuo: bool) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TOTEM_POLE.id(), Some(false))? {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 9 {
                player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 10)?;
            }
            changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 16, 1170)?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TOTEM_POLE.id())?))?;
            mes(cx, &["You remove the evil totem pole."])?;
            delay(cx, 3).await?;
            mes(cx, &["And replace it with the one you carved yourself."])?;
            delay(cx, 3).await?;
            mes(cx, &["As you do so, you feel a lightness in the air,"])?;
            delay(cx, 3).await?;
            player.message(cx, Some("almost as if the Kharazi jungle were sighing."))?;
            player.message(cx, Some("Perhaps Gujuo would like to see the totem pole."))?;
            if called_gujuo {
                let gujuo: Option<Npc> = addnpc(
                    cx,
                    obj.get_world(cx)?,
                    NpcId::GUJUO.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    TimeUnit::SECONDS.to_millis(cx, 150)? as i32,
                )?;
                if gujuo.is_some() {
                    nn(&gujuo)?.initialize_talk_script(cx, player)?;
                }
            }
        } else {
            player.message(cx, Some("I shall replace it with the Totem pole"))?;
        }
        Ok(())
    }
    pub fn block_descend_beam_post_quest(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
            && (!nn(&config(cx)?)?.locked_post_quest_regions_accessible(cx)?));
    }
}
impl OpLocTrigger for LegendsQuestGameObjects {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(LegendsQuestGameObjects::GRAND_VIZIERS_DESK),
                Obj::from(LegendsQuestGameObjects::LEGENDS_CUPBOARD),
                Obj::from(LegendsQuestGameObjects::TOTEM_POLE),
                Obj::from(LegendsQuestGameObjects::ROCK),
                Obj::from(LegendsQuestGameObjects::TALL_REEDS),
                Obj::from(LegendsQuestGameObjects::SHALLOW_WATER),
                Obj::from(LegendsQuestGameObjects::CAVE_ENTRANCE_LEAVE_DUNGEON),
                Obj::from(LegendsQuestGameObjects::CRATE_),
                Obj::from(LegendsQuestGameObjects::TABLE),
                Obj::from(LegendsQuestGameObjects::BOOKCASE),
                Obj::from(LegendsQuestGameObjects::CAVE_ENTRANCE_FROM_BOULDERS),
                Obj::from(LegendsQuestGameObjects::CRUDE_DESK),
                Obj::from(LegendsQuestGameObjects::CAVE_ANCIENT_WOODEN_DOORS),
                Obj::from(LegendsQuestGameObjects::HEAVY_METAL_GATE),
                Obj::from(LegendsQuestGameObjects::HALF_BURIED_REMAINS),
                Obj::from(LegendsQuestGameObjects::CARVED_ROCK),
                Obj::from(LegendsQuestGameObjects::WOODEN_BEAM),
                Obj::from(LegendsQuestGameObjects::WOODEN_BEAM + 1),
                Obj::from(LegendsQuestGameObjects::ROPE_UP),
                Obj::from(LegendsQuestGameObjects::RED_EYE_ROCK),
                Obj::from(LegendsQuestGameObjects::ANCIENT_LAVA_FURNACE),
                Obj::from(LegendsQuestGameObjects::CAVERNOUS_OPENING),
                Obj::from(LegendsQuestGameObjects::ECHNED_ZEKIN_ROCK),
                Obj::from(LegendsQuestGameObjects::CRAFTED_TOTEM_POLE),
                Obj::from(LegendsQuestGameObjects::TOTEM_POLE + 1),
            ],
        )? || in_array(cx, obj.get_id(cx)?, Some(Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS)))?)
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::CRUDE_BED)
                && fastrsc_java::string::equals_ignore_case(&command, "search")));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestGameObjects::ECHNED_ZEKIN_ROCK {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8 {
                    mes(cx, &["The rock moves quite easily."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("And the spirit of Echned Zekin seems to have disapeared."))?;
                    changeloc(
                        cx,
                        Some(obj),
                        nn(&config(cx)?)?.scaled_game_ms(cx, 10000)? as i32,
                        LegendsQuestGameObjects::SHALLOW_WATER,
                    )?;
                    return Ok(());
                }
                let mut echned: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ECHNED_ZEKIN.id(), 2)?;
                if echned.is_none() {
                    mes(cx, &["A thick, green mist seems to emanate from the water..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It slowly congeals into the shape of a body..."])?;
                    delay(cx, 2).await?;
                    echned = addnpc_player_i32_i32_i32_i32_i32(
                        cx,
                        player,
                        NpcId::ECHNED_ZEKIN.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        0,
                        TimeUnit::SECONDS.to_millis(cx, 180)? as i32,
                    )?;
                    if echned.is_some() {
                        delay(cx, 2).await?;
                        mes_npc_strs(cx, echned, &["Which slowly floats towards you."])?;
                        delay(cx, 2).await?;
                        nn(&echned)?.initialize_talk_script(cx, player)?;
                    }
                    return Ok(());
                }
                if echned.is_some() {
                    nn(&echned)?.initialize_talk_script(cx, player)?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CAVERNOUS_OPENING {
                if fastrsc_java::string::equals_ignore_case(&command, "enter") {
                    if player.get_y(cx)? >= 3733 {
                        player.message(cx, Some("You enter the dark cave..."))?;
                        player.teleport(cx, 395, 3725)?;
                    } else {
                        if player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))?
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                == (-1))
                        {
                            mes(cx, &["You walk carefully into the darkness of the cavern.."])?;
                            delay(cx, 2).await?;
                            player.teleport(cx, 395, 3733)?;
                        } else {
                            mes(cx, &["You walk into an invisible barrier..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["Somekind of magical force will not allow you to pass into the cavern."])?;
                            delay_none(cx).await?;
                        }
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "search") {
                    if player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))? {
                        mes(cx, &["You can see a glowing crystal shape in the wall."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["It looks like the Crystal is magical, "])?;
                        delay(cx, 2).await?;
                        mes(cx, &["it allows access to the cavern."])?;
                        delay(cx, 2).await?;
                    } else {
                        mes(cx, &["You see a heart shaped depression in the wall next to the cavern."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["And a message reads..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["@gre@All ye who stand 'ere the dragons teeth,"])?;
                        delay(cx, 2).await?;
                        mes(cx, &["@gre@Place your full true heart and proceed..."])?;
                        delay_none(cx).await?;
                    }
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::ANCIENT_LAVA_FURNACE {
                if fastrsc_java::string::equals_ignore_case(&command, "look") {
                    mes(cx, &["This is an ancient looking furnace."])?;
                    delay_none(cx).await?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "search") {
                    mes(cx, &["You search the lava furnace."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You find a small compartment that you may be able to use."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Strangely, it looks as if it is designed for a specific purpose..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["to fuse things together at very high temperatures..."])?;
                    delay_none(cx).await?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::RED_EYE_ROCK {
                mes(cx, &["These rocks look somehow manufactured.."])?;
                delay_none(cx).await?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::ROPE_UP {
                player.message(cx, Some("You climb the rope back out again."))?;
                player.teleport(cx, 471, 3707)?;
            } else if obj.get_id(cx)? == (LegendsQuestGameObjects::WOODEN_BEAM + 1) {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 9)
                    || self.block_descend_beam_post_quest(cx, player)?
                {
                    mes(cx, &["The rope snaps as you're about to climb down it."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Perhaps you need a new rope."])?;
                    delay(cx, 2).await?;
                    return Ok(());
                }
                mes(cx, &["This rope climb looks pretty dangerous,"])?;
                delay(cx, 2).await?;
                mes(cx, &["Are you sure you want to go down?"])?;
                delay(cx, 2).await?;
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Yes,I'll go down the rope...", "No way do I want to go down there."],
                )
                .await?;
                if menu == 0 {
                    mes(cx, &["You prepare to climb down the rope..."])?;
                    delay(cx, 2).await?;
                    say(cx, Some(player), None, &["! Gulp !"]).await?;
                    delay(cx, 2).await?;
                    if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 0)
                        && (!player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))?))
                        || self.block_descend_beam_post_quest(cx, player)?
                    {
                        mes(cx, &["...but a terrible fear grips you..."])?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("And you can go no further."))?;
                    } else {
                        let rnd: i32 = data_conversions::random(cx, 0, 4)?;
                        if rnd == 0 {
                            mes(cx, &["but fear stabs at your heart..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["and you lose concentration,"])?;
                            delay(cx, 2).await?;
                            mes(cx, &["you slip and fall...."])?;
                            delay(cx, 2).await?;
                            player.damage(cx, data_conversions::random(cx, 10, 15)?)?;
                        } else {
                            mes(cx, &["And although fear stabs at your heart..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You shimmey down the rope..."])?;
                            delay(cx, 2).await?;
                        }
                        player.teleport(cx, 426, 3707)?;
                    }
                } else if menu == 1 {
                    player.message(cx, Some("You decide not to go down the rope."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::WOODEN_BEAM {
                player.message(cx, Some("You search the wooden beam..."))?;
                if player.get_cache(cx)?.has_key(cx, Some("legends_wooden_beam"))? {
                    player.message(cx, Some("You search the wooden beam and find the rope you attached."))?;
                    changeloc(
                        cx,
                        Some(obj),
                        nn(&config(cx)?)?.game_tick(cx)? * 8,
                        LegendsQuestGameObjects::WOODEN_BEAM + 1,
                    )?;
                } else {
                    mes(cx, &["You see nothing special about this..."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Perhaps if you had a rope, it might be more functional."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CARVED_ROCK {
                mes(cx, &["You see a delicate inscription on the rock, it says,"])?;
                delay(cx, 2).await?;
                mes(cx, &["@gre@'Once there were crystals to make the pool shine,'"])?;
                delay(cx, 3).await?;
                mes(cx, &["@gre@'Ordered in stature to retrieve what's mine.'"])?;
                delay_none(cx).await?;
                let mut gem: String = "".to_string();
                let mut gem_id: i32 = -1;
                let mut attached: bool = false;
                let mut attach_mode: i32 = -1;
                // opal
                if (obj.get_x(cx)? == 471) && (obj.get_y(cx)? == 3722) {
                    gem = "Opal".to_string();
                    gem_id = ItemId::OPAL.id();
                    attach_mode = 1;
                } else {
                    // emerald
                    if (obj.get_x(cx)? == 474) && (obj.get_y(cx)? == 3730) {
                        gem = "Emerald".to_string();
                        gem_id = ItemId::EMERALD.id();
                        attach_mode = 2;
                    } else {
                        // ruby
                        if (obj.get_x(cx)? == 471) && (obj.get_y(cx)? == 3734) {
                            gem = "Ruby".to_string();
                            gem_id = ItemId::RUBY.id();
                            attach_mode = 3;
                        } else {
                            // diamond
                            if (obj.get_x(cx)? == 466) && (obj.get_y(cx)? == 3739) {
                                gem = "Diamond".to_string();
                                gem_id = ItemId::DIAMOND.id();
                                attach_mode = 4;
                            } else {
                                // sapphire
                                if (obj.get_x(cx)? == 460) && (obj.get_y(cx)? == 3737) {
                                    gem = "Sapphire".to_string();
                                    gem_id = ItemId::SAPPHIRE.id();
                                    attach_mode = 5;
                                } else {
                                    // red topaz
                                    if (obj.get_x(cx)? == 464) && (obj.get_y(cx)? == 3730) {
                                        gem = "Topaz".to_string();
                                        gem_id = ItemId::RED_TOPAZ.id();
                                        attach_mode = 6;
                                    } else {
                                        // jade
                                        if (obj.get_x(cx)? == 469) && (obj.get_y(cx)? == 3728) {
                                            gem = "Jade".to_string();
                                            gem_id = ItemId::JADE.id();
                                            attach_mode = 7;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                attached = player.get_cache(cx)?.has_key(cx, Some(&format!("legends_attach_{}", attach_mode)))?;
                if (!(gem == "")) && attached {
                    //Set this to 2 so the gem cannot be taken at this point.
                    player.get_cache(cx)?.set(cx, &format!("legends_attach_{}", attach_mode), 2)?;
                    if gem_id > (-1) {
                        create_ground_item_delayed_remove(
                            cx,
                            GroundItem::new(
                                cx,
                                player.get_world(cx)?,
                                gem_id,
                                obj.get_x(cx)?,
                                obj.get_y(cx)?,
                                1,
                                Some(player),
                            )?,
                            nn(&config(cx)?)?.game_tick(cx)? * 8,
                        )?;
                    }
                    mes(
                        cx,
                        &[format!("A barely visible {} becomes clear again, spinning above the rock.", gem).as_str()],
                    )?;
                    delay(cx, 2).await?;
                    mes(cx, &["And then fades again..."])?;
                    delay(cx, 2).await?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::HALF_BURIED_REMAINS {
                mes(cx, &["It looks as if some poor unfortunate soul died here."])?;
                delay(cx, 3).await?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::HEAVY_METAL_GATE {
                if fastrsc_java::string::equals_ignore_case(&command, "look") {
                    mes(cx, &["This huge metal gate bars the way further..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["There is an intense and unpleasant feeling from this place."])?;
                    delay(cx, 2).await?;
                    player.message(
                        cx,
                        Some("And you can see why, shadowy flying creatures seem to hover in the still dark air."),
                    )?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "push") {
                    mes(cx, &["You push the gates...they're very stiff..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["They won't budge with a normal push."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Do you want to try to force them open with brute strength?"])?;
                    delay(cx, 2).await?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I'm very strong, I'll force them open.", "No, I'm having second thoughts."],
                    )
                    .await?;
                    if menu == 0 {
                        if get_current_level(cx, Some(player), skill::strength(cx)?.id(cx)?)? < 50 {
                            player.message(cx, Some("You need a Strength of at least 50 to affect these gates."))?;
                            return Ok(());
                        }
                        mes(cx, &["You ripple your muscles...preparing too exert yourself..."])?;
                        delay(cx, 2).await?;
                        say(cx, Some(player), None, &["Hup!"]).await?;
                        mes(cx, &["You brace yourself against the doors..."])?;
                        delay(cx, 2).await?;
                        say(cx, Some(player), None, &["Urghhhhh!"]).await?;
                        mes(cx, &["You start to force against the gate.."])?;
                        delay(cx, 2).await?;
                        say(cx, Some(player), None, &["Arghhhhhhh!"]).await?;
                        mes(cx, &["You push and push,"])?;
                        delay(cx, 2).await?;
                        say(cx, Some(player), None, &["Shhhhhhhshshehshsh"]).await?;
                        if formulae::fail_calculation(cx, player, skill::strength(cx)?.id(cx)?, 50)? {
                            mes(cx, &["You just manage to force the gates open slightly, "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["just enough to force yourself through."])?;
                            delay(cx, 2).await?;
                            changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 181)?;
                            if player.get_y(cx)? <= 3717 {
                                player.teleport(cx, 441, 3719)?;
                            } else {
                                player.teleport(cx, 441, 3717)?;
                            }
                        } else {
                            mes(cx, &["but run out of steam before you're able to force the gates open."])?;
                            delay(cx, 2).await?;
                            player.message(
                                cx,
                                Some("The effort of trying to force the gates reduces your strength temporarily"),
                            )?;
                            player.get_skills(cx)?.decrement_level(cx, skill::strength(cx)?.id(cx)?)?;
                        }
                    } else if menu == 1 {
                        player.message(cx, Some("You decide against forcing the gates."))?;
                    }
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS)))? {
                if player.get_carried_items(cx)?.has_catalog_id(cx, Mining::get_axe(cx, player)?, Some(false))? {
                    if get_current_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? < 52 {
                        if player.get_y(cx)? < 3707 {
                            player.message(
                                cx,
                                Some("You need a mining ability of at least 52 to affect these boulders."),
                            )?;
                            return Ok(());
                        } else {
                            mes(cx, &["You could be stuck here for ages until your mining ability returns."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Would you like to try to climb out?"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["It looks rough going, but at least you won't be stuck here for ages."])?;
                            delay(cx, 3).await?;
                            let outmenu: i32 =
                                multi_player_strs(cx, player, &["Yes, I'll climb out.", "No, I'll stay here a while."])
                                    .await?;
                            if outmenu == 0 {
                                while player.get_y(cx)? > 3707 {
                                    player.damage(cx, 2)?;
                                    player.teleport(cx, player.get_x(cx)?, player.get_y(cx)? - 3)?;
                                    delay(cx, 3).await?;
                                }
                                player.damage(cx, 1)?;
                                player.teleport(cx, 442, 3703)?;
                            } else if outmenu == 1 {
                                mes(cx, &["You decide to stay where you are."])?;
                                delay(cx, 3).await?;
                            }
                        }
                    }
                    if formulae::fail_calculation(cx, player, skill::mining(cx)?.id(cx)?, 50)? {
                        mes(cx, &["You take a good swing at the rock with your pick..."])?;
                        delay(cx, 2).await?;
                        changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 1143)?;
                        if (obj.get_id(cx)? == Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS).get(0)?)
                            && (player.get_y(cx)? <= 3704)
                        {
                            player.teleport(cx, 441, 3707)?;
                        } else if (obj.get_id(cx)? == Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS).get(0)?)
                            && (player.get_y(cx)? >= 3707)
                        {
                            player.teleport(cx, 442, 3704)?;
                        } else if (obj.get_id(cx)? == Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS).get(1)?)
                            && (player.get_y(cx)? <= 3708)
                        {
                            player.teleport(cx, 441, 3711)?;
                        } else if (obj.get_id(cx)? == Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS).get(1)?)
                            && (player.get_y(cx)? >= 3711)
                        {
                            player.teleport(cx, 441, 3708)?;
                        } else if (obj.get_id(cx)? == Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS).get(2)?)
                            && (player.get_y(cx)? <= 3712)
                        {
                            player.teleport(cx, 441, 3715)?;
                        } else if (obj.get_id(cx)? == Arr::of(LegendsQuestGameObjects::SMASH_BOULDERS).get(2)?)
                            && (player.get_y(cx)? >= 3715)
                        {
                            player.teleport(cx, 441, 3712)?;
                        }
                        mes(cx, &["...and smash it into smaller pieces."])?;
                        delay(cx, 3).await?;
                        player
                            .message(cx, Some("Another large rock falls down replacing the one that you smashed."))?;
                    } else {
                        player.message(cx, Some("You fail to make a mark on the rocks."))?;
                        player.message(cx, Some("You miss hit the rock and the vibration shakes your bones."))?;
                        player.message(cx, Some("Your mining ability suffers..."))?;
                        player.get_skills(cx)?.decrement_level(cx, skill::mining(cx)?.id(cx)?)?;
                    }
                } else {
                    mes(cx, &["You'll need a pickaxe to smash your way through these boulders."])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CAVE_ANCIENT_WOODEN_DOORS {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    if player.get_y(cx)? >= 3703 {
                        mes(cx, &["You push the doors open and walk through."])?;
                        delay(cx, 2).await?;
                        changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 497)?;
                        player.teleport(cx, 442, 3701)?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("The doors make a satisfying 'CLICK' sound as they close."))?;
                    } else {
                        mes(cx, &["You push on the doors...they're really shut.."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["It looks as if they have a huge lock on it..."])?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("Although ancient, it looks very sophisticated..."))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "pick lock") {
                    if player.get_y(cx)? >= 3703 {
                        mes(cx, &["You see a lever which you pull on to open the door."])?;
                        delay(cx, 2).await?;
                        changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 497)?;
                        player.teleport(cx, 442, 3701)?;
                        mes(cx, &["You walk through the door."])?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("The doors make a satisfying 'CLICK' sound as they close."))?;
                    } else {
                        if get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? < 50 {
                            player.message(cx, Some("You need a thieving level of at least 50 to attempt this."))?;
                            return Ok(());
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LOCKPICK.id(), Some(false))? {
                            mes(cx, &["You attempt to pick the lock.."])?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("It looks very sophisticated ..."))?;
                            say(cx, Some(player), None, &["Hmmm, interesting..."]).await?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("You carefully insert your lockpick into the lock."))?;
                            say(cx, Some(player), None, &["This will be a challenge..."]).await?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("You feel for the pins and levers in the mechanism."))?;
                            say(cx, Some(player), None, &["Easy does it...."]).await?;
                            delay(cx, 2).await?;
                            if Thieving::succeed_pick_lock_thieving(cx, player, 50)? {
                                mes(cx, &["@gre@'CLICK'"])?;
                                delay(cx, 2).await?;
                                say(cx, Some(player), None, &["Easy as pie..."]).await?;
                                delay(cx, 2).await?;
                                mes(cx, &["You tumble the lock mechanism and the door opens easily."])?;
                                delay(cx, 2).await?;
                                player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, 100, true)?;
                                changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 497)?;
                                player.teleport(cx, 441, 3703)?;
                            } else {
                                player.message(cx, Some("...but you don't manage to pick the lock."))?;
                            }
                        } else {
                            mes(cx, &["The mechanism for this lock looks very sophisticated..."])?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("you're unable to affect the lock without the proper tool.."))?;
                        }
                    }
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CRUDE_DESK {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SHAMANS_TOME.id(), None)? {
                    mes(cx, &["You search the desk ..."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("...but find nothing."))?;
                } else {
                    mes(cx, &["You search the desk ..."])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::SHAMANS_TOME.id(), 1)?;
                    player.message(cx, Some("You find a book...it looks like an ancient tome..."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::BOOKCASE {
                mes(cx, &["You search the bookcase..."])?;
                delay(cx, 2).await?;
                mes(cx, &["And find a large gaping hole at the back."])?;
                delay(cx, 2).await?;
                player.message(cx, Some("Would you like to climb through the hole?"))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'll climb through the hole.", "No, I'll stay here."])
                        .await?;
                if menu == 0 {
                    mes(cx, &["You climb through the hole in the wall.."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It's very narrow and you have to contort your body a lot."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["After some time, you  manage to wriggle out of a small cavern..."])?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 444, 3699)?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide to stay where you are."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::TABLE {
                player.message(cx, Some("You start searching the table..."))?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SCRAWLED_NOTES.id(), None)? {
                    player.message(cx, Some("You cannot find anything else in here."))?;
                } else {
                    delay(cx, 2).await?;
                    give(cx, Some(player), ItemId::SCRAWLED_NOTES.id(), 1)?;
                    mes(cx, &["You find a scrap of paper with nonesense written on it."])?;
                    delay(cx, 2).await?;
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::CRUDE_BED)
                && fastrsc_java::string::equals_ignore_case(&command, "search")
            {
                player.message(cx, Some("You search the flea infested rags.."))?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SCATCHED_NOTES.id(), None)? {
                    player.message(cx, Some("You cannot find anything else in here."))?;
                } else {
                    delay(cx, 2).await?;
                    give(cx, Some(player), ItemId::SCATCHED_NOTES.id(), 1)?;
                    mes(cx, &["You find a scrap of paper with spidery writing on it."])?;
                    delay(cx, 2).await?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CRATE_ {
                player.message(cx, Some("You search the crate."))?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SCRIBBLED_NOTES.id(), None)? {
                    player.message(cx, Some("You cannot find anything else in here."))?;
                } else {
                    delay(cx, 2).await?;
                    give(cx, Some(player), ItemId::SCRIBBLED_NOTES.id(), 1)?;
                    mes(cx, &["After some time you find a scrumpled up piece of paper."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("It looks like rubbish..."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CAVE_ENTRANCE_FROM_BOULDERS {
                mes(cx, &["You see a small cave entrance."])?;
                delay(cx, 2).await?;
                mes(cx, &["Would you like to climb into it?"])?;
                delay(cx, 2).await?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'll climb into it.", "No, I'll stay where I am."]).await?;
                if menu == 0 {
                    player.message(cx, Some("You clamber into the small cave..."))?;
                    player.teleport(cx, 452, 3702)?;
                } else if menu == 1 {
                    player.message(
                        cx,
                        Some("You decide against climbing into the small, uncomfortable looking tunnel."),
                    )?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CAVE_ENTRANCE_LEAVE_DUNGEON {
                mes(cx, &["You crawl back out from the cavern..."])?;
                delay(cx, 2).await?;
                player.teleport(cx, 452, 874)?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::SHALLOW_WATER {
                if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8)
                    && (player.get_y(cx)? >= 3723))
                    && (player.get_y(cx)? <= 3740)
                {
                    player.message(cx, Some("A magical looking pool."))?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 5)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    player.message(cx, Some("A disgusting sess pit of filth and stench..."))?;
                    return Ok(());
                }
                mes(cx, &["A bubbling brook with effervescent water..."])?;
                delay_none(cx).await?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::TALL_REEDS {
                mes(cx, &["These tall reeds look nice and long, "])?;
                delay(cx, 2).await?;
                mes(cx, &["with a long tube for a stem."])?;
                delay(cx, 2).await?;
                mes(cx, &["They reach all the way down to the water."])?;
                delay_none(cx).await?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::ROCK {
                if (player.get_cache(cx)?.has_key(cx, Some("legends_cavern"))?
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 2))
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 1 {
                        mes(cx, &["You see nothing significant..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["At first...."])?;
                        delay(cx, 2).await?;
                    }
                    mes(cx, &["You see that there is a small crevice that you may be able to crawl though.?"])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Would you like to try to crawl through, it looks quite an enclosed area."])?;
                    delay(cx, 2).await?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I'll crawl through, I'm very athletic.", "No, I'm pretty scared of enclosed areas."],
                    )
                    .await?;
                    if menu == 0 {
                        if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                            player.message(cx, Some("You need an agility of 50 to even attempt this."))?;
                            return Ok(());
                        }
                        mes(cx, &["You try to crawl through..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["You contort your body to fit the crevice."])?;
                        delay(cx, 2).await?;
                        if formulae::fail_calculation(cx, player, skill::agility(cx)?.id(cx)?, 50)? {
                            mes(cx, &["You adroitely squeeze serpent like into the crevice."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You find a small narrow tunnel that goes for some distance."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["After some time, you find a small cave opening...and walk through."])?;
                            delay(cx, 2).await?;
                            player.teleport(cx, 461, 3700)?;
                            if player.get_cache(cx)?.has_key(cx, Some("legends_cavern"))? {
                                player.get_cache(cx)?.remove(cx, Some("legends_cavern"))?;
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::LEGENDS_QUEST,
                                    2,
                                )?;
                            }
                        } else {
                            mes(cx, &["You get cramped into a tiny space and start to suffocate."])?;
                            delay(cx, 5).await?;
                            mes(cx, &["You wriggle and wriggle but you cannot get out.."])?;
                            delay(cx, 5).await?;
                            mes(cx, &["Eventually you manage to break free."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["But you scrape yourself very badly as your force your way out."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["And you're totally exhausted from the experience."])?;
                            delay(cx, 2).await?;
                            player.damage(cx, 5)?;
                        }
                    } else if menu == 1 {
                        mes(cx, &["You decide against forcing yourself into the tiny crevice.."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["And realise that you have much better things to do.."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Like visit Inn's and mine ore..."])?;
                        delay(cx, 2).await?;
                    }
                } else {
                    player.message(cx, Some("You see nothing significant."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::TOTEM_POLE {
                // BLACK
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 10)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 16, 1170)?;
                    mes(cx, &["This totem pole is truly awe inspiring."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It depicts powerful Karamja jungle animals."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It is very well carved and brings a sense of power "])?;
                    delay(cx, 2).await?;
                    mes(cx, &["and spiritual fullfilment to anyone who looks at it."])?;
                    delay(cx, 2).await?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 9 {
                    self.replace_totem_pole(cx, player, obj, false).await?;
                    return Ok(());
                }
                mes(cx, &["This totem pole looks very corrupted,"])?;
                delay(cx, 2).await?;
                mes(cx, &["there is a darkness about it that seems quite unnatural."])?;
                delay(cx, 2).await?;
                mes(cx, &["You don't like to look at it for too long."])?;
                delay(cx, 2).await?;
            } else if obj.get_id(cx)? == (LegendsQuestGameObjects::TOTEM_POLE + 1) {
                // RED
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 10)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    mes(cx, &["This totem pole is truly awe inspiring."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It depicts powerful Karamja jungle animals."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It is very well carved and brings a sense of power "])?;
                    delay(cx, 2).await?;
                    mes(cx, &["and spiritual fullfilment to anyone who looks at it."])?;
                    delay(cx, 2).await?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 9 {
                    self.replace_totem_pole(cx, player, obj, false).await?;
                    return Ok(());
                }
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        LegendsQuestGameObjects::TOTEM_POLE,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                mes(cx, &["This totem pole looks very corrupted,"])?;
                delay(cx, 2).await?;
                mes(cx, &["there is a darkness about it that seems quite unnatural."])?;
                delay(cx, 2).await?;
                mes(cx, &["You don't like to look at it for too long."])?;
                delay(cx, 2).await?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::GRAND_VIZIERS_DESK {
                player.message(cx, Some("You rap loudly on the desk."))?;
                let radimus: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SIR_RADIMUS_ERKLE_HOUSE.id(), 6)?;
                if radimus.is_some() {
                    nn(&radimus)?.teleport(cx, 517, 545)?;
                    npc_walk_from_player(cx, player, radimus)?;
                    nn(&radimus)?.initialize_talk_script(cx, player)?;
                } else {
                    player.message(cx, Some("Sir Radimus Erkle is currently busy at the moment."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::LEGENDS_CUPBOARD {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 1)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MACHETTE.id(), Some(false))? {
                        player.message(cx, Some("The cupboard is empty."))?;
                    } else {
                        mes(cx, &["You open the cupboard and find a machette."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["You take it out and add it to your inventory."])?;
                        delay(cx, 2).await?;
                        give(cx, Some(player), ItemId::MACHETTE.id(), 1)?;
                    }
                } else {
                    player.message(cx, Some("@gre@Sir Radimus Erkle: You're not authorised to open that cupboard."))?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CRAFTED_TOTEM_POLE {
                if nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str() {
                    mes(cx, &["This totem pole looks very heavy..."])?;
                    delay(cx, 2).await?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            LegendsQuestGameObjects::FERTILE_EARTH,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    give(cx, Some(player), ItemId::TOTEM_POLE.id(), 1)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("crafted_totem_pole"))? {
                        player.get_cache(cx)?.store(cx, Some("crafted_totem_pole"), true)?;
                    }
                    player.message(cx, Some("Carrying this totem pole saps your strength..."))?;
                    player.get_skills(cx)?.set_level(
                        cx,
                        skill::strength(cx)?.id(cx)?,
                        ((player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? as f64) * 0.9) as i32,
                    )?;
                } else {
                    player.message(cx, Some("This is not your totem pole to carry."))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for LegendsQuestGameObjects {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        let ground_item_id: i32 = i.get_id(cx)?;
        let ground_item_x: i32 = i.get_x(cx)?;
        let ground_item_y: i32 = i.get_y(cx)?;
        return Ok(((((((((ground_item_id == ItemId::OPAL.id()) && (ground_item_x == 471))
            && (ground_item_y == 3722))
            || (((ground_item_id == ItemId::EMERALD.id()) && (ground_item_x == 474)) && (ground_item_y == 3730)))
            || (((ground_item_id == ItemId::RUBY.id()) && (ground_item_x == 471)) && (ground_item_y == 3734)))
            || (((ground_item_id == ItemId::DIAMOND.id()) && (ground_item_x == 466)) && (ground_item_y == 3739)))
            || (((ground_item_id == ItemId::SAPPHIRE.id()) && (ground_item_x == 460)) && (ground_item_y == 3737)))
            || (((ground_item_id == ItemId::RED_TOPAZ.id()) && (ground_item_x == 464)) && (ground_item_y == 3730)))
            || (((ground_item_id == ItemId::JADE.id()) && (ground_item_x == 469)) && (ground_item_y == 3728)));
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let gem_array: Arr<i32> = arr![
                ItemId::OPAL.id(),
                ItemId::EMERALD.id(),
                ItemId::RUBY.id(),
                ItemId::DIAMOND.id(),
                ItemId::SAPPHIRE.id(),
                ItemId::RED_TOPAZ.id(),
                ItemId::JADE.id(),
            ];
            let mut attach_mode: i32 = 0;
            let this_gem_id: i32 = i.get_id(cx)?;
            for gem_id in gem_array.to_vec() {
                attach_mode += 1;
                if this_gem_id == gem_id {
                    break;
                }
            }
            //Player should only be able to take the gem when they first attach it. Unknown if there was a response in other circumstances... for now, nothing.
            if player.get_cache(cx)?.has_key(cx, Some(&format!("legends_attach_{}", attach_mode)))?
                && (player.get_cache(cx)?.get_int(cx, &format!("legends_attach_{}", attach_mode))? == 1)
            {
                //Per replay: /Logg/Tylerbeg/07-27-2018 00.48.17 almost got booking of binding
                mes(cx, &[format!("You take the {}.", nn(&i.get_def(cx)?)?.get_name(cx)?).as_str()])?;
                player.get_world(cx)?.unregister_item(cx, Some(i))?;
                give(cx, Some(player), this_gem_id, 1)?;
                player.get_cache(cx)?.remove(cx, Some(&format!("legends_attach_{}", attach_mode)))?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for LegendsQuestGameObjects {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((((((((((((item.get_catalog_id(cx)? == ItemId::MACHETTE.id())
            && (obj.get_id(cx)? == LegendsQuestGameObjects::TALL_REEDS))
            || ((item.get_catalog_id(cx)? == ItemId::CUT_REED_PLANT.id())
                && (obj.get_id(cx)? == LegendsQuestGameObjects::SHALLOW_WATER)))
            || ((item.get_catalog_id(cx)? == ItemId::BLESSED_GOLDEN_BOWL.id())
                && (obj.get_id(cx)? == LegendsQuestGameObjects::SHALLOW_WATER)))
            || (obj.get_id(cx)? == LegendsQuestGameObjects::CARVED_ROCK))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::WOODEN_BEAM)
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())))
            || (obj.get_id(cx)? == LegendsQuestGameObjects::ANCIENT_LAVA_FURNACE))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::RED_EYE_ROCK)
                && (item.get_catalog_id(cx)? == ItemId::A_RED_CRYSTAL.id())))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::CAVERNOUS_OPENING)
                && (item.get_catalog_id(cx)? == ItemId::A_GLOWING_RED_CRYSTAL.id())))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::FERTILE_EARTH)
                && (item.get_catalog_id(cx)? == ItemId::YOMMI_TREE_SEED.id())))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::FERTILE_EARTH)
                && (item.get_catalog_id(cx)? == ItemId::GERMINATED_YOMMI_TREE_SEED.id())))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::YOMMI_TREE)
                && (item.get_catalog_id(cx)? == ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())))
            || (in_array_object_objects(
                cx,
                Obj::from(obj.get_id(cx)?),
                &[
                    Obj::from(LegendsQuestGameObjects::DEAD_YOMMI_TREE),
                    Obj::from(LegendsQuestGameObjects::ROTTEN_YOMMI_TREE),
                    Obj::from(LegendsQuestGameObjects::GROWN_YOMMI_TREE),
                    Obj::from(LegendsQuestGameObjects::CHOPPED_YOMMI_TREE),
                    Obj::from(LegendsQuestGameObjects::TRIMMED_YOMMI_TREE),
                ],
            )? && (item.get_catalog_id(cx)? == ItemId::RUNE_AXE.id())))
            || ((obj.get_id(cx)? == LegendsQuestGameObjects::TOTEM_POLE)
                && (item.get_catalog_id(cx)? == ItemId::TOTEM_POLE.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == LegendsQuestGameObjects::TOTEM_POLE)
                && (item.get_catalog_id(cx)? == ItemId::TOTEM_POLE.id())
            {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 10)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    mes(cx, &["You have already replaced the evil totem pole with your own."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You feel a great sense of accomplishment"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 9 {
                    self.replace_totem_pole(cx, player, obj, true).await?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8 {
                    if player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))?
                        && (!player.get_cache(cx)?.has_key(cx, Some("viyeldi_companions"))?)
                    {
                        player.get_cache(cx)?.set(cx, "viyeldi_companions", 1)?;
                    }
                    mes(cx, &["You attempt to replace the evil totem pole."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["A black cloud emanates from the evil totem pole."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("It slowly forms into the dread demon Nezikchened..."))?;
                    LegendsQuestNezikchened::demon_fight(cx, player).await?;
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::TRIMMED_YOMMI_TREE)
                && (item.get_catalog_id(cx)? == ItemId::RUNE_AXE.id())
            {
                if nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str() {
                    let object_x: i32 = obj.get_x(cx)?;
                    let object_y: i32 = obj.get_y(cx)?;
                    mes(cx, &["You craft a totem pole out of the Yommi tree."])?;
                    delay(cx, 2).await?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new_world_point_i32_i32_i32_str(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            LegendsQuestGameObjects::CRAFTED_TOTEM_POLE,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                            Some(&player.get_username(cx)?),
                        )?),
                    )?;
                    obj.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                obj.get_world(cx)?,
                                None,
                                nn(&config(cx)?)?.scaled_game_ms(cx, 60000)? as i32,
                                "Legends Quest Craft Totem Pole",
                                Rc::new(LegendsQuestGameObjectsAnon1 {
                                    outer: self.rc(),
                                    object_x: object_x.clone(),
                                    object_y: object_y.clone(),
                                    player: player.clone(),
                                    obj: obj.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?;
                } else {
                    player.message(cx, Some("This is not your Yommi Tree."))?;
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::CHOPPED_YOMMI_TREE)
                && (item.get_catalog_id(cx)? == ItemId::RUNE_AXE.id())
            {
                if nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str() {
                    let object_x: i32 = obj.get_x(cx)?;
                    let object_y: i32 = obj.get_y(cx)?;
                    mes(cx, &["You professionally wield your Rune Axe..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["As you trim the branches from the Yommi tree."])?;
                    delay(cx, 2).await?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new_world_point_i32_i32_i32_str(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            LegendsQuestGameObjects::TRIMMED_YOMMI_TREE,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                            Some(&player.get_username(cx)?),
                        )?),
                    )?;
                    obj.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                obj.get_world(cx)?,
                                None,
                                nn(&config(cx)?)?.scaled_game_ms(cx, 60000)? as i32,
                                "Legend Quest Trim Yommi Tree",
                                Rc::new(LegendsQuestGameObjectsAnon2 {
                                    outer: self.rc(),
                                    object_x: object_x.clone(),
                                    object_y: object_y.clone(),
                                    player: player.clone(),
                                    obj: obj.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?;
                } else {
                    player.message(cx, Some("This is not your Yommi Tree."))?;
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::GROWN_YOMMI_TREE)
                && (item.get_catalog_id(cx)? == ItemId::RUNE_AXE.id())
            {
                if nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str() {
                    let object_x: i32 = obj.get_x(cx)?;
                    let object_y: i32 = obj.get_y(cx)?;
                    mes(cx, &["You wield the Rune Axe and prepare to chop the Yommi tree."])?;
                    delay(cx, 2).await?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new_world_point_i32_i32_i32_str(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            LegendsQuestGameObjects::CHOPPED_YOMMI_TREE,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                            Some(&player.get_username(cx)?),
                        )?),
                    )?;
                    obj.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                obj.get_world(cx)?,
                                None,
                                nn(&config(cx)?)?.scaled_game_ms(cx, 60000)? as i32,
                                "Legend Quest Chop Yommi Tree",
                                Rc::new(LegendsQuestGameObjectsAnon3 {
                                    outer: self.rc(),
                                    object_x: object_x.clone(),
                                    object_y: object_y.clone(),
                                    player: player.clone(),
                                    obj: obj.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?;
                    mes(cx, &["You chop the Yommi tree down."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Perhaps you should trim those branches ?"])?;
                    delay(cx, 2).await?;
                } else {
                    player.message(cx, Some("This is not your Yommi Tree."))?;
                }
            } else if ((obj.get_id(cx)? == LegendsQuestGameObjects::DEAD_YOMMI_TREE)
                || (obj.get_id(cx)? == LegendsQuestGameObjects::ROTTEN_YOMMI_TREE))
                && (item.get_catalog_id(cx)? == ItemId::RUNE_AXE.id())
            {
                mes(cx, &["You chop the dead Yommi Tree down."])?;
                delay_none(cx).await?;
                mes(cx, &["You gain some logs.."])?;
                delay(cx, 2).await?;
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        LegendsQuestGameObjects::FERTILE_EARTH,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                give(cx, Some(player), ItemId::LOGS.id(), 1)?;
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::YOMMI_TREE)
                && (item.get_catalog_id(cx)? == ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())
            {
                let object_x: i32 = obj.get_x(cx)?;
                let object_y: i32 = obj.get_y(cx)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                display_teleport_bubble(cx, player, obj.get_x(cx)?, obj.get_y(cx)?, true)?;
                mes(cx, &["You water the Yommi tree from the golden bowl..."])?;
                delay(cx, 2).await?;
                mes(cx, &["It grows at a remarkable rate."])?;
                delay(cx, 2).await?;
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new_world_point_i32_i32_i32_str(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        LegendsQuestGameObjects::GROWN_YOMMI_TREE,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                        Some(&player.get_username(cx)?),
                    )?),
                )?;
                obj.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        SingleEvent::new_with(
                            cx,
                            obj.get_world(cx)?,
                            None,
                            nn(&config(cx)?)?.scaled_game_ms(cx, 15000)? as i32,
                            "Legend Quest Water Yommi Tree",
                            Rc::new(LegendsQuestGameObjectsAnon4 {
                                outer: self.rc(),
                                object_x: object_x.clone(),
                                object_y: object_y.clone(),
                                player: player.clone(),
                                obj: obj.clone(),
                            }),
                        )?
                        .into(),
                    ),
                )?;
                mes(cx, &["Soon the tree stops growing..."])?;
                delay(cx, 2).await?;
                mes(cx, &["It looks tall enough now to make a good totem pole."])?;
                delay(cx, 2).await?;
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::FERTILE_EARTH)
                && (item.get_catalog_id(cx)? == ItemId::YOMMI_TREE_SEED.id())
            {
                player.message(cx, Some("These seeds need to be germinated in pure water before they"))?;
                player.message(cx, Some("can be planted in the fertile soil."))?;
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::FERTILE_EARTH)
                && (item.get_catalog_id(cx)? == ItemId::GERMINATED_YOMMI_TREE_SEED.id())
            {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? != 8)
                    || (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
                        Some(false),
                    )?)
                {
                    player.message(cx, Some("You'll need some sacred water to feed "))?;
                    player.message(cx, Some("the tree when it starts growing."))?;
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RUNE_AXE.id(), Some(false))? {
                    player.message(cx, Some("You'll need a very tough, very sharp axe to"))?;
                    player.message(cx, Some("fell the tree once it is grown."))?;
                    return Ok(());
                }
                if get_current_level(cx, Some(player), skill::woodcutting(cx)?.id(cx)?)? < 50 {
                    player.message(cx, Some("You need an woodcut level of 50 to"))?;
                    player.message(cx, Some("fell the tree once it is grown."))?;
                    return Ok(());
                }
                if get_current_level(cx, Some(player), skill::herblaw(cx)?.id(cx)?)? < 45 {
                    player.message(cx, Some("You need a herblaw skill of at least 45 to complete this task."))?;
                    return Ok(());
                }
                // 1112, 1107
                // 1172
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::GERMINATED_YOMMI_TREE_SEED.id())?))?;
                if data_conversions::random(cx, 0, 1)? != 1 {
                    let object_x: i32 = obj.get_x(cx)?;
                    let object_y: i32 = obj.get_y(cx)?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            LegendsQuestGameObjects::BABY_YOMMI_TREE,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    mes(cx, &["You bury the Germinated Yommi tree seed in the fertile earth..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You start to see something growing."])?;
                    delay(cx, 2).await?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            LegendsQuestGameObjects::YOMMI_TREE,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    obj.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            SingleEvent::new_with(
                                cx,
                                obj.get_world(cx)?,
                                None,
                                nn(&config(cx)?)?.scaled_game_ms(cx, 15000)? as i32,
                                "Legends Quest Grow Yommi Tree",
                                Rc::new(LegendsQuestGameObjectsAnon5 {
                                    outer: self.rc(),
                                    object_x: object_x.clone(),
                                    object_y: object_y.clone(),
                                    player: player.clone(),
                                    obj: obj.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?;
                    player.message(cx, Some("The plant grows at a remarkable rate."))?;
                    player.message(cx, Some("It looks as if the tree needs to be watered..."))?;
                } else {
                    player.message(cx, Some("You planted the seed incorrectly, it withers and dies."))?;
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::CAVERNOUS_OPENING)
                && (item.get_catalog_id(cx)? == ItemId::A_GLOWING_RED_CRYSTAL.id())
            {
                mes(cx, &["You carefully place the glowing heart shaped crystal into "])?;
                delay(cx, 2).await?;
                mes(cx, &["the depression, it slots in perfectly and glows even brighter."])?;
                delay(cx, 2).await?;
                mes(cx, &["You hear a snapping sound coming from in front of the cave."])?;
                delay(cx, 2).await?;
                // The crystal may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))? {
                    player.get_cache(cx)?.store(cx, Some("cavernous_opening"), true)?;
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::RED_EYE_ROCK)
                && (item.get_catalog_id(cx)? == ItemId::A_RED_CRYSTAL.id())
            {
                mes(cx, &["You carefully place the Dragon Crystal on the rock."])?;
                delay(cx, 2).await?;
                mes(cx, &["The rocks seem to vibrate and hum and the crystal starts to glow."])?;
                delay(cx, 2).await?;
                player.message(cx, Some("The vibration in the area diminishes, but the crystal continues to glow."))?;
                // The crystal may be gone by the end of the placing, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::A_RED_CRYSTAL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::A_GLOWING_RED_CRYSTAL.id())?))?;
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::ANCIENT_LAVA_FURNACE {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::A_CHUNK_OF_CRYSTAL | ItemId::A_LUMP_OF_CRYSTAL | ItemId::A_HUNK_OF_CRYSTAL => {
                        if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 50 {
                            //message possibly non kosher
                            player.message(
                                cx,
                                Some("You need a crafting ability of at least 50 to perform this task."),
                            )?;
                            return Ok(());
                        }
                        if !player.get_cache(cx)?.has_key(
                            cx,
                            Some(
                                &fastrsc_java::string::to_lower_case(
                                    &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                )
                                .replace(" ", "_"),
                            ),
                        )? {
                            player.get_cache(cx)?.store(
                                cx,
                                Some(
                                    &fastrsc_java::string::to_lower_case(
                                        &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                    )
                                    .replace(" ", "_"),
                                ),
                                true,
                            )?;
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                            mes(cx, &["You carefully place the piece of crystal into "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["a specially shaped compartment in the furnace."])?;
                            delay(cx, 2).await?;
                        }
                        if (player.get_cache(cx)?.has_key(cx, Some("a_chunk_of_crystal"))?
                            && player.get_cache(cx)?.has_key(cx, Some("a_lump_of_crystal"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("a_hunk_of_crystal"))?
                        {
                            mes(cx, &["You place the final segment of the crystal together into the "])?;
                            delay(cx, 2).await?;
                            mes(cx, &["strangely shaped compartment, all the pieces seem to fit..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["You use your crafting skill to control the furnace."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["The heat in the furnace slowly rises and soon fuses the parts together..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["As soon as the item cools, you pick it up..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["As the crystal touches your hands a voice inside of your head says.."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["@gre@Voice in head: Bring life to the dragons eye."])?;
                            delay(cx, 2).await?;
                            player.get_cache(cx)?.remove(cx, Some("a_chunk_of_crystal"))?;
                            player.get_cache(cx)?.remove(cx, Some("a_lump_of_crystal"))?;
                            player.get_cache(cx)?.remove(cx, Some("a_hunk_of_crystal"))?;
                            give(cx, Some(player), ItemId::A_RED_CRYSTAL.id(), 1)?;
                        } else {
                            mes(cx, &["The compartment in the furnace isn't full yet."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["It looks like you need more pieces of crystal."])?;
                            delay_none(cx).await?;
                        }
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if (obj.get_id(cx)? == LegendsQuestGameObjects::WOODEN_BEAM)
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())
            {
                player.message(cx, Some("You throw one end of the rope around the beam."))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                changeloc(
                    cx,
                    Some(obj),
                    nn(&config(cx)?)?.game_tick(cx)? * 8,
                    LegendsQuestGameObjects::WOODEN_BEAM + 1,
                )?;
                if !player.get_cache(cx)?.has_key(cx, Some("legends_wooden_beam"))? {
                    player.get_cache(cx)?.store(cx, Some("legends_wooden_beam"), true)?;
                }
            } else if obj.get_id(cx)? == LegendsQuestGameObjects::CARVED_ROCK {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::SAPPHIRE
                    | ItemId::EMERALD
                    | ItemId::RUBY
                    | ItemId::DIAMOND
                    | ItemId::OPAL
                    | ItemId::JADE
                    | ItemId::RED_TOPAZ => {
                        let mut attachment_mode: i32 = -1;
                        let mut already_attached: bool = false;
                        if ((item.get_catalog_id(cx)? == ItemId::OPAL.id()) && (obj.get_x(cx)? == 471))
                            && (obj.get_y(cx)? == 3722)
                        {
                            // OPAL ROCK
                            attachment_mode = 1;
                        } else if ((item.get_catalog_id(cx)? == ItemId::EMERALD.id()) && (obj.get_x(cx)? == 474))
                            && (obj.get_y(cx)? == 3730)
                        {
                            // EMERALD ROCK
                            attachment_mode = 2;
                        } else if ((item.get_catalog_id(cx)? == ItemId::RUBY.id()) && (obj.get_x(cx)? == 471))
                            && (obj.get_y(cx)? == 3734)
                        {
                            // RUBY ROCK
                            attachment_mode = 3;
                        } else if ((item.get_catalog_id(cx)? == ItemId::DIAMOND.id()) && (obj.get_x(cx)? == 466))
                            && (obj.get_y(cx)? == 3739)
                        {
                            // DIAMOND ROCK
                            attachment_mode = 4;
                        } else if ((item.get_catalog_id(cx)? == ItemId::SAPPHIRE.id()) && (obj.get_x(cx)? == 460))
                            && (obj.get_y(cx)? == 3737)
                        {
                            // SAPPHIRE ROCK
                            attachment_mode = 5;
                        } else if ((item.get_catalog_id(cx)? == ItemId::RED_TOPAZ.id()) && (obj.get_x(cx)? == 464))
                            && (obj.get_y(cx)? == 3730)
                        {
                            // RED TOPAZ ROCK
                            attachment_mode = 6;
                        } else if ((item.get_catalog_id(cx)? == ItemId::JADE.id()) && (obj.get_x(cx)? == 469))
                            && (obj.get_y(cx)? == 3728)
                        {
                            // JADE ROCK
                            attachment_mode = 7;
                        }
                        let prev_attach_mode: i32 = attachment_mode; //Not sure why this is set to -1 again?
                        if player.get_cache(cx)?.has_key(cx, Some(&format!("legends_attach_{}", attachment_mode)))? {
                            already_attached = true;
                            attachment_mode = -1;
                        }
                        if already_attached {
                            //Set this to 2 so the gem cannot be retrieved at this point.
                            player.get_cache(cx)?.set(cx, &format!("legends_attach_{}", prev_attach_mode), 2)?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "You have already placed an {} above this rock.",
                                    nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )),
                            )?;
                            create_ground_item_delayed_remove(
                                cx,
                                GroundItem::new(
                                    cx,
                                    player.get_world(cx)?,
                                    item.get_catalog_id(cx)?,
                                    obj.get_x(cx)?,
                                    obj.get_y(cx)?,
                                    1,
                                    Some(player),
                                )?,
                                nn(&config(cx)?)?.game_tick(cx)? * 8,
                            )?;
                            mes(
                                cx,
                                &[format!(
                                    "A barely visible {} becomes clear again, spinning above the rock.",
                                    nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )
                                .as_str()],
                            )?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("And then fades again..."))?;
                        } else {
                            if (attachment_mode != (-1))
                                && (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::BOOKING_OF_BINDING.id(),
                                    None,
                                )?)
                            {
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                                player.message(cx, Some("You carefully move the gem closer to the rock."))?;
                                player.message(
                                    cx,
                                    Some(&format!(
                                        "The {} glows and starts spinning as it hovers above the rock.",
                                        nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                    )),
                                )?;
                                create_ground_item_delayed_remove(
                                    cx,
                                    GroundItem::new(
                                        cx,
                                        player.get_world(cx)?,
                                        item.get_catalog_id(cx)?,
                                        obj.get_x(cx)?,
                                        obj.get_y(cx)?,
                                        1,
                                        Some(player),
                                    )?,
                                    nn(&config(cx)?)?.game_tick(cx)? * 8,
                                )?;
                                if !player
                                    .get_cache(cx)?
                                    .has_key(cx, Some(&format!("legends_attach_{}", attachment_mode)))?
                                {
                                    player.get_cache(cx)?.set(cx, &format!("legends_attach_{}", attachment_mode), 1)?;
                                }
                                if (((((player.get_cache(cx)?.has_key(cx, Some("legends_attach_1"))?
                                    && player.get_cache(cx)?.has_key(cx, Some("legends_attach_2"))?)
                                    && player.get_cache(cx)?.has_key(cx, Some("legends_attach_3"))?)
                                    && player.get_cache(cx)?.has_key(cx, Some("legends_attach_4"))?)
                                    && player.get_cache(cx)?.has_key(cx, Some("legends_attach_5"))?)
                                    && player.get_cache(cx)?.has_key(cx, Some("legends_attach_6"))?)
                                    && player.get_cache(cx)?.has_key(cx, Some("legends_attach_7"))?
                                {
                                    mes(cx, &["Suddenly all the crystals begin to glow very brightly."])?;
                                    delay(cx, 2).await?;
                                    mes(cx, &["The room is lit up with the bright light..."])?;
                                    delay(cx, 2).await?;
                                    mes(cx, &["Soon, the light from all the crystals converges into a point."])?;
                                    delay(cx, 2).await?;
                                    mes(cx, &["And you see a strange book appear where the light is focused."])?;
                                    delay(cx, 2).await?;
                                    mes(cx, &["You pick the book up and place it in your inventory."])?;
                                    delay(cx, 2).await?;
                                    mes(cx, &["All the crystals disapear...and the light fades..."])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::BOOKING_OF_BINDING.id(), 1)?;
                                    for i in 0..8 {
                                        if player.get_cache(cx)?.has_key(cx, Some(&format!("legends_attach_{}", i)))? {
                                            player.get_cache(cx)?.remove(cx, Some(&format!("legends_attach_{}", i)))?;
                                        }
                                    }
                                }
                            } else {
                                player.message(cx, Some("You carefully move the gem closer to the rock."))?;
                                player.message(cx, Some("but nothing happens..."))?;
                            }
                        }
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if (item.get_catalog_id(cx)? == ItemId::MACHETTE.id())
                && (obj.get_id(cx)? == LegendsQuestGameObjects::TALL_REEDS)
            {
                give(cx, Some(player), ItemId::CUT_REED_PLANT.id(), 1)?;
                mes(cx, &["You use your machette to cut down a tall reed."])?;
                delay(cx, 2).await?;
                mes(cx, &["You cut it into a length of pipe."])?;
                delay(cx, 2).await?;
            } else if item.get_catalog_id(cx)? == ItemId::BLESSED_GOLDEN_BOWL.id() {
                if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 8)
                    && (player.get_y(cx)? >= 3723))
                    && (player.get_y(cx)? <= 3740)
                {
                    player.message(cx, Some("You fill the bowl up with water.."))?;
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                    return Ok(());
                }
                mes(cx, &["The water is awkward to get to..."])?;
                delay(cx, 2).await?;
                mes(cx, &["The gap to the water is too narrow."])?;
                delay(cx, 2).await?;
            } else if (item.get_catalog_id(cx)? == ItemId::CUT_REED_PLANT.id())
                && (obj.get_id(cx)? == LegendsQuestGameObjects::SHALLOW_WATER)
            {
                if at_quest_stages(cx, player, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, &[5, 6, 7])?
                {
                    mes(cx, &["It looks as if this pool has dried up..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["A thick black sludge has replaced the sparkling pure water..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["There is a disgusting stench of death that emanates from this area..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Maybe Gujuo knows what's happened..."])?;
                    delay(cx, 2).await?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 5 {
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 6)?;
                    }
                    return Ok(());
                }
                if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 9)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                        == (-1)))
                    && (!nn(&config(cx)?)?.loose_shallow_water_check(cx)?)
                {
                    mes(cx, &["You use the cut reed plant to syphon some water from the pool."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You take a refreshing drink from the pool."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["The cut reed is soaked through with water and is now all soggy."])?;
                    delay(cx, 2).await?;
                    return Ok(());
                }
                let mut empty_id: i32 = -1;
                let mut refilled_id: i32 = -1;
                {
                    let mut i: i32 = 0;
                    while i < self.refillable.get().len() {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            self.refillable.get().get(i)?,
                            Some(false),
                        )? {
                            empty_id = self.refillable.get().get(i)?;
                            refilled_id = self.refilled.get().get(i)?;
                            break;
                        }
                        i += 1;
                    }
                }
                if empty_id != ItemId::NOTHING.id() {
                    mes(cx, &["You use the cut reed plant to syphon some water from the pool."])?;
                    delay(cx, 2).await?;
                    if empty_id == ItemId::GOLDEN_BOWL.id() {
                        mes(cx, &["into your gold bowl."])?;
                        delay(cx, 2).await?;
                        // The bowl or the reed may be gone by the end of the syphon, a deliberate deviation (design §2, U179).
                        if (!ifheld(cx, player, ItemId::GOLDEN_BOWL.id(), 1)?)
                            || (!ifheld(cx, player, ItemId::CUT_REED_PLANT.id(), 1)?)
                        {
                            return Ok(());
                        }
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GOLDEN_BOWL.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                        mes(cx, &["The water doesn't seem to sparkle as much as it did in the pool."])?;
                        delay(cx, 2).await?;
                    } else if empty_id == ItemId::BLESSED_GOLDEN_BOWL.id() {
                        mes(cx, &["into your blessed gold bowl."])?;
                        delay(cx, 2).await?;
                        // The bowl or the reed may be gone by the end of the syphon, a deliberate deviation (design §2, U179).
                        if (!ifheld(cx, player, ItemId::BLESSED_GOLDEN_BOWL.id(), 1)?)
                            || (!ifheld(cx, player, ItemId::CUT_REED_PLANT.id(), 1)?)
                        {
                            return Ok(());
                        }
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                        mes(cx, &["The water seems to bubble and sparkle as if alive."])?;
                        delay(cx, 2).await?;
                    } else {
                        mes(
                            cx,
                            &[format!(
                                "You put some water in the {}.",
                                fastrsc_java::string::to_lower_case(
                                    &nn(&player
                                        .get_world(cx)?
                                        .get_server(cx)?
                                        .get_entity_handler(cx)?
                                        .get_item_def(cx, empty_id)?)?
                                    .get_name(cx)?
                                )
                            )
                            .as_str()],
                        )?;
                        delay(cx, 2).await?;
                        // The container or the reed may be gone by the end of the syphon, a deliberate deviation (design §2, U179).
                        if (!ifheld(cx, player, empty_id, 1)?) || (!ifheld(cx, player, ItemId::CUT_REED_PLANT.id(), 1)?)
                        {
                            return Ok(());
                        }
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, empty_id)?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, refilled_id)?))?;
                    }
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CUT_REED_PLANT.id())?))?;
                    mes(cx, &["The cut reed is soaked through with water and is now all soggy."])?;
                    delay_none(cx).await?;
                } else {
                    mes(cx, &["You start to syphon some water up the tube..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["But you have nothing to put the water in."])?;
                    delay_none(cx).await?;
                }
            }
            Ok(())
        })
    }
}
pub struct LegendsQuestGameObjectsAnon1 {
    outer: Rc<LegendsQuestGameObjects>,
    object_x: i32,
    object_y: i32,
    player: Player,
    obj: GameObject,
}
impl SingleEventHooks for LegendsQuestGameObjectsAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let what_object: Option<GameObject> = nn(&self.player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, self.object_x, self.object_y)?))?
            .get_game_object(cx, point::location(cx, self.object_x, self.object_y)?, self.player.into())?;
        if what_object.is_some() && (nn(&what_object)?.get_id(cx)? == LegendsQuestGameObjects::CRAFTED_TOTEM_POLE) {
            self.obj.get_world(cx)?.register_game_object(
                cx,
                Some(GameObject::new(
                    cx,
                    self.obj.get_world(cx)?,
                    self.obj.get_location(cx)?,
                    LegendsQuestGameObjects::FERTILE_EARTH,
                    self.obj.get_direction(cx)?,
                    self.obj.get_type(cx)?,
                )?),
            )?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects$1"
    }
}
pub struct LegendsQuestGameObjectsAnon2 {
    outer: Rc<LegendsQuestGameObjects>,
    object_x: i32,
    object_y: i32,
    player: Player,
    obj: GameObject,
}
impl SingleEventHooks for LegendsQuestGameObjectsAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let what_object: Option<GameObject> = nn(&self.player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, self.object_x, self.object_y)?))?
            .get_game_object(cx, point::location(cx, self.object_x, self.object_y)?, self.player.into())?;
        if what_object.is_some() && (nn(&what_object)?.get_id(cx)? == LegendsQuestGameObjects::TRIMMED_YOMMI_TREE) {
            self.obj.get_world(cx)?.register_game_object(
                cx,
                Some(GameObject::new(
                    cx,
                    self.obj.get_world(cx)?,
                    self.obj.get_location(cx)?,
                    LegendsQuestGameObjects::FERTILE_EARTH,
                    self.obj.get_direction(cx)?,
                    self.obj.get_type(cx)?,
                )?),
            )?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects$2"
    }
}
pub struct LegendsQuestGameObjectsAnon3 {
    outer: Rc<LegendsQuestGameObjects>,
    object_x: i32,
    object_y: i32,
    player: Player,
    obj: GameObject,
}
impl SingleEventHooks for LegendsQuestGameObjectsAnon3 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let what_object: Option<GameObject> = nn(&self.player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, self.object_x, self.object_y)?))?
            .get_game_object(cx, point::location(cx, self.object_x, self.object_y)?, self.player.into())?;
        if what_object.is_some() && (nn(&what_object)?.get_id(cx)? == LegendsQuestGameObjects::CHOPPED_YOMMI_TREE) {
            self.obj.get_world(cx)?.register_game_object(
                cx,
                Some(GameObject::new(
                    cx,
                    self.obj.get_world(cx)?,
                    self.obj.get_location(cx)?,
                    LegendsQuestGameObjects::FERTILE_EARTH,
                    self.obj.get_direction(cx)?,
                    self.obj.get_type(cx)?,
                )?),
            )?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects$3"
    }
}
pub struct LegendsQuestGameObjectsAnon4 {
    outer: Rc<LegendsQuestGameObjects>,
    object_x: i32,
    object_y: i32,
    player: Player,
    obj: GameObject,
}
impl SingleEventHooks for LegendsQuestGameObjectsAnon4 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let what_object: Option<GameObject> = nn(&self.player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, self.object_x, self.object_y)?))?
            .get_game_object(cx, point::location(cx, self.object_x, self.object_y)?, self.player.into())?;
        if what_object.is_some() && (nn(&what_object)?.get_id(cx)? == LegendsQuestGameObjects::GROWN_YOMMI_TREE) {
            self.obj.get_world(cx)?.register_game_object(
                cx,
                Some(GameObject::new(
                    cx,
                    self.obj.get_world(cx)?,
                    self.obj.get_location(cx)?,
                    LegendsQuestGameObjects::ROTTEN_YOMMI_TREE,
                    self.obj.get_direction(cx)?,
                    self.obj.get_type(cx)?,
                )?),
            )?;
            if self.player.is_logged_in(cx)? {
                self.player.message(cx, Some("The Yommi tree is past it's prime and dies ."))?;
            }
            addloc(cx, self.obj.get_world(cx)?, self.obj.get_loc(cx)?, 60000)?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects$4"
    }
}
pub struct LegendsQuestGameObjectsAnon5 {
    outer: Rc<LegendsQuestGameObjects>,
    object_x: i32,
    object_y: i32,
    player: Player,
    obj: GameObject,
}
impl SingleEventHooks for LegendsQuestGameObjectsAnon5 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        let what_object: Option<GameObject> = nn(&self.player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, self.object_x, self.object_y)?))?
            .get_game_object(cx, point::location(cx, self.object_x, self.object_y)?, self.player.into())?;
        if what_object.is_some() && (nn(&what_object)?.get_id(cx)? == LegendsQuestGameObjects::YOMMI_TREE) {
            self.obj.get_world(cx)?.register_game_object(
                cx,
                Some(GameObject::new_world_point_i32_i32_i32_str(
                    cx,
                    self.obj.get_world(cx)?,
                    self.obj.get_location(cx)?,
                    LegendsQuestGameObjects::DEAD_YOMMI_TREE,
                    self.obj.get_direction(cx)?,
                    self.obj.get_type(cx)?,
                    Some(&self.player.get_username(cx)?),
                )?),
            )?;
            if self.player.is_logged_in(cx)? {
                self.player.message(cx, Some("The Sapling dies."))?;
            }
            addloc(
                cx,
                self.obj.get_world(cx)?,
                self.obj.get_loc(cx)?,
                self.obj.get_world(cx)?.get_server(cx)?.get_config(cx)?.scaled_game_ms(cx, 60000)? as i32,
            )?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles.LegendsQuestGameObjects$5"
    }
}
