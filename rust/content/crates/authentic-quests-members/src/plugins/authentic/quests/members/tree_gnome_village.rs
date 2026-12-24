// Translated from fastrsc/content/plugins/authentic/quests/members/TreeGnomeVillage.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door_game_object_player_i32;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct TreeGnomeVillage {
    me: Weak<TreeGnomeVillage>,
}
impl TreeGnomeVillage {
    pub const KHAZARD_CHEST_OPEN: i32 = 409;
    pub const KHAZARD_CHEST_CLOSED: i32 = 410;
    pub fn new(cx: &Cx) -> Result<Rc<TreeGnomeVillage>> {
        Ok(Rc::new_cyclic(|me| TreeGnomeVillage { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TreeGnomeVillage> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn fire_ballista_menu(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        let mut first_option: bool = false;
        let mut second_option: bool = false;
        let mut third_option: bool = false;
        mes(cx, &["To fire the ballista you Must first set the coordinates"])?;
        delay(cx, 3).await?;
        mes(cx, &["Set the height coordinate to"])?;
        delay(cx, 3).await?;
        let menu_ballista_one: i32 =
            multi_player_strs(cx, player, &["coord 1", "coord 2", "coord 3", "coord 4", "coord 5"]).await?;
        if (menu_ballista_one >= 0) || (menu_ballista_one <= 4) {
            player.message(cx, Some("Set the x coordinate to"))?;
            if menu_ballista_one == 3 {
                first_option = true;
            }
            let menu_ballista_two: i32 =
                multi_player_strs(cx, player, &["coord 1", "coord 2", "coord 3", "coord 4", "coord 5"]).await?;
            if (menu_ballista_two >= 0) || (menu_ballista_two <= 4) {
                player.message(cx, Some("Set the y coordinate to"))?;
                if menu_ballista_two == 2 {
                    second_option = true;
                }
                let menu_ballista_three: i32 =
                    multi_player_strs(cx, player, &["coord 1", "coord 2", "coord 3", "coord 4", "coord 5"]).await?;
                if menu_ballista_three == 4 {
                    third_option = true;
                }
            }
        }
        player.message(cx, Some("You fire the ballista"))?;
        mes(cx, &["The huge spear flies through the air"])?;
        delay(cx, 3).await?;
        if (first_option && second_option) && third_option {
            mes(cx, &["And screams down directly into the Khazard stronghold"])?;
            delay(cx, 3).await?;
            mes(cx, &["A deafening crash echoes over the battlefield"])?;
            delay(cx, 3).await?;
            mes(cx, &["The front entrance is reduced to rubble"])?;
            delay(cx, 3).await?;
            player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
        } else {
            mes(cx, &["Straight over the khazard stronghold"])?;
            delay(cx, 3).await?;
            mes(cx, &["Into the valleys behond"])?;
            delay(cx, 3).await?;
            mes(cx, &["You've missed the target"])?;
            delay(cx, 3).await?;
        }
        Ok(())
    }
}
impl QuestInterface for TreeGnomeVillage {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::TREE_GNOME_VILLAGE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Tree Gnome Village (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.tree_gnome_village.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the treequest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.tree_gnome_village.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            give(cx, Some(player), ItemId::GNOME_EMERALD_AMULET_OF_PROTECTION.id(), 1)?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for TreeGnomeVillage {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KHAZARD_WARLORD.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KHAZARD_WARLORD.id() {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 6 {
                    mes(cx, &["As he falls to the ground..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["A ghostly vapour floats upwards from his battle worn armour"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Out of sight, you hear a shrill scream in the still air of the valley"])?;
                    delay(cx, 3).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORBS_OF_PROTECTION.id(), None)? {
                        player.message(cx, Some("You search his satchel and find the orbs of protection"))?;
                        give(cx, Some(player), ItemId::ORBS_OF_PROTECTION.id(), 1)?;
                        if !player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))? {
                            player.get_cache(cx)?.store(cx, Some("looted_orbs_protect"), true)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for TreeGnomeVillage {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 101) && (obj.get_y(cx)? == 705))
            || (((obj.get_id(cx)? == 101) && (obj.get_x(cx)? == 540)) && (obj.get_y(cx)? == 445)));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 101) && (obj.get_y(cx)? == 705) {
                player.message(cx, Some("You push your way through the fence"))?;
                do_door_game_object_player_i32(cx, obj, player, 16)?;
            } else if ((obj.get_id(cx)? == 101) && (obj.get_x(cx)? == 540)) && (obj.get_y(cx)? == 445) {
                player.message(cx, Some("You push your way through the fence"))?;
                do_door_game_object_player_i32(cx, obj, player, 16)?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for TreeGnomeVillage {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![392, 388, 393, TreeGnomeVillage::KHAZARD_CHEST_OPEN, TreeGnomeVillage::KHAZARD_CHEST_CLOSED,]),
            obj.get_id(cx)?,
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 392 {
                let tracker_two: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::TRACKER_2.id(), 5)?;
                if tracker_two.is_none() {
                    return Ok(());
                }
                match player.get_quest_stage(cx, self.get_quest_id(cx)?)? {
                    0 | 1 => {
                        say(cx, Some(player), tracker_two, &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            tracker_two,
                            &["i can't talk now", "if the guards catch me i'll be dead gnome meat"],
                        )
                        .await?;
                    }
                    2 => {
                        say(cx, Some(player), tracker_two, &["hi there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            tracker_two,
                            &["the battle is far from over", "if you have a pure heart you will help us win"],
                        )
                        .await?;
                    }
                    3 | 4 => {
                        player.message(cx, Some("The gnome looks beaten and weak"))?;
                        npcsay(
                            cx,
                            Some(player),
                            tracker_two,
                            &[
                                "they caught me spying on the stronghold..",
                                "they beat and tortured me",
                                "but i didn't crack, i told them nothing",
                                "they can't break me",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), tracker_two, &["i'm sorry little man"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            tracker_two,
                            &["don't be, i have the position of the stronghold", "the y coordinate is 5"],
                        )
                        .await?;
                        say(cx, Some(player), tracker_two, &["well done"]).await?;
                        npcsay(cx, Some(player), tracker_two, &["now leave before they find you and all is lost"])
                            .await?;
                        say(cx, Some(player), tracker_two, &["hang in there"]).await?;
                        npcsay(cx, Some(player), tracker_two, &["go"]).await?;
                    }
                    5 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), tracker_two, &["how are you tracker?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                tracker_two,
                                &["now we have the globe 'm much better", "soon my comrades will come and free me"],
                            )
                            .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), tracker_two, &["hello again"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            tracker_two,
                            &["well done you've broken down there defenses", "this battle must be ours"],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        say(cx, Some(player), tracker_two, &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            tracker_two,
                            &["when will this battle end?", "i feel like i've been locked up my whole life"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if obj.get_id(cx)? == 388 {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 5)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    player.message(cx, Some("The ballista has been damaged, it is out of use"))?;
                    return Ok(());
                } else if player.get_quest_stage(cx, self.get_quest_id(cx)?)? < 4 {
                    mes(cx, &["The ballista is damaged"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It cannot be used until the gnomes have finished their repairs"])?;
                    delay(cx, 3).await?;
                } else if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 4 {
                    self.fire_ballista_menu(cx, player, obj).await?;
                }
            } else if obj.get_id(cx)? == 393 {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 5)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    mes(cx, &["The wall is reduced to"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Rubble, you manage to climb over"])?;
                    delay(cx, 3).await?;
                    if player.get_y(cx)? >= 633 {
                        player.teleport_i32_i32_bool(cx, 659, 632, false)?;
                        if !player.get_cache(cx)?.has_key(cx, Some("over_gnomefield_wall"))? {
                            let commander: Option<Npc> =
                                ifnearvisnpc(cx, Some(player), NpcId::KHAZARD_COMMANDER.id(), 12)?;
                            if commander.is_some() {
                                npcsay(cx, Some(player), commander, &["what?! how did you manage to get in here?"])
                                    .await?;
                                say(cx, Some(player), commander, &["i've come for the orb"]).await?;
                                npcsay(cx, Some(player), commander, &["i'll never let you take it!"]).await?;
                                nn(&commander)?.start_combat(cx, Some(player.into()))?;
                            }
                            player.get_cache(cx)?.store(cx, Some("over_gnomefield_wall"), true)?;
                        }
                    } else {
                        player.teleport_i32_i32_bool(cx, 659, 633, false)?;
                    }
                } else {
                    if player.get_y(cx)? >= 633 {
                        mes(cx, &["The wall is damaged"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["But not enough to climb through"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["The wall is glitchy"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you manage to climb over"])?;
                        delay(cx, 3).await?;
                        player.teleport_i32_i32_bool(cx, 659, 633, false)?;
                    }
                }
            } else if (obj.get_id(cx)? == TreeGnomeVillage::KHAZARD_CHEST_OPEN)
                || (obj.get_id(cx)? == TreeGnomeVillage::KHAZARD_CHEST_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_generic_object(
                        cx,
                        obj,
                        player,
                        TreeGnomeVillage::KHAZARD_CHEST_OPEN,
                        &["You open the chest"],
                    )?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_generic_object(
                        cx,
                        obj,
                        player,
                        TreeGnomeVillage::KHAZARD_CHEST_OPEN,
                        &["You close the chest"],
                    )?;
                } else {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ORB_OF_PROTECTION.id(), None)? {
                        player.message(cx, Some("You search the chest"))?;
                        player.message(cx, Some("And find the orb of protection"))?;
                        give(cx, Some(player), ItemId::ORB_OF_PROTECTION.id(), 1)?;
                    } else {
                        player.message(cx, Some("You search the chest, but find nothing"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for TreeGnomeVillage {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::ELKOY.id(),
                NpcId::LOCAL_GNOME.id(),
                NpcId::REMSAI.id(),
                NpcId::BOLREN.id(),
                NpcId::GNOME_TROOP.id(),
                NpcId::COMMANDER_MONTAI.id(),
                NpcId::TRACKER_3.id(),
                NpcId::TRACKER_1.id(),
                NpcId::KHAZARD_WARLORD.id(),
                NpcId::KALRON.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KHAZARD_WARLORD.id() {
                match player.get_quest_stage(cx, self.get_quest_id(cx)?)? {
                    0 | 1 | 2 | 3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello, how are you?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["don't speak to me you insignificant wretch!", "die, in the name of khazard!"],
                        )
                        .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you think you're so clever", "you know nothing!"]).await?;
                        say(cx, Some(player), Some(n), &["what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'll crush you and those pesky little green men!"])
                            .await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                    6 | -1 => {
                        if ((player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 6)
                            && player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))?)
                            || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                        {
                            say(cx, Some(player), Some(n), &["i thought i killed you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "fool.. warriors blessed by khazard don't die",
                                    "you can't kill that which is already dead",
                                    "however i can kill you",
                                ],
                            )
                            .await?;
                            n.start_combat(cx, Some(player.into()))?;
                        } else {
                            say(cx, Some(player), Some(n), &["you there, stop!"]).await?;
                            npcsay(cx, Some(player), Some(n), &["go back to your pesky little green friends"]).await?;
                            say(cx, Some(player), Some(n), &["i've come for the orbs"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["you're out of your depth traveller", "these orbs are part of a much larger picture"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["they're stolen goods", "now give them here"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["hee hee you really think you stand a chance?", "i'll crush you!"],
                            )
                            .await?;
                            delay(cx, 2).await?;
                            n.start_combat(cx, Some(player.into()))?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::TRACKER_1.id() {
                match player.get_quest_stage(cx, self.get_quest_id(cx)?)? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i can't talk now", "can't you see we're trying to win a battle here?"],
                        )
                        .await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hi there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["we're trying to hold them back", "but without more wood we won't be able to last long"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["hang in there little man"]).await?;
                    }
                    3 | 4 => {
                        say(cx, Some(player), Some(n), &["do you know the coordinates", "of the khazard stronghold?"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i managed to get one although it wasn't easy", "the height coordinate is 4"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["well done"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "the other two tracker gnomes",
                                "should have the other coordinates",
                                "if they're still alive",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["ok, take care"]).await?;
                    }
                    5 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["how are you tracker?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["now we have the globe i'm much better", "they won't stand a chance without it"],
                            )
                            .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hello again\""]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["well done, you've broken down there defenses", "this battle must be ours"],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["when will this battle end?", "i feel like i've been fighting forever"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::TRACKER_3.id() {
                match player.get_quest_stage(cx, self.get_quest_id(cx)?)? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i can't talk now", "can't you see we're trying to win a battle here?"],
                        )
                        .await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hi there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i can't stand this war",
                                "the misery, the pain, it's driving me crazy",
                                "when will it end?",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("He doesn't seem to be dealing with the battle very well"))?;
                    }
                    3 | 4 => {
                        say(cx, Some(player), Some(n), &["are you ok?"]).await?;
                        player.message(cx, Some("The gnome looks dilerious"))?;
                        npcsay(cx, Some(player), Some(n), &["ok? who's ok? not me", "hee hee"]).await?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["you can't see me, no one can", "monsters, demons, they're all around me"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["they're dancing, all of them hee hee"]).await?;
                        player.message(cx, Some("He's clearly lost the plot"))?;
                        say(cx, Some(player), Some(n), &["do you have the x coordinate for the khazard stronghold?"])
                            .await?;
                        npcsay(cx, Some(player), Some(n), &["who holds the stronghold?"]).await?;
                        say(cx, Some(player), Some(n), &["what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["more than me", "less than our feet"]).await?;
                        say(cx, Some(player), Some(n), &["you're mad"]).await?;
                        npcsay(cx, Some(player), Some(n), &["more than we", "and khazard's men are beat"]).await?;
                        player.message(cx, Some("The toll of war has affected his mind"))?;
                        say(cx, Some(player), Some(n), &["i'll pray for you little man"]).await?;
                        npcsay(cx, Some(player), Some(n), &["all day we pray in the hay", "hee hee"]).await?;
                        player.message(cx, Some("The poor gnome has gone mad"))?;
                    }
                    5 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["hello again\""]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["don't talk to me, you can't see me", "no one can just the demons"],
                            )
                            .await?;
                            player.message(cx, Some("The poor gnome has gone mad"))?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["don't talk to me, you can't see me", "no one can just the demons"],
                        )
                        .await?;
                        player.message(cx, Some("The poor gnome has gone mad"))?;
                    }
                    6 | -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i feel dizzy, where am i?", "oh dear, oh dear i need some rest"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I think you do"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::COMMANDER_MONTAI.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i can't talk now",
                                "can't you see we're trying to win a battle here?",
                                "if we can't hold back khazard's men",
                                "we're all doomed",
                            ],
                        )
                        .await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello traveller", "are you here to help or just to watch?"],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I've been sent by king Bolren", "to retrieve the orb of protection"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "excellent we need all the help we can get",
                                "i'm commander montai",
                                "the orb is in the khazard stronghold to the north",
                                "but until we weaken their defences",
                                "we can't get close",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what can i do?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "first we need to strengthen our own defences",
                                "we desperately need wood to make more battlements",
                                "six loads of logs should do it",
                                "once the battlements are gone it's all over",
                            ],
                        )
                        .await?;
                        let first_orb: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Ok, i'll gather some wood", "Sorry i no longer want to be involved"],
                        )
                        .await?;
                        //do not send over
                        if first_orb == 0 {
                            say(cx, Some(player), Some(n), &["ok, i'll gather some wood"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["please be as quick as you can", "i don't know how much longer we can hold out"],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                        } else if first_orb == 1 {
                            say(cx, Some(player), Some(n), &["sorry i no longer want to be involved"]).await?;
                            npcsay(cx, Some(player), Some(n), &["that's a shame we could", "have done with your help"])
                                .await?;
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello again, we're still desperate for wood soldier"])
                            .await?;
                        if ifheld(cx, player, ItemId::LOGS.id(), 6)? {
                            for i in 0..6 {
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::LOGS.id())?))?;
                            }
                            say(cx, Some(player), Some(n), &["i have some here"]).await?;
                            player.message(cx, Some("you give some wood to the commander"))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "that's excellent now we can make more defensive battlements",
                                    "give me a moment to organise the troops",
                                    "and then come speak to me",
                                    "i'll inform you of our next phase of attack",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["we need at least six loads of logs"]).await?;
                            say(cx, Some(player), Some(n), &["i'll see what i can do"]).await?;
                            npcsay(cx, Some(player), Some(n), &["thankyou"]).await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["how are you doing montai?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "we're hanging in there soldier",
                                "for the next phase of the attack",
                                "we need to breech their stronghold",
                                "the ballista can break through the stronghold wall",
                                "and then we can advance and seize back the orb",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["so what's the problem?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "from this distance we can't get an accurate shot away",
                                "we need the correct coordinates of the stronghold",
                                "for a direct hit",
                                "i've sent out three tracker gnomes to gather them",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["have they returned?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i'm afraid not and we're running out of time",
                                "I need you to go into the heart of the battlefield",
                                "find the trackers and bring back the coordinates.",
                                "Do you think you can do it?",
                            ],
                        )
                        .await?;
                        let phasetwo: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["No, i've had enough of your battle", "I'll try my best"],
                        )
                        .await?;
                        //do not send over
                        if phasetwo == 0 {
                            say(cx, Some(player), Some(n), &["no, i've had enough of your battle"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i understand, this isn't your fight"]).await?;
                        } else if phasetwo == 1 {
                            say(cx, Some(player), Some(n), &["i'll try my best"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "thankyou, you're braver than most",
                                    "i don't know how long i will be able to hold out",
                                    "once you have the coordinates",
                                    "come back and fire the ballista",
                                    "right into those monsters",
                                    "if you can retrieve the orb and bring safety back to my people",
                                    "none of the blood spilled on this field will be in vain",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                        }
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello warrior we need the coordinates",
                                "for a direct hit from the ballista",
                                "once you have a direct hit you will be able",
                                "to enter the stronghold and retrieve the orb",
                            ],
                        )
                        .await?;
                    }
                    5 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["i have the orb of protection"]).await?;
                            npcsay(cx, Some(player), Some(n), &["incredible, for a human", "you really are something"])
                                .await?;
                            say(cx, Some(player), Some(n), &["thanks... i think!"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I'll stay here with my troops",
                                    "and try and hold khazard's men back",
                                    "you return the orb to the gnome village",
                                    "go as quick as you can",
                                    "the village is still unprotected",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["i've breeched the stronghold"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i saw, that was a beautiful sight",
                                "the khazard troops didn't know what hit them",
                                "now is the time to retrieve the orb",
                                "it's all in your hands",
                                "i'll be praying for you",
                            ],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        say(cx, Some(player), Some(n), &["hello montai, how are you?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i'm ok, this battle is going",
                                "to take longer to win than i expected",
                                "the khazard troops won't give up even without the orb",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["hang in there"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GNOME_TROOP.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 5)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                {
                    say(cx, Some(player), Some(n), &["hi"]).await?;
                    npcsay(cx, Some(player), Some(n), &["draw your sword warrior", "and fight along side us!"]).await?;
                    return Ok(());
                } else if ((player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 0)
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? >= 2))
                    || (player.get_quest_stage(cx, self.get_quest_id(cx)?)? <= 4)
                {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["i can't talk now", "can't you see we're trying", "to win a battle here?"],
                    )
                    .await?;
                    return Ok(());
                } else {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["death to khazard and all who serve him!"]).await?;
                    return Ok(());
                }
            } else if n.get_id(cx)? == NpcId::BOLREN.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "well hello stranger",
                                "my name's bolren, i'm the king of the tree gnomes",
                                "i'm surprised you made it in",
                                "maybe i made the maze too easy",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["maybe"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm afraid i have more serious concerns at the moment", "very serious"],
                        )
                        .await?;
                        let first: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["I'll leave you to it then", "Can i help at all?"],
                        )
                        .await?;
                        //do not send over
                        if first == 0 {
                            say(cx, Some(player), Some(n), &["i'll leave you too it then"]).await?;
                            npcsay(cx, Some(player), Some(n), &["ok take care"]).await?;
                        } else if first == 1 {
                            say(cx, Some(player), Some(n), &["can i help at all?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i'm glad you asked",
                                    "the truth is my people are in grave danger",
                                    "we have always been protected by the spirit tree",
                                    "no creature dark of heart can harm us",
                                    "while its three orbs are in place.",
                                    "We are not a violent race",
                                    "but we fight when we must",
                                    "many gnomes have fallen",
                                    "battling the dark forces of khazard to the north",
                                    "we became desperate",
                                    "so we took one orb of protection to the battlefield",
                                    "it was a foolish move",
                                    "khazard troops siezed the orb",
                                    "and now we are completely defenseless",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["how can i help?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you would be a huge benefit on the battlefield",
                                    "if you would go there and try and retrieve the orb",
                                    "my people and i will be forever grateful",
                                ],
                            )
                            .await?;
                            let second: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["I would be glad to help", "I'm sorry but i won't be involved"],
                            )
                            .await?;
                            //do not send over
                            if second == 0 {
                                say(cx, Some(player), Some(n), &["i would be glad to help"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "thank you",
                                        "the battlefield is to the north of the maze",
                                        "commander montai will inform you of their current situation",
                                        "that's if he's still alive",
                                        "my assistant shall guide you out",
                                        "try your best to return the orb",
                                        "good luck friend",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("A gnome guides you out of the maze"))?;
                                player.teleport_i32_i32_bool(cx, 624, 675, false)?;
                                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 0 {
                                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                                }
                            } else if second == 1 {
                                say(cx, Some(player), Some(n), &["i'm sorry but i won't be involved"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then, travel safe"]).await?;
                            }
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello bolren"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello traveller, we must retrieve the orb",
                                "it's being held by khazard troops",
                                "to the west of the maze",
                                "above the khazard fight arena",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["ok i'll try my best"]).await?;
                    }
                    2 | 3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello bolren"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "the orb is being held at the battlefield",
                                "to the north of the maze",
                                "above the khazard fight arena",
                            ],
                        )
                        .await?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["king bolren are you ok?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["i have the orb"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "thank you traveller, but it's too late",
                                    "we're all doomed",
                                    "oh my the misery, the horror",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["what happened?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["they came in the night", "i don't how many, enough"])
                                .await?;
                            say(cx, Some(player), Some(n), &["who?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "khazard troops",
                                    "they slaughtered anyone who got in their way",
                                    "women, children, my wife",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i'm sorry"]).await?;
                            npcsay(cx, Some(player), Some(n), &["they took the other orbs", "now we're defenseless"])
                                .await?;
                            say(cx, Some(player), Some(n), &["where did they take them?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "they headed north of the",
                                    "battlefields to the dead valleys",
                                    "a warlord carries the orbs",
                                ],
                            )
                            .await?;
                            let new_orbs: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["I will find the warlord and bring back the orbs", "I'm sorry but i can't help"],
                            )
                            .await?;
                            //do not send over
                            if new_orbs == 0 {
                                say(cx, Some(player), Some(n), &["i will find the warlord and bring back the orbs"])
                                    .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "you are brave",
                                        "but this task will be tough even for you,",
                                        "i wish you the best of luck traveller",
                                        "once again you are our only hope",
                                        "i will safeguard this orb",
                                        "and pray for your safe return",
                                        "my assistant will guide you out",
                                    ],
                                )
                                .await?;
                                // The orb may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if !ifheld(cx, player, ItemId::ORB_OF_PROTECTION.id(), 1)? {
                                    return Ok(());
                                }
                                player.message(cx, Some("A gnome guides you out of the maze"))?;
                                player.teleport_i32_i32_bool(cx, 624, 675, false)?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 6)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ORB_OF_PROTECTION.id())?))?;
                            } else if new_orbs == 1 {
                                say(cx, Some(player), Some(n), &["i'm sorry but i can't help"]).await?;
                                npcsay(cx, Some(player), Some(n), &["i understand, this isn't your battle"]).await?;
                            }
                        } else {
                            npcsay(cx, Some(player), Some(n), &["do you have the orb?"]).await?;
                            say(cx, Some(player), Some(n), &["no, i'm afraid not"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["please, we must have the orb", "if we are to survive"],
                            )
                            .await?;
                        }
                    }
                    6 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORBS_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["bolren, i have returned"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you made it back", "do you have the orbs?"]).await?;
                            say(cx, Some(player), Some(n), &["i have them here"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hooray, you're amazing",
                                    "i didn't think it was possible",
                                    "but you've saved us",
                                    "once the orbs are replaced we will be safe once more",
                                    "come with me and we shall begin the ceremony",
                                ],
                            )
                            .await?;
                            player.teleport_i32_i32_bool(cx, 658, 696, true)?;
                            say(cx, Some(player), Some(n), &["what now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the spirit tree has looked over us for centuries", "now we must pay our respects"],
                            )
                            .await?;
                            mes(cx, &["bolren takes the orbs"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the gnomes begin to chant"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Su tana, en tania"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["They continue to chant"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["As the king gnome climbs the tree"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["placing the two Orbs at the peak of the spirit tree"])?;
                            delay(cx, 3).await?;
                            // The orbs may be gone by the end of the ceremony, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ORBS_OF_PROTECTION.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            n.display_npc_teleport_bubble(cx, 656, 695)?;
                            delay(cx, 2).await?;
                            n.display_npc_teleport_bubble(cx, 656, 695)?;
                            delay(cx, 2).await?;
                            n.display_npc_teleport_bubble(cx, 656, 695)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["now at last my people are safe once more", "and can live in peace"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i'm pleased i could help"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you are modest brave traveller",
                                    "please for your efforts take this amulet",
                                    "it's made from the same sacred stone as the orbs of protection",
                                    "it will help keep you safe on your journeys",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["thank you king bolren"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the tree has many other powers",
                                    "some of which i cannot reveal",
                                    "however as a friend of the gnome",
                                    "people you can now use the tree's",
                                    "magic to teleport to other trees",
                                    "grown from related seeds",
                                ],
                            )
                            .await?;
                            player.get_cache(cx)?.remove(cx, Some("looted_orbs_protect"))?;
                            player
                                .send_quest_complete(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::TREE_GNOME_VILLAGE,
                                )
                                .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))? {
                            say(cx, Some(player), Some(n), &["bolren, i have returned"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you made it back", "do you have the orbs?"]).await?;
                            say(cx, Some(player), Some(n), &["no, i'm afraid not"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["please, we must have the orbs", "if we are to survive"],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello bolren"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the orbs are gone",
                                    "taken north of the battlefield by a khazard warlord",
                                    "we're all doomed",
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello again bolren"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello, it's good to see you again"]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::GNOME_EMERALD_AMULET_OF_PROTECTION.id(),
                            None,
                        )? {
                            say(cx, Some(player), Some(n), &["i've lost my amulet"]).await?;
                            npcsay(cx, Some(player), Some(n), &["oh dear", "here take another"]).await?;
                            give(cx, Some(player), ItemId::GNOME_EMERALD_AMULET_OF_PROTECTION.id(), 1)?;
                        } else {
                            say(cx, Some(player), Some(n), &["good to see you"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::REMSAI.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "well done, well done",
                                "not many find their way in here",
                                "i'm remsai, a tree gnome",
                                "we live in this maze for our protection",
                                "have a look around and enjoy",
                            ],
                        )
                        .await?;
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["oh my, oh my"]).await?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["the orb, they have the orb", "it must be returned", "or we're doomed"],
                        )
                        .await?;
                    }
                    2 | 3 | 4 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["the orb, they have the orb", "if it's not returned we're doomed"],
                        )
                        .await?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hello remsai"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello, did you find the orb?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["i have it here"]).await?;
                            npcsay(cx, Some(player), Some(n), &["you're our saviour"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["no, i'm afraid not"]).await?;
                            npcsay(cx, Some(player), Some(n), &["please we must have the orb", "if we are to survive"])
                                .await?;
                        }
                    }
                    6 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORBS_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["i've returned"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you're back, well done brave adventurer",
                                    "now the orbs are safe",
                                    "we can perform the ritual for the orb tree",
                                    "and we can live in peace once again",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["are you ok?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Khazard's men came",
                                    "without the orb we were defenseless",
                                    "they killed many",
                                    "and then took our last hope",
                                    "the other orbs",
                                    "now surely we're all doomed",
                                    "without them the spirit tree is useless",
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hi there traveller", "you're a legend around these parts"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["thanks remsai"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::LOCAL_GNOME.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["lardi dee, lardi da"]).await?;
                        say(cx, Some(player), Some(n), &["are you alright?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hee hee, lardi da, lardi dee"]).await?;
                        player.message(cx, Some("The gnome appears to be singing"))?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hello little man"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["little man stronger than big man", "hee hee", "lardi dee, lardi da"],
                        )
                        .await?;
                        player.message(cx, Some("Cheeky little gnome"))?;
                    }
                    6 => {
                        if player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))? {
                            say(cx, Some(player), Some(n), &["hello gnome"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "soon we're gonna have the sacred ceremony",
                                    "and boy am i going to party",
                                    "lock up your daughters",
                                    "hee hee",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hi"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["must save the orbs and kill the khazard warlord", "that will be fun", "hee hee"],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you're the best"]).await?;
                        say(cx, Some(player), Some(n), &["thanks"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well, i'm better", "hee hee"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::ELKOY.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello, welcome to our maze", "i'm elkoy the tree gnome"])
                            .await?;
                        say(cx, Some(player), Some(n), &["i haven't heard of your sort"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "there's not many of us left",
                                "once you could find tree gnomes",
                                "anywhere in the world, now we hide",
                                "in small groups to avoid capture",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["capture by whom?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "tree gnomes have been hunted",
                                "for so called 'fun' since i",
                                "can remember, our main threat",
                                "nowadays are General Khazard's troops",
                                "they know no mercy, but are also",
                                "very dense, they'll never find",
                                "their way through our maze",
                                "have fun",
                            ],
                        )
                        .await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello elkoy"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh my, oh my"]).await?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["the orb, they have the orb", "we're doomed"]).await?;
                    }
                    2 | 3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["you must retrieve the orb", "or the gnome village is doomed"],
                        )
                        .await?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hello elkoy"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you're back! and the orb?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ORB_OF_PROTECTION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["i have it here"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you're our saviour",
                                    "please return it to the village and we are all saved",
                                    "would you like me to show you the way to the village?",
                                ],
                            )
                            .await?;
                            let got_orb: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Yes please", "No thanks Elkoy"],
                            )
                            .await?;
                            //do not send over
                            if got_orb == 0 {
                                say(cx, Some(player), Some(n), &["yes please"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then follow me"]).await?;
                                player.message(cx, Some("elkoy leads you to the gnome village"))?;
                                player.teleport_i32_i32_bool(cx, 644, 697, false)?;
                            } else if got_orb == 1 {
                                say(cx, Some(player), Some(n), &["no thanks elkoy"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then take care"]).await?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["no, i'm afraid not"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["please, we must have the orb", "if we are to survive"],
                            )
                            .await?;
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["hello elkoy"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))? {
                            npcsay(cx, Some(player), Some(n), &["you truly are a hero"]).await?;
                            say(cx, Some(player), Some(n), &["thanks"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "you saved us by",
                                    "returning the orbs of\"",
                                    "protection, i'm humbled",
                                    "and wish you well",
                                    "would you like me to show",
                                    "you the way to the village?",
                                ],
                            )
                            .await?;
                            let finale_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Yes please", "No thanks elkoy"],
                            )
                            .await?;
                            //do not send over
                            if finale_menu == 0 {
                                say(cx, Some(player), Some(n), &["yes please"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then follow me"]).await?;
                                player.message(cx, Some("elkoy leads you to the gnome village"))?;
                                player.teleport_i32_i32_bool(cx, 644, 697, false)?;
                            } else if finale_menu == 1 {
                                say(cx, Some(player), Some(n), &["no thanks elkoy"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then take care"]).await?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "did you hear? khazard's men",
                                    "have pillaged the village!",
                                    "they slaughtered many",
                                    "and took the other orbs",
                                    "in an attempt to lead us",
                                    "all out of the maze",
                                    "when will the misery end?",
                                    "would you like me to show",
                                    "you the way to the village?",
                                ],
                            )
                            .await?;
                            let menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Yes please", "No thanks elkoy"],
                            )
                            .await?;
                            //do not send over
                            if menu == 0 {
                                say(cx, Some(player), Some(n), &["yes please"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then follow me"]).await?;
                                player.message(cx, Some("elkoy leads you to the gnome village"))?;
                                player.teleport_i32_i32_bool(cx, 644, 697, false)?;
                            } else if menu == 1 {
                                say(cx, Some(player), Some(n), &["no thanks elkoy"]).await?;
                                npcsay(cx, Some(player), Some(n), &["ok then take care"]).await?;
                            }
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello little man"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hi there, hope life",
                                "is treating you well",
                                "would you like me to show",
                                "you the way to the village?",
                            ],
                        )
                        .await?;
                        let elkoy: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &["Yes please", "No thanks elkoy"])
                                .await?;
                        //do not send over
                        if elkoy == 0 {
                            say(cx, Some(player), Some(n), &["yes please"]).await?;
                            npcsay(cx, Some(player), Some(n), &["ok then follow me"]).await?;
                            player.message(cx, Some("elkoy leads you to the gnome village"))?;
                            player.teleport_i32_i32_bool(cx, 644, 697, false)?;
                        } else if elkoy == 1 {
                            say(cx, Some(player), Some(n), &["no thanks elkoy"]).await?;
                            npcsay(cx, Some(player), Some(n), &["ok then take care"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KALRON.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "gotta find a way out",
                                "we built this maze for protection",
                                "but i can't get used to it",
                                "i'm always getting lost",
                            ],
                        )
                        .await?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["oh my, oh my", "the village has been", "and i'm still lost", "oh dear"],
                        )
                        .await?;
                    }
                    6 => {
                        if player.get_cache(cx)?.has_key(cx, Some("looted_orbs_protect"))? {
                            say(cx, Some(player), Some(n), &["hello little man"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["hello i hope they come out and find me soon,", "it's getting cold"],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello, how are you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["oh my i'll never find my way back", "before khazard's men come and hunt me down"],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello there, you look lost"]).await?;
                        npcsay(cx, Some(player), Some(n), &["are you trying to be funny?"]).await?;
                        say(cx, Some(player), Some(n), &["no"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hmmm"]).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
