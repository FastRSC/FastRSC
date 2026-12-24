// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap1.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::undergroundpass::npcs::underground_pass_koftik::UndergroundPassKoftik;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::custom::underground_pass_messages::UndergroundPassMessages;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassObstaclesMap1 {
    me: Weak<UndergroundPassObstaclesMap1>,
}
impl UndergroundPassObstaclesMap1 {
    /// Quest Objects
    pub const UNDERGROUND_CAVE: i32 = 725;
    pub const CRUMBLED_ROCK: i32 = 728;
    pub const FIRST_SWAMP: i32 = 754;
    pub const PILE_OF_MUD_MAP_LEVEL_1: i32 = 767;
    pub const LEVER: i32 = 733;
    pub const BLESSED_SPIDER_SWAMP_OBJ: i32 = 795;
    pub const CLEAR_ROCKS: i32 = 772;
    pub const DROP_DOWN_LEDGE: i32 = 812;
    pub const CLEAR_ROCKS_INIT_WEST: i32 = 796;
    pub const CLEAR_ROCKS_INIT_EAST: i32 = 797;
    /// Main floor of the cave rocks
    pub const MAIN_ROCKS: &'static [i32] = &[731, 737, 738, 739, 740, 741, 742, 743, 744, 745, 746, 747, 748, 749];
    /// Main floor ledges
    pub const MAIN_LEDGE: &'static [i32] = &[732, 750, 751, 752, 753];
    /// From failing the swamp on main floor - rock riddle to get back to main floor.
    pub const FAIL_SWAMP_ROCKS: &'static [i32] = &[756, 757, 758, 759, 760, 762, 763, 764, 765, 766];
    /// Read rocks
    pub const READ_ROCKS: &'static [i32] = &[832, 833, 834, 835, 923, 922, 881];
    /// Spear rocks
    pub const SPEAR_ROCKS: &'static [i32] = &[806, 807, 808, 809, 810, 811, 882, 883];
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassObstaclesMap1>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassObstaclesMap1 { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassObstaclesMap1> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn succeed(&self, cx: &Cx, player: Player, req: i32) -> Result<bool> {
        let mut level_difference: i32 = get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? - req;
        let percent: i32 = random(cx, 1, 100)?;
        if level_difference < 0 {
            return Ok(true);
        }
        if level_difference >= 15 {
            level_difference = 70;
        }
        if level_difference >= 20 {
            level_difference = 80;
        } else {
            level_difference = 40 + level_difference;
        }
        return Ok(percent <= level_difference);
    }
    pub async fn do_ledge(cx: &Cx, object: Option<GameObject>, player: Player, damage: i32) -> Result<()> {
        player.message(cx, Some("you climb the ledge"))?;
        let fail_ledge: bool = !formulae::calc_production_successful_legacy(
            cx,
            1,
            player.get_skills(cx)?.get_level(cx, skill::agility(cx)?.id(cx)?)?,
            false,
            71,
        )?;
        if object.is_some() && (!fail_ledge) {
            if (nn(&object)?.get_direction(cx)? == 2) || (nn(&object)?.get_direction(cx)? == 6) {
                if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? - 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // X
                    if nn(&object)?.get_id(cx)? == 753 {
                        player.message(cx, Some("and drop down to the cave floor"))?;
                        teleport(cx, player, nn(&object)?.get_x(cx)? - 2, nn(&object)?.get_y(cx)?)?;
                    } else {
                        player.message(cx, Some("and drop down to the cave floor"))?;
                        teleport(cx, player, nn(&object)?.get_x(cx)? - 1, nn(&object)?.get_y(cx)?)?;
                    }
                } else if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? + 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // Y
                    if nn(&object)?.get_id(cx)? == 753 {
                        player.message(cx, Some("and drop down to the cave floor"))?;
                        teleport(cx, player, nn(&object)?.get_x(cx)? + 2, nn(&object)?.get_y(cx)?)?;
                    } else {
                        player.message(cx, Some("and drop down to the cave floor"))?;
                        teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                    }
                }
            }
            if (nn(&object)?.get_direction(cx)? == 4) || (nn(&object)?.get_direction(cx)? == 0) {
                if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? + 1))
                {
                    // X
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? + 1)?;
                    player.message(cx, Some("and drop down to the cave floor"))?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? - 1))
                {
                    // Y
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? - 1)?;
                }
            }
        } else {
            player.message(cx, Some("but you slip"))?;
            player.damage(cx, damage)?;
            say(cx, Some(player), None, &["aargh"]).await?;
        }
        Ok(())
    }
    pub async fn do_rock(
        cx: &Cx,
        object: Option<GameObject>,
        player: Player,
        damage: i32,
        event_message: bool,
        spike_location: i32,
    ) -> Result<()> {
        player.message(cx, Some("you climb onto the rock"))?;
        let fail_rock: bool = !formulae::calc_production_successful_legacy(
            cx,
            1,
            player.get_skills(cx)?.get_level(cx, skill::agility(cx)?.id(cx)?)?,
            false,
            71,
        )?;
        if object.is_some() && (!fail_rock) {
            if (((nn(&object)?.get_direction(cx)? == 1) || (nn(&object)?.get_direction(cx)? == 2))
                || (nn(&object)?.get_direction(cx)? == 4))
                || (nn(&object)?.get_direction(cx)? == 3)
            {
                if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? - 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // X
                    teleport(cx, player, nn(&object)?.get_x(cx)? - 1, nn(&object)?.get_y(cx)?)?;
                } else if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? + 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // Y
                    teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? + 1))
                {
                    // left
                    // side
                    if nn(&object)?.get_id(cx)? == 749 {
                        teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? + 1)?;
                    } else {
                        teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                    }
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? - 1))
                {
                    // right
                    // side.
                    if nn(&object)?.get_id(cx)? == 749 {
                        teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? - 1)?;
                    } else {
                        teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                    }
                }
            }
            if nn(&object)?.get_direction(cx)? == 6 {
                if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? + 1))
                {
                    // left
                    // side
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? + 1)?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? - 1))
                {
                    // right
                    // side.
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? - 1)?;
                } else if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? - 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)? + 1)?;
                } else if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? + 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? + 1)?;
                }
            }
            if nn(&object)?.get_direction(cx)? == 0 {
                if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? - 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // X
                    teleport(cx, player, nn(&object)?.get_x(cx)? - 1, nn(&object)?.get_y(cx)?)?;
                } else if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? + 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // Y
                    teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? + 1))
                {
                    // left
                    // side
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? + 1)?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? - 1))
                {
                    // right
                    // side.
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? - 1)?;
                }
            }
            if nn(&object)?.get_direction(cx)? == 7 {
                if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? - 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // X
                    teleport(cx, player, nn(&object)?.get_x(cx)? - 1, nn(&object)?.get_y(cx)? - 1)?;
                } else if (nn(&object)?.get_x(cx)? == (player.get_x(cx)? + 1))
                    && (nn(&object)?.get_y(cx)? == player.get_y(cx)?)
                {
                    // Y
                    teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? + 1))
                {
                    // left
                    // side
                    teleport(cx, player, nn(&object)?.get_x(cx)?, nn(&object)?.get_y(cx)? + 1)?;
                } else if (nn(&object)?.get_x(cx)? == player.get_x(cx)?)
                    && (nn(&object)?.get_y(cx)? == (player.get_y(cx)? - 1))
                {
                    // right
                    // side.
                    teleport(cx, player, nn(&object)?.get_x(cx)? + 1, nn(&object)?.get_y(cx)?)?;
                }
            }
            player.message(cx, Some("and step down the other side"))?;
        } else {
            player.message(cx, Some("but you slip"))?;
            player.damage(cx, damage)?;
            if spike_location == 1 {
                player.teleport(cx, 743, 3475)?;
            } else if spike_location == 2 {
                player.teleport(cx, 748, 3482)?;
            } else if spike_location == 3 {
                player.teleport(cx, 738, 3483)?;
            } else if spike_location == 4 {
                player.teleport(cx, 736, 3475)?;
            } else if spike_location == 5 {
                player.teleport(cx, 730, 3478)?;
            }
            say(cx, Some(player), None, &["aargh"]).await?;
        }
        if event_message {
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    UndergroundPassMessages::new(
                        cx,
                        player.get_world(cx)?,
                        player,
                        nn(&config(cx)?)?.game_tick(cx)? * data_conversions::random(cx, 3, 15)?,
                    )?
                    .into(),
                ),
            )?;
        }
        Ok(())
    }
}
impl OpLocTrigger for UndergroundPassObstaclesMap1 {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, cmd: String) -> Result<bool> {
        return Ok(((((((((((((((obj.get_id(cx)? == UndergroundPassObstaclesMap1::UNDERGROUND_CAVE)
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::CRUMBLED_ROCK))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::READ_ROCKS)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::MAIN_ROCKS)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::MAIN_LEDGE)))?)
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::FIRST_SWAMP))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::FAIL_SWAMP_ROCKS)))?)
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::PILE_OF_MUD_MAP_LEVEL_1))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::LEVER))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::BLESSED_SPIDER_SWAMP_OBJ))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS_INIT_WEST))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS_INIT_EAST))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::DROP_DOWN_LEDGE))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::SPEAR_ROCKS)))?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, cmd: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == UndergroundPassObstaclesMap1::UNDERGROUND_CAVE {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? {
                    0 => {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? != (-1) {
                            player.message(cx, Some("You must first complete the biohazard quest..."))?;
                            player.message(cx, Some("...before you can enter"))?;
                        } else {
                            player.message(cx, Some("you must talk to king lathas before you can enter"))?;
                        }
                    }
                    1 => {
                        let koftik: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KOFTIK_ARDOUGNE.id(), 10)?;
                        if koftik.is_some() {
                            UndergroundPassKoftik::koftik_enter_cave_dialogue(cx, player, koftik).await?;
                        }
                    }
                    2 | 3 | 4 | 5 | 6 | 7 | 8 | -1 => {
                        mes(cx, &["you cautiously enter the cave"])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 673, 3420)?;
                    }
                    _ => {}
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap1::CRUMBLED_ROCK {
                mes(cx, &["you climb the rock pile"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 713, 581)?;
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::READ_ROCKS)))? {
                mes(cx, &["the writing seems to have been scracthed..."])?;
                delay(cx, 3).await?;
                mes(cx, &["..into the rock with bare hands, it reads.."])?;
                delay(cx, 3).await?;
                if obj.get_id(cx)? == 832 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@All those who thirst for knowledge%@red@Bow down to the lord.% %@red@All you that crave eternal life%@red@Come and meet your God.% %@red@For no man nor beast can cast a spell%@red@Against the wake of eternal hell.",
                        true,
                    )?;
                } else if obj.get_id(cx)? == 833 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@Most men do live in fear of death%@red@That it might steal their soul.% %@red@Some work and pray to shield their life%@red@From the ravages of the cold.% %@red@But only those who embrace the end%@red@Can truly make their life extend.% %@red@And when all hope begins to fade% %@red@look above and use nature as your aid",
                        true,
                    )?;
                } else if obj.get_id(cx)? == 834 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@And now our God has given us%@red@One who is from our own.% %@red@A saviour who once sat upon%@red@His father's glorious thrown.% %@red@It is in your name that we will lead the attack Iban%@red@son of Zamorak!",
                        true,
                    )?;
                } else if obj.get_id(cx)? == 835 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@Here lies the sacred font%@red@Where the great Iban will bless all his disciples%@red@in the name of evil.% %@red@Here the forces of darkness are so concentrated they rise%@red@when they detect any positive force close by",
                        true,
                    )?;
                } else if obj.get_id(cx)? == 923 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@Ibans Shadow% %@red@Then came the hard part: recreating the parts of a man%@red@that cannot be seen or touched: those intangible things%@red@that are life itself. Using all the mystical force that I could%@red@muster, I performed the ancient ritual of Incantia, a spell%@red@so powerful that it nearly stole the life from my frail and%@red@withered body. Opening my eyes again, I saw the three%@red@demons that had been summoned. Standing in a triangle,%@red@their energy was focused on the doll. These demons%@red@would be the keepers of Iban's shadow. Black as night,%@red@their shared spirit would follow his undead body like an%@red@angel of death.",
                        true,
                    )?;
                } else if obj.get_id(cx)? == 922 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "% %@red@Crumbling some of the dove's bones onto the doll, I cast%@red@my mind's eye onto Iban's body. My ritual was complete,%@red@soon he would be coming to life. I, Kardia, had resurrected%@red@the legendary Iban, the most powerful evil being ever to%@red@take human form. And I alone knew that the same%@red@process that I had used to create him, was also capable%@red@of destroying him.% %@red@But now I was exhausted. As I closed my eyes to sleep, I%@red@was settled by a strange feeling of contentment%@red@anticipation of the evil that Iban would soon unleash.",
                        true,
                    )?;
                } else if obj.get_id(cx)? == 881 {
                    action_sender::send_box(
                        cx,
                        Some(player),
                        "@red@Leave this battered corpse be% %@red@For now he lives as spirit alone% %@red@Let his flesh rest and become one with the earth% %@red@As it is the soil that shall rise to protect him% %@red@Only as flesh becomes dust, as wood becomes ash...% %@red@..will Iban's corpse embrace nature and finally rest",
                        true,
                    )?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::MAIN_ROCKS)))? {
                UndergroundPassObstaclesMap1::do_rock(
                    cx,
                    Some(obj),
                    player,
                    (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 42) + 1,
                    true,
                    -1,
                )
                .await?;
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap1::FIRST_SWAMP {
                mes(cx, &["you try to cross but you're unable to"])?;
                delay(cx, 3).await?;
                mes(cx, &["the swamp seems to cling to your legs"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("you slowly feel yourself being dragged below"))?;
                say(cx, Some(player), None, &["gulp!"]).await?;
                player.teleport(cx, 674, 3462)?;
                say(cx, Some(player), None, &["aargh"]).await?;
                player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 42) + 1)?;
                delay(cx, 3).await?;
                player.teleport(cx, 677, 3462)?;
                delay_none(cx).await?;
                player.teleport(cx, 680, 3465)?;
                delay_none(cx).await?;
                player.teleport(cx, 682, 3462)?;
                delay_none(cx).await?;
                player.teleport(cx, 683, 3465)?;
                delay_none(cx).await?;
                player.teleport(cx, 685, 3464)?;
                delay_none(cx).await?;
                player.teleport(cx, 687, 3462)?;
                delay_none(cx).await?;
                say(cx, Some(player), None, &["aargh"]).await?;
                player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 42) + 1)?;
                player.teleport(cx, 690, 3461)?;
                mes(cx, &["you tumble deep into the cravass"])?;
                delay(cx, 3).await?;
                mes(cx, &["and land battered and bruised at the base"])?;
                delay(cx, 3).await?;
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::FAIL_SWAMP_ROCKS)))? {
                UndergroundPassObstaclesMap1::do_rock(
                    cx,
                    Some(obj),
                    player,
                    (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 42) + 1,
                    true,
                    -1,
                )
                .await?;
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap1::PILE_OF_MUD_MAP_LEVEL_1 {
                mes(cx, &["you climb up the mud pile"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 685, 3420)?;
                mes(cx, &["it leads into darkness, the stench is almost unbearable"])?;
                delay(cx, 3).await?;
                mes(cx, &["you surface by the swamp, covered in muck"])?;
                delay(cx, 3).await?;
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::MAIN_LEDGE)))? {
                UndergroundPassObstaclesMap1::do_ledge(
                    cx,
                    Some(obj),
                    player,
                    (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 42) + 1,
                )
                .await?;
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap1::LEVER {
                mes(cx, &["you pull back on the old lever"])?;
                delay(cx, 3).await?;
                mes(cx, &["the bridge slowly lowers"])?;
                delay(cx, 3).await?;
                let bridge_open: GameObject =
                    GameObject::new(cx, obj.get_world(cx)?, Some(point::location(cx, 704, 3417)?), 727, 2, 0)?;
                let bridge_closed: GameObject =
                    GameObject::new(cx, obj.get_world(cx)?, Some(point::location(cx, 704, 3417)?), 726, 2, 0)?;
                bridge_open.get_world(cx)?.register_game_object(cx, Some(bridge_open))?;
                bridge_closed.get_world(cx)?.delayed_spawn_object(
                    cx,
                    bridge_closed.get_loc(cx)?,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 10000)? as i32,
                )?;
                player.teleport(cx, 709, 3420)?;
                delay_none(cx).await?;
                player.teleport(cx, 706, 3420)?;
                delay_none(cx).await?;
                player.teleport(cx, 703, 3420)?;
                player.message(cx, Some("you cross the bridge"))?;
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap1::BLESSED_SPIDER_SWAMP_OBJ {
                mes(cx, &["you step in rancid swamp"])?;
                delay(cx, 3).await?;
                mes(cx, &["it clings to your feet, you cannot cross"])?;
                delay(cx, 3).await?;
            } else if ((obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS)
                || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS_INIT_WEST))
                || (obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS_INIT_EAST)
            {
                if (player.get_x(cx)? == 695) && ((player.get_y(cx)? == 3436) || (player.get_y(cx)? == 3435)) {
                    player.teleport(cx, 695, 3435)?;
                    return Ok(());
                }
                if ((obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS_INIT_WEST)
                    && (player.get_x(cx)? > obj.get_x(cx)?))
                    && (player.get_y(cx)? == obj.get_y(cx)?)
                {
                    player.teleport(cx, obj.get_x(cx)? + 1, obj.get_y(cx)?)?;
                } else if ((obj.get_id(cx)? == UndergroundPassObstaclesMap1::CLEAR_ROCKS_INIT_EAST)
                    && (player.get_x(cx)? < obj.get_x(cx)?))
                    && (player.get_y(cx)? == obj.get_y(cx)?)
                {
                    player.teleport(cx, obj.get_x(cx)? + 1, obj.get_y(cx)?)?;
                }
                mes(cx, &["you move the rocks from your path"])?;
                delay(cx, 3).await?;
                if obj.get_id(cx)? != UndergroundPassObstaclesMap1::CLEAR_ROCKS {
                    let new_rocks: GameObject = GameObject::new(
                        cx,
                        player.get_world(cx)?,
                        obj.get_location(cx)?,
                        UndergroundPassObstaclesMap1::CLEAR_ROCKS,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?;
                    changeloc_game_object_game_object(cx, Some(obj), Some(new_rocks))?;
                }
                player.message(cx, Some("you hear a strange mechanical sound"))?;
                let check_obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    UndergroundPassObstaclesMap1::CLEAR_ROCKS,
                    obj.get_x(cx)?,
                    obj.get_y(cx)?,
                )?;
                changeloc(
                    cx,
                    check_obj,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
                    UndergroundPassObstaclesMap1::CLEAR_ROCKS + 1,
                )?;
                player.damage(
                    cx,
                    ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32,
                )?;
                say(cx, Some(player), None, &["aaarrghhh"]).await?;
                mes(cx, &["You've triggered a trap"])?;
                delay(cx, 3).await?;
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap1::SPEAR_ROCKS)))? {
                if fastrsc_java::string::equals_ignore_case(&cmd, "step over") {
                    mes(cx, &["you step over the rock"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you feel a thread tug at your boot"))?;
                    player.message(cx, Some("it's a trap"))?;
                    player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
                    obj.get_world(cx)?.replace_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            805,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    obj.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 5000)? as i32,
                    )?;
                    player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 6) + 1)?;
                    say(cx, Some(player), None, &["aaarghh"]).await?;
                } else {
                    mes(cx, &["you search the rock"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you find a trip wire"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("do you wish to disarm the trap?"))?;
                    let menu: i32 = multi_player_strs(cx, player, &["yes, i'll have a go", "no chance"]).await?;
                    if menu == 0 {
                        mes(cx, &["you carefully try and diconnect the trip wire"])?;
                        delay(cx, 3).await?;
                        if self.succeed(cx, player, 1)? {
                            player.message(cx, Some("you manage to delay the trap.."))?;
                            player.message(cx, Some("...long enough to cross the rocks"))?;
                            if obj.get_x(cx)? == (player.get_x(cx)? + 1) {
                                player.teleport(cx, obj.get_x(cx)? + 1, obj.get_y(cx)?)?;
                            } else {
                                player.teleport(cx, obj.get_x(cx)? - 1, obj.get_y(cx)?)?;
                            }
                        } else {
                            player.message(cx, Some("but the trap activates"))?;
                            player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
                            obj.get_world(cx)?.replace_game_object(
                                cx,
                                Some(obj),
                                Some(GameObject::new(
                                    cx,
                                    obj.get_world(cx)?,
                                    obj.get_location(cx)?,
                                    805,
                                    obj.get_direction(cx)?,
                                    obj.get_type(cx)?,
                                )?),
                            )?;
                            obj.get_world(cx)?.delayed_spawn_object(
                                cx,
                                obj.get_loc(cx)?,
                                nn(&config(cx)?)?.scaled_game_ms(cx, 5000)? as i32,
                            )?;
                            player
                                .damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 6) + 1)?;
                            say(cx, Some(player), None, &["aaarghh"]).await?;
                        }
                    } else if menu == 1 {
                        player.message(cx, Some("you back away from the trap"))?;
                    }
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap1::DROP_DOWN_LEDGE {
                player.message(cx, Some("you drop down to the cave floor"))?;
                player.teleport(cx, 706, 3439)?;
            }
            Ok(())
        })
    }
}
