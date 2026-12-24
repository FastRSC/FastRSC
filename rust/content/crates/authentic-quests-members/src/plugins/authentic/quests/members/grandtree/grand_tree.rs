// Translated from fastrsc/content/plugins/authentic/quests/members/grandtree/GrandTree.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_gate;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_yell;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::say_player_str;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::lang::character;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct GrandTree {
    me: Weak<GrandTree>,
}
impl GrandTree {
    pub const GLOUGHS_CUPBOARD_OPEN: i32 = 620;
    pub const GLOUGHS_CUPBOARD_CLOSED: i32 = 619;
    pub const GLOUGH_CHEST_OPEN: i32 = 631;
    pub const GLOUGH_CHEST_CLOSED: i32 = 632;
    pub const TREE_LADDER_UP: i32 = 585;
    pub const TREE_LADDER_DOWN: i32 = 586;
    pub const SHIPYARD_GATE: i32 = 624;
    pub const STRONGHOLD_GATE: i32 = 626;
    pub const WATCH_TOWER_UP: i32 = 635;
    pub const WATCH_TOWER_DOWN: i32 = 646;
    pub const WATCH_TOWER_STONE_STAND: i32 = 634;
    pub const ROOT_ONE: i32 = 609;
    pub const ROOT_TWO: i32 = 610;
    pub const ROOT_THREE: i32 = 637;
    pub const PUSH_ROOT: i32 = 638;
    pub const PUSH_ROOT_BACK: i32 = 639;
    pub fn new(cx: &Cx) -> Result<Rc<GrandTree>> {
        Ok(Rc::new_cyclic(|me| GrandTree { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GrandTree> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn hazelmere_translate(&self, cx: &Cx, messages: Arr<Option<String>>) -> Result<Arr<Option<String>>> {
        let translated_messages: Arr<Option<String>> = Arr::filled(messages.len(), None)?;
        for i in 0..messages.len() {
            let new_string: StringBuilder = StringBuilder::new();
            for mut c in text::to_char_array(&nn(&messages.get(i)?)?).to_vec() {
                // Just leave everything that isn't a letter the same
                if character::is_letter(cx, c)? {
                    c = character::to_lower_case(cx, c)?;
                }
                match c {
                    'a' => {
                        new_string.append(":v");
                    }
                    'b' => {
                        new_string.append("x:");
                    }
                    'c' => {
                        new_string.append("za");
                    }
                    'd' => {
                        new_string.append("qe");
                    }
                    'e' => {
                        new_string.append(":::");
                    }
                    'f' => {
                        new_string.append("hb");
                    }
                    'g' => {
                        new_string.append("qa");
                    }
                    'h' => {
                        new_string.append("x");
                    }
                    'i' => {
                        new_string.append("xa");
                    }
                    'j' => {
                        new_string.append("ve");
                    }
                    'k' => {
                        new_string.append("vo");
                    }
                    'l' => {
                        new_string.append("va");
                    }
                    'm' => {
                        new_string.append("ql");
                    }
                    'n' => {
                        new_string.append("ha");
                    }
                    'o' => {
                        new_string.append("ho");
                    }
                    'p' => {
                        new_string.append("ni");
                    }
                    'q' => {
                        new_string.append("na");
                    }
                    'r' => {
                        new_string.append("qi");
                    }
                    's' => {
                        new_string.append("sol");
                    }
                    't' => {
                        new_string.append("lat");
                    }
                    'u' => {
                        new_string.append("z");
                    }
                    'v' => {
                        new_string.append("::");
                    }
                    'w' => {
                        new_string.append("h:");
                    }
                    'x' => {
                        new_string.append(":i:");
                    }
                    'y' => {
                        new_string.append("im");
                    }
                    'z' => {
                        new_string.append("dim");
                    }
                    _ => {
                        new_string.append(c);
                    }
                }
            }
            translated_messages.set(i, Some(jstr(&new_string)))?;
        }
        return Ok(translated_messages.clone());
    }
    pub async fn question_menu2(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let menu: i32 = multi_player_strs(
            cx,
            player,
            &[
                "you must warn the gnomes",
                "soon the eternal night will come",
                "the seven must reunite",
                "only one the fifth night",
                "none of the above",
            ],
        )
        .await?;
        if menu == 0 {
            self.question_menu3(cx, player, n).await?;
        } else if menu == 1 {
            self.question_menu3(cx, player, n).await?;
        } else if menu == 2 {
            self.question_menu3(cx, player, n).await?;
        } else if menu == 3 {
            self.question_menu3(cx, player, n).await?;
        } else if menu == 4 {
            if (!player.get_cache(cx)?.has_key(cx, Some("gt_q2"))?)
                && player.get_cache(cx)?.has_key(cx, Some("gt_q1"))?
            {
                player.get_cache(cx)?.store(cx, Some("gt_q2"), true)?;
            }
            self.question_menu3(cx, player, n).await?;
        }
        Ok(())
    }
    pub async fn question_menu3(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let menu: i32 = multi_player_strs(
            cx,
            player,
            &[
                "all shall peril",
                "chicken, it must be chicken",
                "and then you will know",
                "the tree will live",
                "none of the above",
            ],
        )
        .await?;
        if menu == 0 {
            self.wrong_question_menu(cx, player, n).await?;
        } else if menu == 1 {
            self.wrong_question_menu(cx, player, n).await?;
        } else if menu == 2 {
            self.wrong_question_menu(cx, player, n).await?;
        } else if menu == 3 {
            self.wrong_question_menu(cx, player, n).await?;
        } else if menu == 4 {
            if player.get_cache(cx)?.has_key(cx, Some("gt_q1"))? && player.get_cache(cx)?.has_key(cx, Some("gt_q2"))? {
                // remove to keep efficiency in cache.
                player.get_cache(cx)?.remove(cx, Some("gt_q1"))?;
                player.get_cache(cx)?.remove(cx, Some("gt_q2"))?;
                // Continue the last three menus.
                let real_question_menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &[
                        "monster came with king's sword",
                        "giant left with tree stone",
                        "ogre came with king's head",
                        "human came with king's seal",
                        "fairy came with eternal flower",
                    ],
                )
                .await?;
                if real_question_menu == 0 {
                    self.wrong_question_menu(cx, player, n).await?;
                } else if real_question_menu == 1 {
                    self.wrong_question_menu(cx, player, n).await?;
                } else if real_question_menu == 2 {
                    self.wrong_question_menu(cx, player, n).await?;
                } else if real_question_menu == 3 {
                    let real_question_menu2: i32 = multi_player_strs(
                        cx,
                        player,
                        &[
                            "gave the ever-light to human",
                            "gave human daconia rock",
                            "gave human rock to daconia",
                            "human attacked by daconia",
                            "human destroyed daconia rock",
                        ],
                    )
                    .await?;
                    if real_question_menu2 == 0 {
                        self.wrong_question_menu(cx, player, n).await?;
                    } else if real_question_menu2 == 1 {
                        let real_question_menu3: i32 = multi_player_strs(
                            cx,
                            player,
                            &[
                                "daconia rocks will save tree",
                                "daconia will fall to gnome kingdom",
                                "gnome kingdom will fall to daconia",
                                "daconia rocks will kill tree",
                                "daconia rocks killed human",
                            ],
                        )
                        .await?;
                        if real_question_menu3 == 0 {
                            self.wrong_question_menu(cx, player, n).await?;
                        } else if real_question_menu3 == 1 {
                            self.wrong_question_menu(cx, player, n).await?;
                        } else if real_question_menu3 == 2 {
                            self.wrong_question_menu(cx, player, n).await?;
                        } else if real_question_menu3 == 3 {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "he said a human came to him with the king's seal",
                                    "hazelmere gave the man daconia rocks",
                                    "and daconia rocks will kill the tree",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "of course, i should have known",
                                    "some one must have forged my royal seal",
                                    "and convinced hazelmere that i sent for the daconia stones",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["what are daconia stones?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hazelmere created the daconia stones",
                                    "they were a safty measure, in case the tree grew out of control",
                                    "they're the only thing that can kill the tree",
                                    "this is terrible, those stones must be retrieved",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["can i help?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "first i must warn the tree guardians",
                                    "please, could you tell the chief tree guardian glough",
                                    "he lives in a tree house just in front of the grand tree",
                                    "if he's not there he will be at anita's, his girlfriend",
                                    "meet me back here once you've told him",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok, i'll be back soon"]).await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                        } else if real_question_menu3 == 4 {
                            self.wrong_question_menu(cx, player, n).await?;
                        }
                    } else if real_question_menu2 == 2 {
                        self.wrong_question_menu(cx, player, n).await?;
                    } else if real_question_menu2 == 3 {
                        self.wrong_question_menu(cx, player, n).await?;
                    } else if real_question_menu2 == 4 {
                        self.wrong_question_menu(cx, player, n).await?;
                    }
                } else if real_question_menu == 4 {
                    self.wrong_question_menu(cx, player, n).await?;
                }
            } else {
                self.wrong_question_menu(cx, player, n).await?;
            }
        }
        Ok(())
    }
    pub async fn wrong_question_menu(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["wait a minute, that doesn't sound like hazelmere", "are you sure you translated correctly?"],
        )
        .await?;
        say(cx, Some(player), Some(n), &["erm...i think so"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "i'm sorry traveller but this is no good",
                "the translation must be perfect or the infomation's no use",
                "please come back when you know exactly what hazelmere said",
            ],
        )
        .await?;
        /* Remove the cache if they fail on the third question **/
        if player.get_cache(cx)?.has_key(cx, Some("gt_q1"))? {
            player.get_cache(cx)?.remove(cx, Some("gt_q1"))?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("gt_q2"))? {
            player.get_cache(cx)?.remove(cx, Some("gt_q2"))?;
        }
        Ok(())
    }
    pub async fn shipyard_password_menu2(&self, cx: &Cx, player: Player, worker: Option<Npc>) -> Result<()> {
        let menu: i32 = multi_player_strs(cx, player, &["lo", "lu", "le"]).await?;
        if menu == 0 {
            self.shipyard_password_menu3(cx, player, worker).await?;
        } else if menu == 1 {
            if (!player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q2"))?)
                && player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q1"))?
            {
                player.get_cache(cx)?.store(cx, Some("gt_shipyard_q2"), true)?;
            }
            self.shipyard_password_menu3(cx, player, worker).await?;
        } else if menu == 2 {
            self.shipyard_password_menu3(cx, player, worker).await?;
        }
        Ok(())
    }
    pub async fn wrong_shipyard_password(&self, cx: &Cx, player: Player, worker: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), worker, &["you have no idea"]).await?;
        nn(&worker)?.set_chasing(cx, Some(player))?;
        /* Remove the cache if they fail on the third question **/
        if player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q1"))? {
            player.get_cache(cx)?.remove(cx, Some("gt_shipyard_q1"))?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q2"))? {
            player.get_cache(cx)?.remove(cx, Some("gt_shipyard_q2"))?;
        }
        Ok(())
    }
    pub async fn shipyard_password_menu3(&self, cx: &Cx, player: Player, worker: Option<Npc>) -> Result<()> {
        let menu: i32 = multi_player_strs(cx, player, &["mon", "min", "men"]).await?;
        if menu == 0 {
            self.wrong_shipyard_password(cx, player, worker).await?;
        } else if menu == 1 {
            if player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q1"))?
                && player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q2"))?
            {
                // remove to keep efficiency in cache.
                player.get_cache(cx)?.remove(cx, Some("gt_q1"))?;
                player.get_cache(cx)?.remove(cx, Some("gt_q2"))?;
                //continue
                say(cx, Some(player), worker, &["ka lu min"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    worker,
                    &["i'm sorry to have kept you", "but obviously high security is essential"],
                )
                .await?;
                player.teleport(cx, 402, 760)?;
                player.message(cx, Some("the worker opens the gate"))?;
                player.message(cx, Some("you walk through"))?;
                npcsay(
                    cx,
                    Some(player),
                    worker,
                    &[
                        "you'll need to speak to the foreman",
                        "he's on the pier, it'll give you a chance..",
                        "...to see the fleet",
                    ],
                )
                .await?;
            }
        } else if menu == 2 {
            self.wrong_shipyard_password(cx, player, worker).await?;
        }
        Ok(())
    }
    pub fn strange_translation_box(&self, cx: &Cx, player: Player) -> Result<()> {
        action_sender::send_box(cx, Some(player), &"@yel@x@red@z@yel@ql@red@:v@yel@ha @red@za@yel@:v@red@ql@yel@::: @red@h:@yel@xa@red@lat@yel@x @red@vo@yel@xa@red@ha@yel@qa@red@sol @yel@sol@red@:::@yel@:v@red@va% %@yel@qa@red@:v@yel@::@red@::: @yel@x@red@z@yel@ql@red@:v@yel@ha @red@qe@yel@:v@red@ha @yel@qe@red@:v@yel@za@red@ho@yel@ha@red@xa@yel@:v @red@qi@yel@ho@red@za@yel@vo% %@red@qe@yel@:v@red@za@yel@ho@red@ha@yel@xa@red@:v @yel@qi@red@ho@yel@za@red@vo@yel@sol @red@h:@yel@xa@red@va@yel@va @red@vo@yel@xa@red@va@yel@va @yel@lat@red@qi@yel@:::@red@:::".to_string(), true)?;
        Ok(())
    }
}
impl QuestInterface for GrandTree {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::GRAND_TREE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Grand tree (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.grand_tree.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("well done you have completed the grand tree quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.grand_tree.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            Ok(())
        })
    }
}
impl AttackNpcTrigger for GrandTree {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::CHARLIE.id())
            || ((n.get_id(cx)? == NpcId::SHIPYARD_FOREMAN_HUT.id())
                && (player.get_quest_stage_quest_interface(cx, self.rc())? == 10)));
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::CHARLIE.id() {
                player.message(cx, Some("you can't attack through the bars"))?;
            } else if (affectedmob.get_id(cx)? == NpcId::SHIPYARD_FOREMAN_HUT.id())
                && (player.get_quest_stage_quest_interface(cx, self.rc())? == 10)
            {
                player.message(cx, Some("the forman is too busy to talk"))?;
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for GrandTree {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::SHIPYARD_FOREMAN_HUT.id()) || (n.get_id(cx)? == NpcId::BLACK_DEMON_GRANDTREE.id())
        );
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SHIPYARD_FOREMAN_HUT.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 9 {
                    mes(cx, &["you kill the foreman"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["inside his pocket you find an invoice.."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it seems to be an order for timber"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::INVOICE.id(), 1)?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 10)?;
                }
            } else if n.get_id(cx)? == NpcId::BLACK_DEMON_GRANDTREE.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 14 {
                    mes(cx, &["the beast slumps to the floor"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["glough has fled"])?;
                    delay(cx, 3).await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 15)?;
                    let flee_glough: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GLOUGH_UNDERGROUND.id(), 15)?;
                    if flee_glough.is_some() {
                        nn(&flee_glough)?.remove(cx)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for GrandTree {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                GrandTree::GLOUGHS_CUPBOARD_OPEN,
                GrandTree::GLOUGHS_CUPBOARD_CLOSED,
                GrandTree::TREE_LADDER_UP,
                GrandTree::TREE_LADDER_DOWN,
                GrandTree::SHIPYARD_GATE,
                GrandTree::GLOUGH_CHEST_CLOSED,
                GrandTree::WATCH_TOWER_UP,
                GrandTree::WATCH_TOWER_DOWN,
                GrandTree::WATCH_TOWER_STONE_STAND,
                GrandTree::ROOT_ONE,
                GrandTree::ROOT_TWO,
                GrandTree::ROOT_THREE,
                GrandTree::PUSH_ROOT,
                GrandTree::PUSH_ROOT_BACK,
            ]),
            obj.get_id(cx)?,
        )? || ((obj.get_id(cx)? == GrandTree::STRONGHOLD_GATE)
            && (player.get_quest_stage_quest_interface(cx, self.rc())? == 0)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == GrandTree::GLOUGHS_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == GrandTree::GLOUGHS_CUPBOARD_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, GrandTree::GLOUGHS_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, GrandTree::GLOUGHS_CUPBOARD_CLOSED)?;
                } else {
                    mes(cx, &["you search the cupboard"])?;
                    delay(cx, 3).await?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 6 {
                        mes(cx, &["inside you find glough's journal"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::GLOUGHS_JOURNAL.id(), 1)?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 7)?;
                    } else {
                        mes(cx, &["but find nothing of interest"])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if obj.get_id(cx)? == GrandTree::TREE_LADDER_UP {
                player.message(cx, Some("you climb up the ladder"))?;
                player.teleport_i32_i32_bool(cx, 417, 2994, false)?;
            } else if obj.get_id(cx)? == GrandTree::TREE_LADDER_DOWN {
                player.message(cx, Some("you climb down the ladder"))?;
                player.teleport_i32_i32_bool(cx, 415, 2051, false)?;
            } else if obj.get_id(cx)? == GrandTree::SHIPYARD_GATE {
                if player.get_y(cx)? >= 762 {
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 8)
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? <= 9)
                    {
                        mes(cx, &["the gate is locked"])?;
                        delay(cx, 3).await?;
                        let worker: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::SHIPYARD_WORKER_ENTRANCE.id(), 5)?;
                        //Continue
                        if worker.is_some() {
                            npcsay(cx, Some(player), worker, &["hey you, what are you up to?"]).await?;
                            say(cx, Some(player), worker, &["i'm trying to open the gate"]).await?;
                            npcsay(cx, Some(player), worker, &["i can see that, but why?"]).await?;
                            let options: List<String> = List::new();
                            let option_check_working: String =
                                "i've come to check that you're working safley".to_string();
                            options.add(option_check_working.clone());
                            let option_quest: String = "glough sent me".to_string();
                            if player.get_quest_stage_quest_interface(cx, self.rc())? == 8 {
                                options.add(option_quest.clone());
                            }
                            let option_just_looking: String = "i just fancied looking around".to_string();
                            options.add(option_just_looking.clone());
                            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                            let option: i32 =
                                multi(cx, player, worker, &options.to_array_into(&final_options).to_vec()).await?;
                            if option == (-1) {
                                return Ok(());
                            }
                            if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_check_working) {
                                npcsay(cx, Some(player), worker, &["what business is that of yours?"]).await?;
                                say(cx, Some(player), worker, &["as a runescape resident i have a right to know"])
                                    .await?;
                                npcsay(cx, Some(player), worker, &["get out of here before you get a beating"]).await?;
                                say(cx, Some(player), worker, &["that's not very friendly"]).await?;
                                npcsay(cx, Some(player), worker, &["right, i'll show you friendly"]).await?;
                                nn(&worker)?.set_chasing(cx, Some(player))?;
                            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_quest) {
                                npcsay(cx, Some(player), worker, &["hmm, really, what for?"]).await?;
                                say(cx, Some(player), worker, &["your wasting my time, take me to your superior"])
                                    .await?;
                                npcsay(cx, Some(player), worker, &["ok, i can let you in but i need the password"])
                                    .await?;
                                let menu: i32 = multi_player_strs(cx, player, &["Ka", "ko", "ke"]).await?;
                                if menu == 0 {
                                    if !player.get_cache(cx)?.has_key(cx, Some("gt_shipyard_q1"))? {
                                        player.get_cache(cx)?.store(cx, Some("gt_shipyard_q1"), true)?;
                                    }
                                    self.shipyard_password_menu2(cx, player, worker).await?;
                                } else if menu == 1 {
                                    self.shipyard_password_menu2(cx, player, worker).await?;
                                } else if menu == 2 {
                                    self.shipyard_password_menu2(cx, player, worker).await?;
                                }
                            } else if fastrsc_java::string::equals_ignore_case(
                                &options.get(option)?,
                                &option_just_looking,
                            ) {
                                npcsay(cx, Some(player), worker, &["this isn't a museum", "leave now"]).await?;
                                say(cx, Some(player), worker, &["i'll leave when i choose"]).await?;
                                npcsay(cx, Some(player), worker, &["we'll see"]).await?;
                                nn(&worker)?.set_chasing(cx, Some(player))?;
                            }
                        } else {
                            mes(cx, &["the gate is locked"])?;
                            delay(cx, 3).await?;
                        }
                    } else {
                        mes(cx, &["the gate is locked"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    player.message(cx, Some("you open the gate"))?;
                    player.message(cx, Some("and walk through"))?;
                    do_gate(cx, player, obj, 623).await?;
                    player.teleport(cx, 401, 763)?;
                }
            } else if obj.get_id(cx)? == GrandTree::STRONGHOLD_GATE {
                if (player.get_y(cx)? <= 531) || (player.get_quest_stage_quest_interface(cx, self.rc())? != 0) {
                    do_gate(cx, player, obj, 181).await?;
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("helped_femi"))? {
                        do_gate(cx, player, obj, 181).await?;
                    } else {
                        let femi: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::FEMI.id(), 10)?;
                        if femi.is_some() {
                            npcsay(cx, Some(player), femi, &["hello there"]).await?;
                            say(cx, Some(player), femi, &["hi"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                femi,
                                &["could you help me lift this barrel", "it's really heavy"],
                            )
                            .await?;
                            let menu: i32 = multi(cx, player, femi, &["sorry i'm a bit busy", "ok then"]).await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), femi, &["oh, ok, i'll do it myself"]).await?;
                                player.get_cache(cx)?.store(cx, Some("helped_femi"), false)?;
                            } else if menu == 1 {
                                npcsay(cx, Some(player), femi, &["thanks traveller"]).await?;
                                mes(cx, &["you help the gnome lift the barrel"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["it's very heavy and quite hard work"])?;
                                delay(cx, 3).await?;
                                npcsay(cx, Some(player), femi, &["thanks again friend"]).await?;
                                player.get_cache(cx)?.store(cx, Some("helped_femi"), true)?;
                            }
                        } else {
                            player.message(cx, Some("the little gnome is busy at the moment"))?;
                        }
                    }
                }
            } else if obj.get_id(cx)? == GrandTree::GLOUGH_CHEST_CLOSED {
                mes(cx, &["the chest is locked..."])?;
                delay(cx, 3).await?;
                mes(cx, &["...you need a key"])?;
                delay(cx, 3).await?;
            } else if obj.get_id(cx)? == GrandTree::WATCH_TOWER_UP {
                if (nn(&config(cx)?)?.want_fatigue(cx)? && (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1))
                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                {
                    player.message(cx, Some("you are too tired to climb up the tower"))?;
                } else if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? >= 25 {
                    player.message(cx, Some("you jump up and grab hold of the platform"))?;
                    player.teleport(cx, 710, 2364)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    delay(cx, 5).await?;
                    player.message(cx, Some("and pull yourself up"))?;
                } else {
                    player.message(cx, Some("You need an agility level of 25 to climb up the platform"))?;
                }
            } else if obj.get_id(cx)? == GrandTree::WATCH_TOWER_DOWN {
                mes(cx, &["you climb down the tower"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 712, 1420)?;
                mes(cx, &["and drop to the platform below"])?;
                delay(cx, 3).await?;
            } else {
                // 711  3306 me.
                // 709 3306 glough.
                if obj.get_id(cx)? == GrandTree::WATCH_TOWER_STONE_STAND {
                    if ((player.get_quest_stage_quest_interface(cx, self.rc())? == 15)
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == 16))
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    {
                        mes(cx, &["you squeeze down the inner of the tree trunk"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you drop out of the bottom onto a mud floor"])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 711, 3306)?;
                        return Ok(());
                    }
                    mes(cx, &["you push down on the pillar"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you feel it shift downwards slightly"))?;
                    delay(cx, 4).await?;
                    if (((player.get_cache(cx)?.has_key(cx, Some("pebble_1"))?
                        && player.get_cache(cx)?.has_key(cx, Some("pebble_2"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("pebble_3"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("pebble_4"))?)
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == 14)
                    {
                        if player.get_cache(cx)?.has_key(cx, Some("pebble_1"))? {
                            player.get_cache(cx)?.remove(cx, Some("pebble_1"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("pebble_2"))? {
                            player.get_cache(cx)?.remove(cx, Some("pebble_2"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("pebble_3"))? {
                            player.get_cache(cx)?.remove(cx, Some("pebble_3"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("pebble_4"))? {
                            player.get_cache(cx)?.remove(cx, Some("pebble_4"))?;
                        }
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 13 {
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 14)?;
                        }
                        player.message(cx, Some("the pillar shifts back revealing a ladder"))?;
                        delay(cx, 4).await?;
                        mes(cx, &["it seems to lead down through the tree trunk"])?;
                        delay(cx, 3).await?;
                        let menu: i32 = multi_player_strs(cx, player, &["climb down", "come back later"]).await?;
                        if menu == 0 {
                            mes(cx, &["you squeeze down the inner of the tree trunk"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you drop out of the bottom onto a mud floor"])?;
                            delay(cx, 3).await?;
                            player.teleport(cx, 711, 3306)?;
                            mes(cx, &["around you, you can see piles of strange looking rocks"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you here the sound of small footsteps coming from the darkness"])?;
                            delay(cx, 3).await?;
                            //glough despawns in almost 1 minute
                            let n: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::GLOUGH_UNDERGROUND.id(),
                                709,
                                3306,
                                TimeUnit::SECONDS.to_millis(cx, 63)? as i32,
                            )?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "you really are becoming a headache",
                                    "well, at least now you can die knowing you were right",
                                    "it will save me having to hunt you down",
                                    "like all the over human filth of runescape",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), n, &["you're crazy glough"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "i'm angry, you think you're so special",
                                    "well, soon you'll see, the gnome's are ready to fight",
                                    "in three weeks this tree will be dead wood",
                                    "in ten weeks it will be 30 battleships",
                                    "ready to finally rid the world of the disease called humanity",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), n, &["what makes you think i'll let you get away with it?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "ha, do you think i would challange you humans alone",
                                    "fool.....meet my little friend",
                                ],
                            )
                            .await?;
                            mes(cx, &["from the darkness you hear a deep growl"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["and the sound of heavy footsteps"])?;
                            delay(cx, 3).await?;
                            let demon: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::BLACK_DEMON_GRANDTREE.id(),
                                709,
                                3306,
                                TimeUnit::SECONDS.to_millis(cx, 250)? as i32,
                            )?;
                            if demon.is_some() {
                                npc_yell(cx, player, demon, &["grrrrr"])?;
                                nn(&demon)?.set_chasing(cx, Some(player))?;
                            }
                        } else if menu == 1 {
                            player.message(cx, Some("you decide to come back later"))?;
                        }
                    } else {
                        player.message(cx, Some("you here some noise below the pillar..."))?;
                        player.message(cx, Some("...but nothing seems to happen"))?;
                    }
                } else if ((obj.get_id(cx)? == GrandTree::ROOT_ONE) || (obj.get_id(cx)? == GrandTree::ROOT_TWO))
                    || (obj.get_id(cx)? == GrandTree::ROOT_THREE)
                {
                    mes(cx, &["you search the root..."])?;
                    delay(cx, 3).await?;
                    if obj.get_id(cx)? == GrandTree::ROOT_THREE {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 16 {
                            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DACONIA_ROCK.id(), None)? {
                                mes(cx, &["and find a small glowing rock"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::DACONIA_ROCK.id(), 1)?;
                            } else {
                                mes(cx, &["but find nothing"])?;
                                delay(cx, 3).await?;
                            }
                        } else {
                            mes(cx, &["...but find nothing"])?;
                            delay(cx, 3).await?;
                        }
                    } else {
                        mes(cx, &["...but find nothing"])?;
                        delay(cx, 3).await?;
                    }
                } else if (obj.get_id(cx)? == GrandTree::PUSH_ROOT) || (obj.get_id(cx)? == GrandTree::PUSH_ROOT_BACK) {
                    // ACCESS TO GNOME MINE
                    mes(cx, &["you push the roots"])?;
                    delay(cx, 3).await?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        mes(cx, &["they wrap around your arms"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("and drag you deeper forwards"))?;
                        if obj.get_id(cx)? == GrandTree::PUSH_ROOT_BACK {
                            player.teleport(cx, 700, 3280)?;
                        } else {
                            player.teleport(cx, 701, 3278)?;
                        }
                    } else {
                        mes(cx, &["they don't seem to mind"])?;
                        delay(cx, 3).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GrandTree {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::KING_NARNODE_SHAREEN.id(),
                NpcId::KING_NARNODE_SHAREEN_UNDERGROUND.id(),
                NpcId::HAZELMERE.id(),
                NpcId::GLOUGH.id(),
                NpcId::CHARLIE.id(),
                NpcId::SHIPYARD_WORKER_WHITE.id(),
                NpcId::SHIPYARD_WORKER_BLACK.id(),
                NpcId::SHIPYARD_FOREMAN.id(),
                NpcId::SHIPYARD_FOREMAN_HUT.id(),
                NpcId::FEMI.id(),
                NpcId::FEMI_STRONGHOLD.id(),
                NpcId::ANITA.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, mut n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KING_NARNODE_SHAREEN.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello traveller, i'm king shareem, welcome", "it's nice to see an outsider"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["it seems to be quite a busy settlement"]).await?;
                        npcsay(cx, Some(player), Some(n), &["for now it is, thankfully"]).await?;
                        player.message(cx, Some("King shareem seems troubled"))?;
                        let option: i32 =
                            multi(cx, player, Some(n), &["you seem worried, what's wrong?", "well, i'll be on my way"])
                                .await?;
                        if option == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["adventurer, can i speak to you in the strictest confidence"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["of course narnode"]).await?;
                            npcsay(cx, Some(player), Some(n), &["not here, follow me"]).await?;
                            player
                                .message(cx, Some("king shareem bends down and places his hands on the stone tile"))?;
                            mes(cx, &["you here a creak as he turns the tile clockwise"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the tile slides away, revealing a small tunnel"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you follow king shareem down"])?;
                            delay(cx, 3).await?;
                            teleport(cx, player, 703, 3284)?;
                            n = nn(&ifnearvisnpc(cx, Some(player), NpcId::KING_NARNODE_SHAREEN_UNDERGROUND.id(), 15)?)?;
                            if true {
                                say(cx, Some(player), Some(n), &["so what is this place?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["these my friend, are the foundations of the stronghold"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["they just look like roots"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "not any roots traveller",
                                        "these were conjured in the past age by gnome mages",
                                        "since then, they have grown into our mighty stronghold",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["impressive, but what exactly is the problem?"])
                                    .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "in the last two months our tree guardians have reported...",
                                        "...continuing deterioration of the grand trees health",
                                        "i've never seen this before, it could mean the end for all of us",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["you mean the tree is ill"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "in a magical sense yes",
                                        "would you be willing to help us discover the cause of this illness",
                                    ],
                                )
                                .await?;
                                let op: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["i'm sorry i don't want to get involved", "i'd be happy to help"],
                                )
                                .await?;
                                if op == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["i understand traveller", "please keep this to yourself"],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["of course"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["i'll show you the way back up"]).await?;
                                    player.message(cx, Some("you follow king shareem up the ladder"))?;
                                    player.teleport(cx, 415, 163)?;
                                } else if op == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "thank guthix for you arrival",
                                            "the first task is to find out what's killing my tree",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["have you any ideas?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "my top tree guardian, glough, believes it's human sabotage",
                                            "i'm not so sure",
                                            "the only way to really know, is to talk to Hazelmere",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["who's hazelmere?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "a once all powerful mage who created the grand tree",
                                            "one of the only survivors of the old age",
                                            "take this bark sample to him, he should be able to help",
                                            "the mage only talks in the old tongue, you'll need this",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["what is it?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "a translation book, translate carefully, his words may save us all",
                                            "you'll find his dwellings high upon a towering hill..",
                                            "..on a island south of the khazard fight arena",
                                        ],
                                    )
                                    .await?;
                                    player.message(cx, Some("king shareem gives you a book and a bark sample"))?;
                                    give(cx, Some(player), ItemId::TREE_GNOME_TRANSLATION.id(), 1)?;
                                    give(cx, Some(player), ItemId::BARK_SAMPLE.id(), 1)?;
                                    npcsay(cx, Some(player), Some(n), &["i'll show you the way back up"]).await?;
                                    player.message(cx, Some("you follow king shareem up the ladder"))?;
                                    teleport(cx, player, 415, 163)?;
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                                }
                            }
                        } else if option == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["ok then, enjoy your stay with us", "there's many shops and sights to see"],
                            )
                            .await?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello king shareem"]).await?;
                        npcsay(cx, Some(player), Some(n), &["traveller, you've returned", "any word from hazelmere?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["not yet i'm afraid"]).await?;
                        if (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TREE_GNOME_TRANSLATION.id(),
                            Some(false),
                        )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::BARK_SAMPLE.id(),
                            Some(false),
                        )?) {
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BARK_SAMPLE.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["but i've lost the bark sample"]).await?;
                                npcsay(cx, Some(player), Some(n), &["here take another and try to hang on to it"])
                                    .await?;
                                player.message(cx, Some("king shareem gives you another bark sample"))?;
                                give(cx, Some(player), ItemId::BARK_SAMPLE.id(), 1)?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::TREE_GNOME_TRANSLATION.id(),
                                Some(false),
                            )? {
                                say(cx, Some(player), Some(n), &["but i've lost the book you gave me"]).await?;
                                npcsay(cx, Some(player), Some(n), &["don't worry i have more", "here you go"]).await?;
                                player.message(cx, Some("king shareem gives you a translation book"))?;
                                give(cx, Some(player), ItemId::TREE_GNOME_TRANSLATION.id(), 1)?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hazalmere lives on a island just south of the fight arena",
                                    "give him the sample and translate his reply",
                                    "i just hope he can help in our hour of need",
                                ],
                            )
                            .await?;
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello again king shareem"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello traveller, did you speak to hazelmere?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["yes, i managed to find him"]).await?;
                        npcsay(cx, Some(player), Some(n), &["and do you know what he said?"]).await?;
                        let menu: i32 = multi(cx, player, Some(n), &["i think so", "no, i need to go back"]).await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["so what did he say?"]).await?;
                            let qmenu: i32 = multi_player_strs(
                                cx,
                                player,
                                &[
                                    "hello there traveller",
                                    "king shareem must be stopped",
                                    "praise to the great zamorak",
                                    "have you any bread",
                                    "none of the above",
                                ],
                            )
                            .await?;
                            if qmenu == 0 {
                                self.question_menu2(cx, player, n).await?;
                            } else if qmenu == 1 {
                                self.question_menu2(cx, player, n).await?;
                            } else if qmenu == 2 {
                                self.question_menu2(cx, player, n).await?;
                            } else if qmenu == 3 {
                                self.question_menu2(cx, player, n).await?;
                            } else if qmenu == 4 {
                                if !player.get_cache(cx)?.has_key(cx, Some("gt_q1"))? {
                                    player.get_cache(cx)?.store(cx, Some("gt_q1"), true)?;
                                }
                                self.question_menu2(cx, player, n).await?;
                            }
                        } else if menu == 1 {
                            if (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::TREE_GNOME_TRANSLATION.id(),
                                Some(false),
                            )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BARK_SAMPLE.id(),
                                Some(false),
                            )?) {
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::BARK_SAMPLE.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), Some(n), &["but i've lost the bark sample"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["here take another and try to hang on to it"])
                                        .await?;
                                    player.message(cx, Some("king shareem gives you another bark sample"))?;
                                    give(cx, Some(player), ItemId::BARK_SAMPLE.id(), 1)?;
                                }
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::TREE_GNOME_TRANSLATION.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), Some(n), &["but i've lost the book you gave me"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["don't worry i have more", "here you go"])
                                        .await?;
                                    player.message(cx, Some("king shareem gives you a translation book"))?;
                                    give(cx, Some(player), ItemId::TREE_GNOME_TRANSLATION.id(), 1)?;
                                }
                            }
                            npcsay(cx, Some(player), Some(n), &["time is of the essence adventurer"]).await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello narnode"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello traveller, did you speak to glough?"]).await?;
                        say(cx, Some(player), Some(n), &["not yet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["ok, he lives just in front of the grand tree", "let me know once you've spoken to him"],
                        )
                        .await?;
                    }
                    4 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello king shareem", "have you any news on the daconia stones?"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "it's ok traveller, thank's to glough",
                                "he found a human sneaking around...",
                                "...with three daconia stones in his satchel",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i'm amazed that you retrieved them so easily"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "yes, glough must really know what he's doing",
                                "the human has been detained until we know who's involved",
                                "maybe glough was right, maybe humans are invading",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i doubt it, can i speak to the prisoner"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "certainly, he's on the top level of the grand tree",
                                "be careful up there, it's a long way down",
                            ],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["hi narnode"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello traveller",
                                "if you wish to talk to the prisoner",
                                "go to the top tree level",
                                "you'll find him there",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["thanks"]).await?;
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["king shareem"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello adventurer, so did you speak to the culprit?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["yes i did and something's not right"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["the prisoner claims he was paid by glough to get the stones"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that's an absurd story, he's just trying to save himself",
                                "since glough's wife died he has been a little strange",
                                "but he would never wrongly imprison someone",
                                "now the culprit's locked up we can all relax",
                                "it's sad but i think glough was right",
                                "humans are planning to invade and wipe us tree gnomes out",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["but why?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "who knows? but you may have to leave soon adventurer",
                                "i trust you, but the local gnomes are getting paranoid",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's a shame"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hopefully i can keep my people calm, we'll see"]).await?;
                    }
                    7 => {
                        say(cx, Some(player), Some(n), &["king shareem, i'm concerned about glough"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "why, don't worry yourself about him",
                                "now the culprit has been caught...",
                                "..i'm sure glough's resentment of humans will die away",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i'm not so sure"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["he just has an active imagination", "if your really concerned, speak to him"],
                        )
                        .await?;
                    }
                    8 | 9 => {
                        say(cx, Some(player), Some(n), &["hello narnode"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "traveller, haven't you heard",
                                "glough has set a warrant for your arrest",
                                "he has guards at the exit",
                                "i shouldn't have told you this",
                                "but i can see your a good person",
                                "please take the glider and leave before it's too late",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["all the best narnode"]).await?;
                    }
                    10 => {
                        say(cx, Some(player), Some(n), &["king shareem,i need to talk"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "traveller, what are you doing here?",
                                "the stronghold has been put on full alert",
                                "it's not safe for you here",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "narnode, i believe glough is killing the trees",
                                "in order to make a mass fleet of warships",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["that's an absurd accusation"]).await?;
                        say(cx, Some(player), Some(n), &["his hatred for humanity is stronger than you know"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that's enough traveller, you sound as paranoid as him",
                                "traveller please leave",
                                "it's bad enough having one human locked up",
                            ],
                        )
                        .await?;
                    }
                    11 => {
                        say(cx, Some(player), Some(n), &["hello narnode"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["please traveller, if the gnomes see me talking to you", "they'll revolt against me"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's crazy"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "glough's scared the whole town",
                                "he expects the humans to attack any day",
                                "he's even began to recuit hundreds of gnome soldiers",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["don't you understand he's creating his own army"]).await?;
                        npcsay(cx, Some(player), Some(n), &["please traveller, just leave before it's too late"])
                            .await?;
                    }
                    12 => {
                        say(cx, Some(player), Some(n), &["hi narnode, did you think about what i said?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "look, if you're right about glough i would have him arrested",
                                "but there's no reason for me to think he's lying",
                            ],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GLOUGHS_NOTES.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["look, i found this at glough's home"]).await?;
                            mes(cx, &["you give the king the strategic notes"])?;
                            delay(cx, 3).await?;
                            // The notes may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::GLOUGHS_NOTES.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "hmmm, these are interesting",
                                    "but it's not proof, any one could have made these",
                                    "traveller, i understand your concern",
                                    "i had guards search glough's house",
                                    "but they found nothing suspicious",
                                    "just these old pebbles",
                                ],
                            )
                            .await?;
                            mes(cx, &["narnode gives you four old pebbles"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::PEBBLE_3.id(), 1)?;
                            give(cx, Some(player), ItemId::PEBBLE_2.id(), 1)?;
                            give(cx, Some(player), ItemId::PEBBLE_4.id(), 1)?;
                            give(cx, Some(player), ItemId::PEBBLE_1.id(), 1)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "on the other hand, if glough's right about the humans",
                                    "we will need an army of gnomes to protect ourselves",
                                    "so i've decided to allow glough to raise a mighty gnome army",
                                    "the grand tree's still slowly dying, if it is human sabotage",
                                    "we must respond",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 13)?;
                        }
                    }
                    13 => {
                        say(cx, Some(player), Some(n), &["hello again narnode"]).await?;
                        npcsay(cx, Some(player), Some(n), &["please traveller, take my advice and leave"]).await?;
                        if (((!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_3.id(),
                            Some(false),
                        )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_2.id(),
                            Some(false),
                        )?)) || (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_4.id(),
                            Some(false),
                        )?)) || (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_1.id(),
                            Some(false),
                        )?) {
                            say(cx, Some(player), Some(n), &["have you any more of those pebbles"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well, yes as it goes, why?"]).await?;
                            say(cx, Some(player), Some(n), &["i lost some"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["here take these, i don't see how it will help though"],
                            )
                            .await?;
                            mes(cx, &["narnode replaces your lost pebbles"])?;
                            delay(cx, 3).await?;
                            if player.get_cache(cx)?.has_key(cx, Some("pebble_1"))? {
                                player.get_cache(cx)?.remove(cx, Some("pebble_1"))?;
                            }
                            if player.get_cache(cx)?.has_key(cx, Some("pebble_2"))? {
                                player.get_cache(cx)?.remove(cx, Some("pebble_2"))?;
                            }
                            if player.get_cache(cx)?.has_key(cx, Some("pebble_3"))? {
                                player.get_cache(cx)?.remove(cx, Some("pebble_3"))?;
                            }
                            if player.get_cache(cx)?.has_key(cx, Some("pebble_4"))? {
                                player.get_cache(cx)?.remove(cx, Some("pebble_4"))?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PEBBLE_3.id(), Some(false))? {
                                give(cx, Some(player), ItemId::PEBBLE_3.id(), 1)?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PEBBLE_2.id(), Some(false))? {
                                give(cx, Some(player), ItemId::PEBBLE_2.id(), 1)?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PEBBLE_4.id(), Some(false))? {
                                give(cx, Some(player), ItemId::PEBBLE_4.id(), 1)?;
                            }
                            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PEBBLE_1.id(), Some(false))? {
                                give(cx, Some(player), ItemId::PEBBLE_1.id(), 1)?;
                            }
                        } else if ((player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_3.id(),
                            Some(false),
                        )? && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_2.id(),
                            Some(false),
                        )?) && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_4.id(),
                            Some(false),
                        )?) && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PEBBLE_1.id(),
                            Some(false),
                        )? {
                            npcsay(cx, Some(player), Some(n), &["it's not safe for you here"]).await?;
                        }
                    }
                    14 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["narnode, it's true about glough i tell you", "he's planning to take over runescape"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i'm sorry traveller but it's just not realistic",
                                "how could glough- even with a gnome army- take over?",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[if nn(&data_conversions::get_random(cx)?)?.next_boolean(cx)? {
                                Some("he plans to make a fleet of warships from the grand trees' wood".to_string())
                            } else {
                                Some("he plans to make a fleet of warships from the grand tree's wood".to_string())
                            }],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that's enough traveller, i've no time for make believe",
                                "the tree's still dying, i must get to the truth of this",
                            ],
                        )
                        .await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello narnode"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello again adventurer", "how are you?"]).await?;
                        say(cx, Some(player), Some(n), &["i'm good thanks, how's the tree?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["better than ever, thanks for asking"]).await?;
                        if nn(&config(cx)?)?.can_retrieve_post_quest_items(cx)?
                            && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::TREE_GNOME_TRANSLATION.id(),
                                Some(false),
                            )?)
                        {
                            say(cx, Some(player), Some(n), &["i've lost the book you gave me"]).await?;
                            npcsay(cx, Some(player), Some(n), &["don't worry i have more", "here you go"]).await?;
                            player.message(cx, Some("king shareem gives you a translation book"))?;
                            give(cx, Some(player), ItemId::TREE_GNOME_TRANSLATION.id(), 1)?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::HAZELMERE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        mes(cx, &["the mage mumbles in an ancient tounge"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you can't understand a word"])?;
                        delay(cx, 3).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARK_SAMPLE.id(), Some(false))? {
                            mes(cx, &["you give the mage the bark sample"])?;
                            delay(cx, 3).await?;
                            // The bark sample may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::BARK_SAMPLE.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            mes(cx, &["the mage speaks in a strange ancient tongue"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["he says...."])?;
                            delay(cx, 3).await?;
                            self.strange_translation_box(cx, player)?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                        } else {
                            mes(cx, &["the mage mumbles in an ancient tounge"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you can't understand a word"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["you need to give him the bark sample"])?;
                            delay(cx, 3).await?;
                        }
                    }
                    2 => {
                        mes(cx, &["the mage speaks in a strange ancient tongue"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["he says...."])?;
                        delay(cx, 3).await?;
                        self.strange_translation_box(cx, player)?;
                    }
                    3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | -1 => {
                        if nn(&config(cx)?)?.want_combat_odyssey(cx)? {
                            let current_tier: i32 = CombatOdyssey::get_current_tier(cx, player)?;
                            if (current_tier == 5) && CombatOdyssey::is_tier_completed(cx, player)? {
                                if CombatOdyssey::biggum_missing(cx).await? {
                                    return Ok(());
                                }
                                if player
                                    .get_carried_items(cx)?
                                    .has_catalog_id_i32(cx, ItemId::TREE_GNOME_TRANSLATION.id())?
                                {
                                    let new_tier: i32 = 6;
                                    CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                                    npcsay(cx, Some(player), Some(n), &["qaxahblat"]).await?;
                                    CombatOdyssey::give_rewards(cx, player, n).await?;
                                    npcsay(cx, Some(player), Some(n), &["voxavava latxxahaqasol"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &self
                                            .hazelmere_translate(
                                                cx,
                                                nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
                                                    .get_tier(cx, new_tier)?)?
                                                .get_tasks_and_counts(cx)?,
                                            )?
                                            .to_vec(),
                                    )
                                    .await?;
                                    npcsay(cx, Some(player), Some(n), &["xc:vzavo latho xasolva:vhaqe"]).await?;
                                    CombatOdyssey::biggum_say(
                                        cx,
                                        player,
                                        arr![
                                            Some("Biggum knows to keep enemies close".to_string()),
                                            Some("Biggum understand gnomespeak".to_string()),
                                        ],
                                    )
                                    .await?;
                                } else {
                                    mes(cx, &["The mage mumbles in an ancient tongue", "You can't understand a word"])?;
                                    delay(cx, 3).await?;
                                    say_player_str(
                                        cx,
                                        player,
                                        "I should probably get a tree gnome translation for this",
                                    )
                                    .await?;
                                }
                                return Ok(());
                            } else if (current_tier == 6) && CombatOdyssey::is_tier_completed(cx, player)? {
                                if CombatOdyssey::biggum_missing(cx).await? {
                                    return Ok(());
                                }
                                if player
                                    .get_carried_items(cx)?
                                    .has_catalog_id_i32(cx, ItemId::TREE_GNOME_TRANSLATION.id())?
                                {
                                    let new_tier: i32 = 7;
                                    CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                                    npcsay(cx, Some(player), Some(n), &["qaxahblat"]).await?;
                                    CombatOdyssey::give_rewards(cx, player, n).await?;
                                    npcsay(cx, Some(player), Some(n), &["hahoh voxavava"]).await?;
                                    let npcs_and_counts: Arr<Option<String>> =
                                        nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
                                            .get_tier(cx, new_tier)?)?
                                        .get_tasks_and_counts(cx)?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &self.hazelmere_translate(cx, npcs_and_counts.clone())?.to_vec(),
                                    )
                                    .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["qaho latho solxaqax::::qilat latx::: h::vqiqixahoqi"],
                                    )
                                    .await?;
                                    CombatOdyssey::biggum_say(cx, player, arr![Some("Human go kill".to_string()),])
                                        .await?;
                                    CombatOdyssey::biggum_say(cx, player, npcs_and_counts.clone()).await?;
                                    CombatOdyssey::biggum_say(
                                        cx,
                                        player,
                                        arr![Some("And then go see Sigbert adventure man".to_string()),],
                                    )
                                    .await?;
                                } else {
                                    mes(cx, &["The mage mumbles in an ancient tongue", "You can't understand a word"])?;
                                    delay(cx, 3).await?;
                                    say_player_str(
                                        cx,
                                        player,
                                        "I should probably get a tree gnome translation for this",
                                    )
                                    .await?;
                                }
                                return Ok(());
                            }
                        }
                        player.message(cx, Some("the mage mumbles in an ancient tounge"))?;
                        player.message(cx, Some("you can't understand a word"))?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GLOUGH.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 4 | 5 | 6 | 8 | 9 | 12 | 13 | 14 | 15 | 16 | -1 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you shouldn't be here human"]).await?;
                        say(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["the gnome stronghold is for gnomes alone"]).await?;
                        say(cx, Some(player), Some(n), &["surely not!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["we don't need you're sort around here"]).await?;
                        mes(cx, &["he doesn't seem very nice"])?;
                        delay(cx, 3).await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        mes(cx, &["the gnome is munching on a worm hole"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["can i help human, can't you see i'm eating?", "these are my favourite"],
                        )
                        .await?;
                        mes(cx, &["the gnome continues to eat"])?;
                        delay(cx, 3).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["the king asked me to inform you...", "that the daconia rocks have been taken"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["surley not!"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "apparently a human took them from hazelmere",
                                "he had a permission note with the king's seal",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["i should have known, the humans are going to invade"])
                            .await?;
                        say(cx, Some(player), Some(n), &["never"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["your type can't be trusted", "i'll take care of this, you go back to the king"],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                    }
                    7 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "glough, i don't know what you're up to...",
                                "...but i know you paid charlie to get those rocks",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["you're a fool human", "you have no idea whats going on"])
                            .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["i know the grand tree's dying", "and i think you're part of the reason"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["how dare you accuse me, i'm the head tree guardian", "guards...guards"],
                        )
                        .await?;
                        player.message(cx, Some("gnome guards hurry up the ladder"))?;
                        // 418, 2992
                        let gnome_guard: Option<Npc> = addnpc(
                            cx,
                            player.get_world(cx)?,
                            NpcId::GNOME_GUARD_PRISON.id(),
                            714,
                            1421,
                            TimeUnit::SECONDS.to_millis(cx, 12)? as i32,
                        )?;
                        npcsay(cx, Some(player), Some(n), &["take him away"]).await?;
                        player.face(cx, gnome_guard.map(Into::into))?;
                        nn(&gnome_guard)?.face(cx, Some(player.into()))?;
                        say(cx, Some(player), Some(n), &["what for?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["grand treason against his majesty king shareem", "this man is a human spy"],
                        )
                        .await?;
                        nn(&gnome_guard)?.remove(cx)?;
                        npcsay(cx, Some(player), Some(n), &["lock him up"]).await?;
                        mes(cx, &["the gnome guards take you to the top of the grand tree"])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 419, 2992)?;
                        delay(cx, 8).await?;
                        let jail_charlie: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CHARLIE.id(), 5)?;
                        if jail_charlie.is_some() {
                            npcsay(cx, Some(player), jail_charlie, &["so, they've got you as well"]).await?;
                            say(cx, Some(player), jail_charlie, &["it's glough, he's trying to cover something up"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                jail_charlie,
                                &[
                                    "i shouldn't tell you this adventurer",
                                    "but if you want to get to the bottom of this",
                                    "you should go and talk to the karamja foreman",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), jail_charlie, &["why?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                jail_charlie,
                                &[
                                    "glough sent me to karamja to meet him",
                                    "i delivered a large amount of gold",
                                    "for what i do not know",
                                    "but he may be able to tell you what glough's up to",
                                    "that's if you can get out of here",
                                    "you'll find him in a ship yard south of birmhaven",
                                    "be careful, if he discovers that you're not...",
                                    "...working for glough there'll be trouble",
                                    "the sea men use the pass word ka-lu-min",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), jail_charlie, &["thanks charlie"]).await?;
                            delay(cx, 8).await?;
                            let narnode: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::KING_NARNODE_SHAREEN.id(),
                                419,
                                2993,
                                TimeUnit::SECONDS.to_millis(cx, 36)? as i32,
                            )?;
                            npcsay(
                                cx,
                                Some(player),
                                narnode,
                                &[
                                    "adventurer please accept my apologies",
                                    "glough had no right to arrest you",
                                    "i just think he's scared of humans",
                                    "let me get you out of there",
                                ],
                            )
                            .await?;
                            mes(cx, &["king shareem opens the cage"])?;
                            delay(cx, 3).await?;
                            player.teleport(cx, 418, 2993)?;
                            say(
                                cx,
                                Some(player),
                                narnode,
                                &[
                                    "i don't think you can trust glough, narnode",
                                    "he seems to have a unatural hatred for humans",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                narnode,
                                &[
                                    "i know he can seem a little extreme at times",
                                    "but he's the best tree guardian i have",
                                    "he has however caused much fear towards humans",
                                    "i'm afraid he's placed guards on the front gate...",
                                    "...to stop you escaping",
                                    "let my glider pilot fly you away",
                                    "untill things calm down around here",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), narnode, &["well, if that's how you feel"]).await?;
                            nn(&narnode)?.remove(cx)?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 8)?;
                        }
                    }
                    10 => {
                        say(cx, Some(player), Some(n), &["I know what you're up to glough"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you have no idea human"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you may be able to make a fleet",
                                "but the tree gnomes will never follow you into battle",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "so, you know more than i thought, i'm impressed",
                                "the gnomes fear humanity more than any other race",
                                "i just need to give them a push in the right direction",
                                "there's nothing you can do traveller",
                                "leave before it's too late",
                                "soon all of runescape will feel the wrath of glough",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["king shareem won't allow it"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "the king's a fool and a coward, he'll soon bow to me",
                                "and you'll soon be back in that cage",
                            ],
                        )
                        .await?;
                    }
                    11 => {
                        say(cx, Some(player), Some(n), &["i'm going to stop you glough"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you're becoming quite annoying traveller"]).await?;
                        mes(cx, &["glough is searching his pockets"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["he seems very uptight"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["damn keys", "leave human, before i have you put in the cage"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::CHARLIE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 | 12 | 13 | 14 | 15 | 16 | -1 => {
                        player.message(cx, Some("the prisoner is in no mood to talk"))?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["tell me,why would you want to kill the grand tree?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["don't tell me, you just happened to be caught carrying daconia rocks!"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["all i know, is that i did what i was asked"]).await?;
                        say(cx, Some(player), Some(n), &["i don't understand?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "glough paid me to go see this gnome on a hill",
                                "i gave the gnome a letter glough gave me",
                                "and he gave me some rocks to give glough",
                                "i've been doing it for weeks, it's just this time..",
                                "...when i returned glough locked me up here",
                                "i just don't understand it",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["sounds like glough's hiding something"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i don't know what he's up to",
                                "but if you want to find out...",
                                "..you better search his home",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["ok, thanks charlie"]).await?;
                        npcsay(cx, Some(player), Some(n), &["good luck"]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 6)?;
                    }
                    6 | 7 => {
                        say(cx, Some(player), Some(n), &["hello charlie"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello adventurer, have you figured out what's going on?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["no idea"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["to get to the bottom of this you'll need to search glough's home"],
                        )
                        .await?;
                    }
                    8 | 9 => {
                        say(cx, Some(player), Some(n), &["i can't figure this out charlie"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "go and see a forman in west karamja",
                                "there's a shipyard there,you might find some clues",
                                "don't forget the password's ka-lu-min",
                                "if they realise that you're not working for glough...",
                                "...there'll be trouble",
                            ],
                        )
                        .await?;
                    }
                    10 | 11 => {
                        say(cx, Some(player), Some(n), &["how are you doing charlie"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i've been better"]).await?;
                        say(cx, Some(player), Some(n), &["glough has some plan to rule runescape"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i wouldn't put it past him, the gnome's crazy"]).await?;
                        say(cx, Some(player), Some(n), &["i need some proof to convince the king"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hmmm, you could be in luck",
                                "before glough had me locked up i heard him mention..",
                                "..that he'd left his chest lock keys at his girlfriends",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["where does she live?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["just west of the toad swamp"]).await?;
                        say(cx, Some(player), Some(n), &["okay, i'll see what i can find"]).await?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 10 {
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 11)?;
                        }
                    }
                    _ => {}
                }
            } else if (n.get_id(cx)? == NpcId::SHIPYARD_WORKER_WHITE.id())
                || (n.get_id(cx)? == NpcId::SHIPYARD_WORKER_BLACK.id())
            {
                let selected: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 14)?;
                let is_alternative: bool = n.get_id(cx)? == NpcId::SHIPYARD_WORKER_BLACK.id();
                say(cx, Some(player), Some(n), &["hello"]).await?;
                if selected == 0 {
                    npcsay(cx, Some(player), Some(n), &["ouch"]).await?;
                    say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i cut my finger", "do you have a bandage?"]).await?;
                    say(cx, Some(player), Some(n), &["i'm afraid not"]).await?;
                    npcsay(cx, Some(player), Some(n), &["that's ok, i'll use my shirt"]).await?;
                } else if selected == 1 {
                    say(cx, Some(player), Some(n), &["you look busy"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["we need double the men to get..", "...this order out on time"],
                    )
                    .await?;
                } else if selected == 2 {
                    npcsay(cx, Some(player), Some(n), &["hello matey"]).await?;
                    say(cx, Some(player), Some(n), &["how are you?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["tired"]).await?;
                    say(cx, Some(player), Some(n), &["you shouldn't work so hard"]).await?;
                } else if selected == 3 {
                    say(cx, Some(player), Some(n), &["what are you building?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["are you serious?"]).await?;
                    say(cx, Some(player), Some(n), &["of course not", "you're obviously building a boat"]).await?;
                } else if selected == 4 {
                    say(cx, Some(player), Some(n), &["looks like hard work"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i like to keep busy"]).await?;
                } else if selected == 5 {
                    npcsay(cx, Some(player), Some(n), &["no time to talk", "we've a fleet to build"]).await?;
                } else if selected == 6 {
                    say(cx, Some(player), Some(n), &["quite an impressive set up"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["it needs to be...", "..there's no other way to build a fleet of this size"],
                    )
                    .await?;
                } else if selected == 7 {
                    say(cx, Some(player), Some(n), &["quite a few ships you're building"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["this is just the start", "the completed fleet will be awesome"],
                    )
                    .await?;
                } else if selected == 8 {
                    say(cx, Some(player), Some(n), &["so where are you sailing?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                    say(cx, Some(player), Some(n), &["don't worry, just kidding!"]).await?;
                } else if selected == 9 {
                    say(cx, Some(player), Some(n), &["how are you?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["too busy to waste time gossiping"]).await?;
                    say(cx, Some(player), Some(n), &["touchy"]).await?;
                } else if selected == 10 {
                    npcsay(cx, Some(player), Some(n), &["can i help you"]).await?;
                    say(cx, Some(player), Some(n), &["i'm just looking around"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["well there's plenty of work to be done", "so if you don't mind..."],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["of course, sorry to have disturbed you"]).await?;
                } else if selected == 11 {
                    npcsay(cx, Some(player), Some(n), &["hello there", "are you too lazy to work as well"]).await?;
                    say(cx, Some(player), Some(n), &["something like that"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i'm just sun bathing"]).await?;
                } else if selected == 12 {
                    npcsay(cx, Some(player), Some(n), &["hello there"]).await?;
                    npcsay(cx, Some(player), Some(n), &["i haven't seen you before"]).await?;
                    say(cx, Some(player), Some(n), &["i'm new"]).await?;
                    npcsay(cx, Some(player), Some(n), &["well it's hard work, but the pay is good"]).await?;
                } else if selected == 13 {
                    npcsay(cx, Some(player), Some(n), &["what do you want?"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[if is_alternative {
                            Some("is that anyway to talk to your new superior?".to_string())
                        } else {
                            Some("is that any way to talk to your new superior?".to_string())
                        }],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["oh, i'm sorry, i didn't realise"]).await?;
                }
            } else if n.get_id(cx)? == NpcId::SHIPYARD_FOREMAN.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? >= 10 {
                    player.message(cx, Some("the forman is too busy to talk"))?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["hello, are you in charge?"]).await?;
                npcsay(cx, Some(player), Some(n), &["that's right, and you are?"]).await?;
                say(cx, Some(player), Some(n), &["glough sent me to check up on things"]).await?;
                npcsay(cx, Some(player), Some(n), &["is that right, glough sent a human"]).await?;
                say(cx, Some(player), Some(n), &["his gnomes were all busy"]).await?;
                npcsay(cx, Some(player), Some(n), &["ok, we had better go inside, follow me"]).await?;
                player.teleport(cx, 408, 753)?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 8 {
                    player.message(cx, Some("you follow the foreman into the wooden hut"))?;
                    let hut_foreman: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SHIPYARD_FOREMAN_HUT.id(), 4)?;
                    if hut_foreman.is_none() {
                        return Ok(());
                    }
                    npcsay(cx, Some(player), hut_foreman, &["so tell me again why you're here"]).await?;
                    say(cx, Some(player), hut_foreman, &["erm...glough sent me?"]).await?;
                    npcsay(cx, Some(player), hut_foreman, &["ok and how is glough..still with his wife?"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        hut_foreman,
                        &[
                            "yes, they're both getting on great",
                            "always arguing as usual",
                            "his wife is no longer with us",
                        ],
                    )
                    .await?;
                    if (menu == 0) || (menu == 1) {
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 9)?;
                        npcsay(
                            cx,
                            Some(player),
                            hut_foreman,
                            &["really...", "..that's strange, considering she died last year", "die imposter"],
                        )
                        .await?;
                        nn(&hut_foreman)?.set_chasing(cx, Some(player))?;
                    } else if menu == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            hut_foreman,
                            &[
                                "right answear, i have to watch out for imposters",
                                "if really know glough...",
                                "you know his favourite gnome dish",
                            ],
                        )
                        .await?;
                        let menu2: i32 = multi(
                            cx,
                            player,
                            hut_foreman,
                            &["he loves tangled toads legs", "he loves worm holes", "he loves choc bombs"],
                        )
                        .await?;
                        if (menu2 == 0) || (menu2 == 2) {
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 9)?;
                            npcsay(cx, Some(player), hut_foreman, &["he hates them", "die imposter"]).await?;
                            nn(&hut_foreman)?.set_chasing(cx, Some(player))?;
                        } else if menu2 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                hut_foreman,
                                &["ok, one more question", "what's the name of his new girlfriend"],
                            )
                            .await?;
                            let menu3: i32 =
                                multi_player_npc_bool_strs(cx, player, hut_foreman, false, &["Alia", "Anita", "Elena"])
                                    .await?;
                            //do not send over
                            if (menu3 == 0) || (menu3 == 2) {
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 9)?;
                                if menu3 == 0 {
                                    say(cx, Some(player), hut_foreman, &["alia"]).await?;
                                } else if menu3 == 2 {
                                    say(cx, Some(player), hut_foreman, &["elena"]).await?;
                                }
                                npcsay(cx, Some(player), hut_foreman, &["you almost fooled me", "die imposter"])
                                    .await?;
                                nn(&hut_foreman)?.set_chasing(cx, Some(player))?;
                            } else if menu3 == 1 {
                                say(cx, Some(player), hut_foreman, &["anita"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    hut_foreman,
                                    &[
                                        "well, well ,well, you do know glough",
                                        "sorry for the interrogation but i'm sure you understand",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), hut_foreman, &["of course, security is paramount"]).await?;
                                npcsay(cx, Some(player), hut_foreman, &["as you can see the ship builders are ready"])
                                    .await?;
                                say(cx, Some(player), hut_foreman, &["indeed"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    hut_foreman,
                                    &[
                                        "when i was asked to build a fleet large enough...",
                                        "..to invade port sarim and carry 300 gnome troops...",
                                        "..i said if anyone can, i can",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), hut_foreman, &["that's a lot of troops"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    hut_foreman,
                                    &[
                                        "true but if the gnomes are really going to..",
                                        "..take over runescape, they'll need at least that",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), hut_foreman, &["take over?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    hut_foreman,
                                    &[
                                        "of course, why else would glough want 30 battleships",
                                        "between you and me, i don't think he stands a chance",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), hut_foreman, &["no"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    hut_foreman,
                                    &[
                                        "i mean, for the kind of battleships glough's ordered..",
                                        "..i'll need ton's and ton's of timber",
                                        "more than any forest i can think of could supply",
                                        "still, if he say's he can supply the wood i'm sure he can",
                                        "any way, here's the invoice",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), hut_foreman, &["ok, thanks"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    hut_foreman,
                                    &[
                                        "i'll need the wood as soon as possible",
                                        "if the orders going to be finished in time",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), hut_foreman, &["ok i'll tell glough"]).await?;
                                mes(cx, &["the foreman hands you the invoice"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::INVOICE.id(), 1)?;
                                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 10)?;
                            }
                        }
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 9 {
                    let hut_foreman: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SHIPYARD_FOREMAN_HUT.id(), 4)?;
                    if hut_foreman.is_none() {
                        return Ok(());
                    }
                    npc_yell(cx, player, Some(n), &["die imposter"])?;
                    nn(&hut_foreman)?.set_chasing(cx, Some(player))?;
                }
            } else if n.get_id(cx)? == NpcId::SHIPYARD_FOREMAN_HUT.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 10 {
                    player.message(cx, Some("the forman is too busy to talk"))?;
                    return Ok(());
                }
                npc_yell(cx, player, Some(n), &["die imposter"])?;
                n.set_chasing(cx, Some(player))?;
            } else if n.get_id(cx)? == NpcId::FEMI.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    10 => {
                        let mut smuggled: bool = false;
                        let mut favor: bool = false;
                        say(cx, Some(player), Some(n), &["i can't believe they won't let me in"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i don't believe all this rubbish about an invasion",
                                "if mankind wanted to, they could have invaded before now",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["i really need to see king shareem", "could you help sneak me in"],
                        )
                        .await?;
                        if player.get_cache(cx)?.has_key(cx, Some("helped_femi"))?
                            && player.get_cache(cx)?.get_boolean(cx, Some("helped_femi"))?
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well, as you helped me i suppose i could",
                                    "we'll have to be careful",
                                    "if i get caught i'll be in the cage",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok, what should i do"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["jump in the back of the cart", "it's a food delivery, we should be fine"],
                            )
                            .await?;
                            mes(cx, &["you hide in the cart"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["femi covers you with a sheet..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["...and drags the cart to the gate"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["femi pulls you into the stronghold"])?;
                            delay(cx, 3).await?;
                            smuggled = true;
                            favor = true;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["why should i help you, you wouldn't help me"]).await?;
                            say(cx, Some(player), Some(n), &["erm i know, but this is an emergency"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "so was lifting that barrel",
                                    "tell you what, let's call it a round 1000 gold piece's",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["1000 gold pieces"]).await?;
                            npcsay(cx, Some(player), Some(n), &["that's right 1000 and i'll sneak you in"]).await?;
                            let option: i32 =
                                multi(cx, player, Some(n), &["no chance", "ok then, here you go"]).await?;
                            if option == 0 {
                                // No extra dialogue
                            } else if option == 1 {
                                if player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .count_id_i32(cx, ItemId::COINS.id())?
                                    >= 1000
                                {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "alright, jump in the back of the cart",
                                            "it's a food delivery, we should be fine",
                                        ],
                                    )
                                    .await?;
                                    mes(cx, &["you hide in the cart"])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["femi covers you with a sheet..."])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["...and drags the cart to the gate"])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["you give femi 1000 gold coins"])?;
                                    delay(cx, 3).await?;
                                    // The coins may be gone by the end of the ride, a deliberate deviation (design §2, U182).
                                    if player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 1000)?))?
                                        == ((-1) as i64)
                                    {
                                        return Ok(());
                                    }
                                    mes(cx, &["femi pulls you into the stronghold"])?;
                                    delay(cx, 3).await?;
                                    smuggled = true;
                                } else {
                                    // TODO: Authentic behavior here not known
                                    say(cx, Some(player), Some(n), &["Oh dear I don't seem to have enough money"])
                                        .await?;
                                }
                            }
                        }
                        if smuggled {
                            player.teleport(cx, 708, 510)?;
                            let femi: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::FEMI_STRONGHOLD.id(), 2)?;
                            if femi.is_some() {
                                npcsay(cx, Some(player), femi, &["ok traveller, you'd better get going"]).await?;
                                if favor {
                                    say(cx, Some(player), femi, &["thanks again femi"]).await?;
                                    npcsay(cx, Some(player), femi, &["that's ok, all the best"]).await?;
                                }
                            }
                        }
                    }
                    _ => {
                        player.message(cx, Some("the little gnome is too busy to talk"))?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::FEMI_STRONGHOLD.id() {
                player.message(cx, Some("the little gnome is too busy to talk"))?;
            } else if n.get_id(cx)? == NpcId::ANITA.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    11 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh hello, i've seen you with the king"]).await?;
                        say(cx, Some(player), Some(n), &["yes, i'm helping him with a problem"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you must know my boy friend glough then"]).await?;
                        say(cx, Some(player), Some(n), &["indeed!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["could you do me a favour?"]).await?;
                        say(cx, Some(player), Some(n), &["i suppose so"]).await?;
                        npcsay(cx, Some(player), Some(n), &["give this key to glough", "he left it here last night"])
                            .await?;
                        mes(cx, &["anita gives you a key"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::GLOUGHS_KEY.id(), 1)?;
                        npcsay(cx, Some(player), Some(n), &["thanks a lot"]).await?;
                        say(cx, Some(player), Some(n), &["no, thankyou"]).await?;
                    }
                    _ => {
                        player.message(cx, Some("anita is to busy cleaning to talk"))?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::KING_NARNODE_SHAREEN_UNDERGROUND.id() {
                // FINALE COMPLETION
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    15 => {
                        npcsay(cx, Some(player), Some(n), &["traveller you're wounded, what happened?"]).await?;
                        say(cx, Some(player), Some(n), &["it's glough, he set a demon on me"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what, glough, with a demon?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "glough has a store of daconia rocks further up the passage way",
                                "he's been accessing the roots from a secret passage at his home",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "never, not glough, he's a good gnome at heart",
                                "guard, go and check out that passage way",
                            ],
                        )
                        .await?;
                        mes(cx, &["one of the king's guards runs of up the passage"])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(n), &["look, maybe it's stress playing with your mind"]).await?;
                        mes(cx, &["the gnome guard returns"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["and talks to the king"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "what?, never, why that little...",
                                "they found glough hiding under a horde of daconia rocks..",
                            ],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["that's what i've been trying to tell you", "glough's been fooling you"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i..i don't know what to say", "how could i have been so blind"],
                        )
                        .await?;
                        mes(cx, &["king shareem calls out to another guard"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "guard, call off the military training",
                                "the humans are not attacking",
                                "you have my full apologies traveller, and my gratitude",
                                "a reward will have to wait though, the tree is still dying",
                                "the guards are clearing glough's rock supply now",
                                "but there must be more daconia hidden somewhere in the roots",
                                "please traveller help us search, we have little time",
                            ],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 16)?;
                    }
                    16 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["traveller, have you managed to find the rock", "i think there's only one"],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DACONIA_ROCK.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["is this it?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["yes, excellent, well done"]).await?;
                            mes(cx, &["you give king shareem the daconia rock"])?;
                            delay(cx, 3).await?;
                            // The daconia rock may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::DACONIA_ROCK.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's incredible, the tree's health is improving already",
                                    "i don't what to say, we owe you so much",
                                    "to think glough had me fooled all along",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["all that matters now is that man...", "...and gnome can live together in peace"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["i'll drink to that"]).await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::GRAND_TREE)
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "from now on i vow to make this stronghold",
                                    "a welcome place for all no matter what their creed",
                                    "i'll grant you access to all our facilities",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["thanks, i think"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it should make your stay here easier",
                                    "you can use the spirit tree to transport yourself",
                                    "..as well as the gnome glider",
                                    "i also give you access to our mine",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["mine?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "very few know of the secret mine under the grand tree",
                                    "if you push on the roots just to my north",
                                    "the grand tree will take you there",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["strange"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["that's magic trees for you", "all the best traveller and thanks again"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["you too narnode"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["no sign of it so far"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the tree will still die if we don't find it", "it could be anywhere"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["don't worry narnode, we'll find it"]).await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello narnode"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello again adventurer", "how are you?"]).await?;
                        say(cx, Some(player), Some(n), &["i'm good thanks, how's the tree?"]).await?;
                        if nn(&data_conversions::get_random(cx)?)?.next_boolean(cx)? {
                            npcsay(cx, Some(player), Some(n), &["better than ever, thanks to you"]).await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["better than ever, thanks for asking"]).await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for GrandTree {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == GrandTree::GLOUGH_CHEST_CLOSED)
            && (item.get_catalog_id(cx)? == ItemId::GLOUGHS_KEY.id()))
            || ((obj.get_id(cx)? == GrandTree::WATCH_TOWER_STONE_STAND)
                && ((((item.get_catalog_id(cx)? == ItemId::PEBBLE_3.id())
                    || (item.get_catalog_id(cx)? == ItemId::PEBBLE_2.id()))
                    || (item.get_catalog_id(cx)? == ItemId::PEBBLE_4.id()))
                    || (item.get_catalog_id(cx)? == ItemId::PEBBLE_1.id()))));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == GrandTree::GLOUGH_CHEST_CLOSED)
                && (item.get_catalog_id(cx)? == ItemId::GLOUGHS_KEY.id())
            {
                mes(cx, &["the key fits the chest"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("you open the chest"))?;
                player.message(cx, Some("and search it..."))?;
                changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 5, GrandTree::GLOUGH_CHEST_OPEN)?;
                mes(cx, &["inside you find some paper work"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("and an old gnome tongue translation book"))?;
                give(cx, Some(player), ItemId::GLOUGHS_NOTES.id(), 1)?;
                give(cx, Some(player), ItemId::TREE_GNOME_TRANSLATION.id(), 1)?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 11 {
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 12)?;
                }
                mes(cx, &["you close the chest"])?;
                delay(cx, 3).await?;
                if player.get_cache(cx)?.has_key(cx, Some("helped_femi"))?
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? > 10)
                {
                    //no longer needed
                    player.get_cache(cx)?.remove(cx, Some("helped_femi"))?;
                }
            } else if (obj.get_id(cx)? == GrandTree::WATCH_TOWER_STONE_STAND)
                && ((((item.get_catalog_id(cx)? == ItemId::PEBBLE_3.id())
                    || (item.get_catalog_id(cx)? == ItemId::PEBBLE_2.id()))
                    || (item.get_catalog_id(cx)? == ItemId::PEBBLE_4.id()))
                    || (item.get_catalog_id(cx)? == ItemId::PEBBLE_1.id()))
            {
                mes(cx, &["on top are four pebble size indents"])?;
                delay(cx, 3).await?;
                mes(cx, &["they span from left to right"])?;
                delay(cx, 3).await?;
                mes(cx, &["you place the pebble..."])?;
                delay(cx, 3).await?;
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &["To the far left", "Centre left", "Centre right", "To the far right"],
                )
                .await?;
                if menu == 0 {
                    mes(cx, &["you place the pebble in the indent"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it crumbles into dust"])?;
                    delay(cx, 3).await?;
                    // The pebble may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    if item.get_catalog_id(cx)? == ItemId::PEBBLE_1.id() {
                        // HO
                        if !player.get_cache(cx)?.has_key(cx, Some("pebble_1"))? {
                            player.get_cache(cx)?.store(cx, Some("pebble_1"), true)?;
                        }
                    }
                } else if menu == 1 {
                    mes(cx, &["you place the pebble in the indent"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it crumbles into dust"])?;
                    delay(cx, 3).await?;
                    // The pebble may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    if item.get_catalog_id(cx)? == ItemId::PEBBLE_2.id() {
                        // NI
                        if !player.get_cache(cx)?.has_key(cx, Some("pebble_2"))? {
                            player.get_cache(cx)?.store(cx, Some("pebble_2"), true)?;
                        }
                    }
                } else if menu == 2 {
                    mes(cx, &["you place the pebble in the indent"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it crumbles into dust"])?;
                    delay(cx, 3).await?;
                    // The pebble may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    if item.get_catalog_id(cx)? == ItemId::PEBBLE_3.id() {
                        // :::
                        if !player.get_cache(cx)?.has_key(cx, Some("pebble_3"))? {
                            player.get_cache(cx)?.store(cx, Some("pebble_3"), true)?;
                        }
                    }
                } else if menu == 3 {
                    mes(cx, &["you place the pebble in the indent"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it crumbles into dust"])?;
                    delay(cx, 3).await?;
                    // The pebble may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    if item.get_catalog_id(cx)? == ItemId::PEBBLE_4.id() {
                        // HA
                        if !player.get_cache(cx)?.has_key(cx, Some("pebble_4"))? {
                            player.get_cache(cx)?.store(cx, Some("pebble_4"), true)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
/* *********************************
 * Hazelmere coords: 535, 754       *
 * King narnode coords: 416, 165    *
 ***********************************/
//the CAGE (prison) on top of the grand tree has open option but has no effect
