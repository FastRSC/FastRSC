// Translated from fastrsc/content/plugins/authentic/quests/members/Waterfall_Quest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_gate;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct Waterfall_Quest {
    me: Weak<Waterfall_Quest>,
}
impl Waterfall_Quest {
    pub const BAXTORIAN_CUPBOARD_OPEN: i32 = 507;
    pub const BAXTORIAN_CUPBOARD_CLOSED: i32 = 506;
    pub fn new(cx: &Cx) -> Result<Rc<Waterfall_Quest>> {
        Ok(Rc::new_cyclic(|me| Waterfall_Quest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Waterfall_Quest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn hadley_book_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["hello there"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "i hope you're enjoying your stay",
                "there should be lots of useful infomation in that book",
                "places to go, people to see",
            ],
        )
        .await?;
        let c_id: i32 = self.hadley_main_menu_options(cx, player, n, HADLEY::ALL).await?;
        if c_id >= 0 {
            self.hadley_main_dialogue(cx, player, n, c_id).await?;
        }
        Ok(())
    }
    pub async fn hadley_main_dialogue(&self, cx: &Cx, player: Player, n: Npc, mut c_id: i32) -> Result<()> {
        if c_id == (-1) {
            say(cx, Some(player), Some(n), &["hello there"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "are you on holiday?, if so you've come to the right place",
                    "i'm hadley the tourist guide, anything you need to know just ask me",
                    "we have some of the most unspoilt wildlife and scenery in runescape",
                    "people come from miles around to fish in the clear lakes",
                    "or to wander the beautiful hill sides",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["it is quite pretty"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "surely pretty is an understatement kind sir",
                    "beautiful, amazing or possibly life changing would be more suitable wording",
                    "have your seen the baxtorian waterfall?",
                    "it's named after the elf king who was buried beneath",
                ],
            )
            .await?;
            c_id = self.hadley_main_menu_options(cx, player, n, HADLEY::ALL).await?;
        }
        //can you tell me what happened to the elf king?
        if c_id == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "there are many myths about baxtorian",
                    "One popular story is this",
                    "after defending his kingdom against the invading dark forces from the west",
                    "baxtorian returned to find his wife glarial had been captured by the enemy",
                    "this destroyed baxtorian, after years of searching he reclused",
                    "to the secret home he had made for glarial under the waterfall",
                    "he never came out and it is told that only glarial could enter",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["what happened to him?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "oh, i don't know",
                    "i believe we have some pages on him upstairs in our archives",
                    "if you wish to look at them please be careful, they're all pretty delicate",
                ],
            )
            .await?;
            c_id = self.hadley_main_menu_options(cx, player, n, HADLEY::WHAT_HAPPENED).await?;
        } else {
            //where else is worth visiting around here?
            if c_id == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "there's a lovely spot for a picnic on the hill to the north east",
                        "there lies a monument to the deceased elven queen glarial",
                        "it really is quite pretty",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["who was queen glarial?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "baxtorians wife, the only person who could also enter the waterfall",
                        "she was queen when this land was inhabited by elven kind",
                        "glarial was kidnapped while buxtorian was away",
                        "but they eventually recovered her body and brought her home to rest",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["that's sad"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "true, i believe there's some information about her upstairs",
                        "if you look at them please be careful",
                    ],
                )
                .await?;
                c_id = self.hadley_main_menu_options(cx, player, n, HADLEY::WHERE_ELSE).await?;
            } else {
                //is there treasure under the waterfall?
                if c_id == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "ha ha, another treasure hunter",
                            "well if there is no one's been able to get to it",
                            "they've been searching that river for decades, all to no avail",
                        ],
                    )
                    .await?;
                    c_id = self.hadley_main_menu_options(cx, player, n, HADLEY::IS_THERE_TREAS).await?;
                } else {
                    //thanks then, goodbye
                    if c_id == 3 {
                        npcsay(cx, Some(player), Some(n), &["enjoy your visit"]).await?;
                        return Ok(());
                    }
                }
            }
        }
        if c_id >= 0 {
            Box::pin(self.hadley_main_dialogue(cx, player, n, c_id)).await?;
        }
        Ok(())
    }
    pub async fn hadley_main_menu_options(&self, cx: &Cx, player: Player, n: Npc, discard_op: i32) -> Result<i32> {
        let mut menu_opts: Arr<Option<String>>;
        let mut choice: i32 = 0;
        if discard_op == 0 {
            menu_opts = arr![
                Some("where else is worth visiting around here?".to_string()),
                Some("is there treasure under the waterfall?".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        } else if discard_op == 1 {
            menu_opts = arr![
                Some("can you tell me what happened to the elf king?".to_string()),
                Some("is there treasure under the waterfall?".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        } else if discard_op == 2 {
            menu_opts = arr![
                Some("can you tell me what happened to the elf king?".to_string()),
                Some("where else is worth visiting around here?".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        } else if discard_op == 3 {
            menu_opts = arr![
                Some("can you tell me what happened to the elf king?".to_string()),
                Some("where else is worth visiting around here?".to_string()),
                Some("is there treasure under the waterfall?".to_string()),
            ];
        } else {
            menu_opts = arr![
                Some("can you tell me what happened to the elf king?".to_string()),
                Some("where else is worth visiting around here?".to_string()),
                Some("is there treasure under the waterfall?".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        }
        choice = multi(cx, player, Some(n), &menu_opts.to_vec()).await?;
        if (discard_op != (-1)) && (choice >= discard_op) {
            choice = choice + 1;
        }
        return Ok(choice);
    }
    pub async fn hadley_alt_dialogue(&self, cx: &Cx, player: Player, n: Npc, mut c_id: i32) -> Result<()> {
        if c_id == (-1) {
            say(cx, Some(player), Some(n), &["hello there"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "well hello, come in, come in",
                    "my names hadley, i'm head of tourism here in hemenster",
                    "there's some of the most unspoilt wildlife and scenery in runescape here",
                    "people come from miles around to fish in the clear lakes",
                    "or to wander the beautiful hill sides",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["it is quite pretty"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "surely pretty is an understatement kind sir",
                    "beautiful, amazing or possibly life changing would be more suitable wording",
                    "have your seen the baxtorian waterfall",
                    "it's quite a sight",
                    "named after the elf king who was buried beneath",
                ],
            )
            .await?;
            c_id = self.hadley_alt_menu_options(cx, player, n, HADLEY::ALL).await?;
        }
        //what happened to the elf king?
        if c_id == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "baxtorian, i guess he died a long long time ago",
                    "it's quite sad really",
                    "after defending his kingdom against the invading dark forces from the west",
                    "baxtorian returned to find his beautiful wife glarial had been captured",
                    "this destroyed baxtorian, after years of searching he became a recluse",
                    "in the secret home he had made for glarial under the waterfall",
                    "he never came out and to this day no one has managed to get in",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["what happened to him?"]).await?;
            npcsay(cx, Some(player), Some(n), &["no one knows"]).await?;
            c_id = self.hadley_alt_menu_options(cx, player, n, HADLEY::WHAT_HAPPENED).await?;
        } else {
            //where else is worth visiting around here?
            if c_id == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "well, there's a wide variety wildlife",
                        "although unfortunately most of it's quite dangerous",
                        "please don't feed the goblins",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["ok"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "there is a lovely spot for a picnic on the hill to the north east",
                        "there's a monument to the deceased elven queen glarial",
                        "it really is quite pretty",
                    ],
                )
                .await?;
                c_id = self.hadley_alt_menu_options(cx, player, n, HADLEY::WHERE_ELSE).await?;
            } else {
                //i don't like nature, it gives me a rash
                if c_id == 2 {
                    npcsay(cx, Some(player), Some(n), &["that's just silly talk"]).await?;
                    return Ok(());
                } else {
                    //thanks then, goodbye
                    if c_id == 3 {
                        npcsay(cx, Some(player), Some(n), &["enjoy your visit"]).await?;
                        return Ok(());
                    }
                }
            }
        }
        if c_id >= 0 {
            Box::pin(self.hadley_alt_dialogue(cx, player, n, c_id)).await?;
        }
        Ok(())
    }
    pub async fn hadley_alt_menu_options(&self, cx: &Cx, player: Player, n: Npc, discard_op: i32) -> Result<i32> {
        let mut menu_opts: Arr<Option<String>>;
        let mut choice: i32 = 0;
        if discard_op == 0 {
            menu_opts = arr![
                Some("where else is worth visiting around here?".to_string()),
                Some("i don't like nature, it gives me a rash".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        } else if discard_op == 1 {
            menu_opts = arr![
                Some("what happened to the elf king?".to_string()),
                Some("i don't like nature, it gives me a rash".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        } else if discard_op == 2 {
            menu_opts = arr![
                Some("what happened to the elf king?".to_string()),
                Some("where else is worth visiting around here?".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        } else if discard_op == 3 {
            menu_opts = arr![
                Some("what happened to the elf king?".to_string()),
                Some("where else is worth visiting around here?".to_string()),
                Some("i don't like nature, it gives me a rash".to_string()),
            ];
        } else {
            menu_opts = arr![
                Some("what happened to the elf king?".to_string()),
                Some("where else is worth visiting around here?".to_string()),
                Some("i don't like nature, it gives me a rash".to_string()),
                Some("thanks then, goodbye".to_string()),
            ];
        }
        choice = multi(cx, player, Some(n), &menu_opts.to_vec()).await?;
        if (discard_op != (-1)) && (choice >= discard_op) {
            choice = choice + 1;
        }
        return Ok(choice);
    }
    pub fn article(&self, cx: &Cx, word: String) -> Result<String> {
        let c: char = text::char_at(&fastrsc_java::string::to_lower_case(&word), 0)?;
        if ((((c == 'a') || (c == 'e')) || (c == 'i')) || (c == 'o')) || (c == 'u') {
            return Ok("an".to_string());
        } else {
            return Ok("a".to_string());
        }
    }
    pub fn cant_go(&self, cx: &Cx, player: Player) -> Result<bool> {
        {
            for item in player.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?.to_vec() {
                let name: String =
                    fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
                if (((((((((((name.contains("dagger") || name.contains("scimitar")) || name.contains("bow"))
                    || name.contains("mail"))
                    || name.contains("plated"))
                    || (item.get_catalog_id(cx)? == ItemId::RUNE_SKIRT.id()))
                    || name.contains("shield"))
                    || (((name.contains("sword")
                        && (!fastrsc_java::string::equals_ignore_case(&name, "Swordfish")))
                        && (!fastrsc_java::string::equals_ignore_case(&name, "Burnt Swordfish")))
                        && (!fastrsc_java::string::equals_ignore_case(&name, "Raw Swordfish"))))
                    || name.contains("mace"))
                    || name.contains("helmet"))
                    || name.contains("axe"))
                    || name.contains("throwing knife"))
                    || name.contains("spear")
                {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
}
impl QuestInterface for Waterfall_Quest {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::WATERFALL_QUEST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Waterfall Quest (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.waterfall_quest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.waterfall_quest.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            player.message(cx, Some("you have completed the Baxtorian waterfall quest"))?;
            // Every rune on every stand is cleared, a deliberate deviation (design §2, U184).
            for i in 473..=478 {
                {
                    let mut y: i32 = ItemId::WATER_RUNE.id();
                    while y <= ItemId::EARTH_RUNE.id() {
                        if player.get_cache(cx)?.has_key(cx, Some(&format!("waterfall_{}_{}", i, y)))? {
                            player.get_cache(cx)?.remove(cx, Some(&format!("waterfall_{}_{}", i, y)))?;
                        }
                        y += 1;
                    }
                }
            }
            give(cx, Some(player), ItemId::MITHRIL_SEED.id(), 40)?;
            give(cx, Some(player), ItemId::GOLD_BAR.id(), 2)?;
            give(cx, Some(player), ItemId::DIAMOND.id(), 2)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for Waterfall_Quest {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 135);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 135 {
                mes(cx, &["the door is locked"])?;
                delay(cx, 3).await?;
                mes(cx, &["you need a key"])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
}
impl OpInvTrigger for Waterfall_Quest {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::BOOK_ON_BAXTORIAN.id())
            || (item.get_catalog_id(cx)? == ItemId::MITHRIL_SEED.id()));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        i: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_catalog_id(cx)? == ItemId::MITHRIL_SEED.id() {
                mes(cx, &["you open the small mithril case"])?;
                delay(cx, 3).await?;
                if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, player.get_location(cx)?)?.is_some() {
                    player.message(cx, Some("you can't plant a tree here"))?;
                    return Ok(());
                }
                // The seed may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MITHRIL_SEED.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["and drop a seed by your feet"])?;
                delay(cx, 3).await?;
                let object: GameObject = GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    Some(point::location(cx, player.get_x(cx)?, player.get_y(cx)?)?),
                    490,
                    0,
                    0,
                )?;
                player.get_world(cx)?.register_game_object(cx, Some(object))?;
                player.get_world(cx)?.delayed_remove_object(
                    cx,
                    object,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 60000)? as i32,
                )?;
                player.message(cx, Some("a tree magically sprouts around you"))?;
            } else if i.get_catalog_id(cx)? == ItemId::BOOK_ON_BAXTORIAN.id() {
                mes(cx, &["the book is old with many pages missing"])?;
                delay(cx, 3).await?;
                mes(cx, &["a few are translated from elven into common tongue"])?;
                delay(cx, 3).await?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                }
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &["the missing relics", "the sonnet of baxtorian", "the power of nature", "ode to eternity"],
                )
                .await?;
                if menu == 0 {
                    action_sender::send_box(cx, Some(player), &"@yel@The Missing Relics@whi@% %Many artifacts of elven history were lost after the second age. % The greatest loss to our collection of elf history were the hidden%treasures of Baxtorian.% %Some believe these treasures are still unclaimed, but it is more%commonly believed that dwarf miners recovered the treasure at%the beginning of the third age. % %Another great loss was Glarial's pebble a key which allowed her% ancestors to visit her tomb. The stone was stolen by a gnome% family over a century ago.% % It is believed that the gnomes ancestor Glorie still has the stonehidden in the caves of the gnome tree village.".to_string(), true)?;
                } else if menu == 1 {
                    action_sender::send_box(cx, Some(player), &"@yel@The Sonnet of Baxtorian@whi@% %The love between Baxtorian and Glarial was said to have lasted%over a century. They lived a peaceful life learning and teaching %the laws of nature.% %When Baxtorian's kingdom was invaded by the dark forces he left%on a five year campaign. He returned to find his people%slaughtered and his wife taken by the enemy.% %After years of searching for his love he finally gave up, he%returned to the home he made for himself and Glarial under the % baxtorian waterfall. Once he entered he never returned.% % Only Glarial had the power to also enter the waterfall. Since%Baxtorian entered no one but her can follow him in, it's as if the%powers of nature still work to protect him.".to_string(), true)?;
                } else if menu == 2 {
                    action_sender::send_box(cx, Some(player), &"@yel@The Power of Nature@whi@%Glarial and Baxtorian were masters of nature. Trees would grow,%mountains form and rivers flood all to their command. Baxtorian%in particular had perfected rune lore. It was said that he could%use the stones to control the water, earth and air.".to_string(), false)?;
                } else if menu == 3 {
                    action_sender::send_box(cx, Some(player), &"@yel@Ode to Eternity@whi@% %@yel@A Short Piece Written by Baxtorian himself@whi@% % What care I for this mortal coil, where treasures are yet so frail,%for it is you that is my life blood, the wine to my holy grail% %and if I see the judgement day, when the gods fill the air with% dust, I'll happily choke on your memory, as my kingdom turns to rust.".to_string(), true)?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for Waterfall_Quest {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                492,
                486,
                467,
                469,
                Waterfall_Quest::BAXTORIAN_CUPBOARD_OPEN,
                Waterfall_Quest::BAXTORIAN_CUPBOARD_CLOSED,
                481,
                471,
                479,
                470,
                480,
                463,
                462,
                482,
                464,
            ]),
            obj.get_id(cx)?,
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 464 {
                mes(cx, &["you board the small raft"])?;
                delay(cx, 3).await?;
                mes(cx, &["and push off down stream"])?;
                delay(cx, 3).await?;
                mes(cx, &["the raft is pulled down stream by strong currents"])?;
                delay(cx, 3).await?;
                mes(cx, &["you crash into a small land mound"])?;
                delay(cx, 3).await?;
                player.teleport_i32_i32_bool(cx, 662, 463, false)?;
                let hudon: Option<Npc> = player.get_world(cx)?.get_npc(cx, NpcId::HUDON.id(), 0, 2000, 0, 2000)?;
                if hudon.is_some() && (player.get_quest_stage_quest_interface(cx, self.rc())? == 1) {
                    say(cx, Some(player), hudon, &["hello son, are you okay?"]).await?;
                    npcsay(cx, Some(player), hudon, &["it looks like you need the help"]).await?;
                    say(cx, Some(player), hudon, &["your mum sent me to find you"]).await?;
                    npcsay(cx, Some(player), hudon, &["don't play nice with me"]).await?;
                    npcsay(cx, Some(player), hudon, &["i know your looking for the treasure"]).await?;
                    say(cx, Some(player), hudon, &["where is this treasure you talk of?"]).await?;
                    npcsay(cx, Some(player), hudon, &["just because i'm small doesn't mean i'm dumb"]).await?;
                    npcsay(cx, Some(player), hudon, &["if i told you, you would take it all for yourself"]).await?;
                    say(cx, Some(player), hudon, &["maybe i could help"]).await?;
                    npcsay(cx, Some(player), hudon, &["i'm fine alone"]).await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    mes(cx, &["hudon is refusing to leave the waterfall"])?;
                    delay(cx, 3).await?;
                }
            } else if ((obj.get_id(cx)? == 463) || (obj.get_id(cx)? == 462)) || (obj.get_id(cx)? == 482) {
                if command == "jump to next" {
                    mes(cx, &["the tree is too far off to jump to"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you need someway to pull yourself across"])?;
                    delay(cx, 3).await?;
                } else if command == "jump off" {
                    mes(cx, &["you jump into the wild rapids"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 654, 485, false)?;
                    player.damage(cx, data_conversions::random(cx, 4, 10)?)?;
                    say(cx, Some(player), None, &["ouch!"]).await?;
                    mes(cx, &["you tumble over the water fall"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["and are washed up by the river side"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 469 {
                mes(cx, &["you jump into the wild rapids below"])?;
                delay(cx, 3).await?;
                player.teleport_i32_i32_bool(cx, 654, 485, false)?;
                player.damage(cx, data_conversions::random(cx, 4, 10)?)?;
                say(cx, Some(player), None, &["ouch!"]).await?;
                mes(cx, &["you tumble over the water fall"])?;
                delay(cx, 3).await?;
                mes(cx, &["and are washed up by the river side"])?;
                delay(cx, 3).await?;
            } else if obj.get_id(cx)? == 470 {
                mes(cx, &["you search the bookcase"])?;
                delay(cx, 3).await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BOOK_ON_BAXTORIAN.id())? {
                    mes(cx, &["and find a book named 'book on baxtorian'"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::BOOK_ON_BAXTORIAN.id(), 1)?;
                } else {
                    mes(cx, &["but find nothing of interest"])?;
                }
                delay(cx, 3).await?;
            } else if obj.get_id(cx)? == 481 {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                    player.message(cx, Some("the crate is empty"))?;
                    return Ok(());
                }
                mes(cx, &["you search the crate"])?;
                delay(cx, 3).await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::LARGE_KEY.id())? {
                    mes(cx, &["and find a large key"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::LARGE_KEY.id(), 1)?;
                } else {
                    player.message(cx, Some("but find nothing"))?;
                }
            } else if obj.get_id(cx)? == 480 {
                let n: Option<Npc> = player.get_world(cx)?.get_npc(cx, NpcId::GOLRIE.id(), 663, 668, 3520, 3529)?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["what are you doing down here", "leave before you get yourself into trouble"],
                    )
                    .await?;
                    return Ok(());
                } else if nn(&player.get_location(cx)?)?.get_y(cx)? <= 3529 {
                    do_gate_player_game_object(cx, player, obj).await?;
                    return Ok(());
                } else if ((nn(&player.get_location(cx)?)?.get_y(cx)? >= 3530)
                    && player.get_cache(cx)?.has_key(cx, Some("golrie_key"))?)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    player.message(cx, Some("golrie has locked himself in"))?;
                    return Ok(());
                }
                if nn(&player.get_location(cx)?)?.get_y(cx)? >= 3530 {
                    if n.is_some() {
                        say(cx, Some(player), n, &["are you ok?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "it's just those blasted hobgoblins",
                                "i locked myself in here for protection",
                                "but i've left the key somewhere",
                                "and now i'm stuck",
                            ],
                        )
                        .await?;
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::LARGE_KEY.id())? {
                            say(cx, Some(player), n, &["okay, i'll have a look for a key"]).await?;
                        } else {
                            say(cx, Some(player), n, &["i found a key"]).await?;
                            npcsay(cx, Some(player), n, &["well don't wait all day", "give it a try"]).await?;
                        }
                        return Ok(());
                    }
                }
            } else if obj.get_id(cx)? == 479 {
                mes(cx, &["the grave is covered in elven script"])?;
                delay(cx, 3).await?;
                mes(cx, &["some of the writing is in common tongue, it reads"])?;
                delay(cx, 3).await?;
                mes(cx, &["here lies glarial, wife of baxtorian"])?;
                delay(cx, 3).await?;
                mes(cx, &["true friend of nature in life and death"])?;
                delay(cx, 3).await?;
                mes(cx, &["may she now rest knowing"])?;
                delay(cx, 3).await?;
                mes(cx, &["only visitors with peaceful intent can enter"])?;
                delay(cx, 3).await?;
            } else if (obj.get_id(cx)? == Waterfall_Quest::BAXTORIAN_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == Waterfall_Quest::BAXTORIAN_CUPBOARD_CLOSED)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_generic_object(
                        cx,
                        obj,
                        player,
                        Waterfall_Quest::BAXTORIAN_CUPBOARD_OPEN,
                        &["you open the cupboard"],
                    )?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_generic_object(
                        cx,
                        obj,
                        player,
                        Waterfall_Quest::BAXTORIAN_CUPBOARD_CLOSED,
                        &["you shut the cupboard"],
                    )?;
                } else {
                    mes(cx, &["you search the cupboard"])?;
                    delay(cx, 3).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GLARIALS_URN.id(), None)? {
                        player.message(cx, Some("and find a metel urn"))?;
                        give(cx, Some(player), ItemId::GLARIALS_URN.id(), 1)?;
                    } else {
                        player.message(cx, Some("it's empty"))?;
                    }
                }
            } else if obj.get_id(cx)? == 467 {
                mes(cx, &["you search the coffin"])?;
                delay(cx, 3).await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GLARIALS_AMULET.id(), None)? {
                    mes(cx, &["inside you find a small amulet"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you take the amulet and close the coffin"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::GLARIALS_AMULET.id(), 1)?;
                } else {
                    mes(cx, &["it's empty"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 471 {
                mes(cx, &["the doors begin to open"])?;
                delay(cx, 3).await?;
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::GLARIALS_AMULET.id())? {
                    do_gate(cx, player, obj, 63).await?;
                    mes(cx, &["You go through the door"])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["suddenly the corridor floods"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["flushing you back into the river"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 654, 485, false)?;
                    player.damage(cx, data_conversions::random(cx, 4, 10)?)?;
                    say(cx, Some(player), None, &["ouch!"]).await?;
                    mes(cx, &["you tumble over the water fall"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 492 {
                mes(cx, &["you search the crate"])?;
                delay(cx, 3).await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::AN_OLD_KEY.id())? {
                    mes(cx, &["you find an old key"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::AN_OLD_KEY.id(), 1)?;
                } else {
                    player.message(cx, Some("it is empty"))?;
                }
            } else if obj.get_id(cx)? == 135 {
                player.message(cx, Some("the door is locked"))?;
            } else if obj.get_id(cx)? == 485 {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    mes(cx, &["the chalice is empty"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it will not move"])?;
                } else {
                    mes(cx, &["as you touch the chalice it tips over"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["it falls to the floor"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you hear a gushing of water"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["water floods into the cavern"])?;
                    delay(cx, 3).await?;
                    player.damage(cx, data_conversions::random(cx, 1, 10)?)?;
                    player.teleport_i32_i32_bool(cx, 654, 485, false)?;
                    mes(cx, &["ouch!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you tumble over the water fall"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["and are washed up by the river side"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 486 {
                player.message(cx, Some("you walk through the doorway"))?;
                player.teleport_i32_i32_bool(cx, 667, 3279, false)?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Waterfall_Quest {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ALMERA.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello madam"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "ah, hello there",
                                "nice to see an outsider for a change",
                                "are you busy young man?, i have a problem",
                            ],
                        )
                        .await?;
                        let option: i32 =
                            multi(cx, player, Some(n), &["i'm afraid i'm in a rush", "how can i help?"]).await?;
                        if option == 0 {
                            npcsay(cx, Some(player), Some(n), &["oh okay, never mind"]).await?;
                        } else if option == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's my son hudon, he's always getting into trouble",
                                    "the boy's convinced there's hidden treasure in the river",
                                    "and i'm a bit worried about his safety",
                                    "the poor lad can't even swim",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i could go and take a look for you if you like"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "would you kind sir?",
                                    "you can use the small raft out back if you wish",
                                    "do be careful, the current down stream is very strong",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello almera"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello brave adventurer", "have you seen my boy yet?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["i'm afraid not, but i'm sure he hasn't gone far"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i do hope so", "you can't be too careful these days"])
                            .await?;
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["well hello, you're still around then"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["i saw hudon by the river but he refused to come back with me"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "yes he told me",
                                "the foolish lad came in drenched to the bone",
                                "he had fallen into the waterfall, lucky he wasn't killed",
                                "now he can spend the rest of the summer in his room",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["any ideas on what i could do while i'm here?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["why don't you visit the tourist centre south of the waterfall?"],
                        )
                        .await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello again almera"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "well hello again brave adventurer",
                                "are you enjoying the tranquil scenery of these parts?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["yes, very relaxing"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "well i'm glad to hear it",
                                "the authorities wanted to dig up this whole area for a mine",
                                "but the few locals who lived here wouldn't budge and they gave up",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["good for you"]).await?;
                        npcsay(cx, Some(player), Some(n), &["good for all of us"]).await?;
                    }
                    4 | -1 => {
                        say(cx, Some(player), Some(n), &["hello almera"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello adventurer", "how's your treasure hunt going?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["oh, i'm just sight seeing"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "no adventurer stays here this long just to sight see",
                                "but your business is yours alone",
                                "if you need to use the raft go ahead",
                                "but please try not crash it this time",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["thanks almera"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::HUDON.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what do you want?"]).await?;
                        say(cx, Some(player), Some(n), &["nothing, just passing by"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["Hello hudon", "hello son, are you alright?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["don't play nice with me", "i know your looking for the treasure to"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["your mother sent me to find you hudon"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'll go home when i've found the treasure", "i'm going to be a rich rich man"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["where is this treasure you talk of?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "just because i'm small doesn't mean i'm dumb",
                                "if i told you, then you'd take it all for yourself",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["maybe i could help?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["if you want to help go and tell my mother that i won't be back for a while"],
                        )
                        .await?;
                        mes(cx, &["hudon is refusing to leave the waterfall"])?;
                        delay(cx, 3).await?;
                        say(cx, Some(player), Some(n), &["ok i'll leave you to it"]).await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["so your still here"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'll find that treasure soon", "just you wait and see"])
                            .await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello hudon"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["oh it's you", "trying to find my treasure again are you?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i didn't know it belonged to you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "it will do when i find it",
                                "i just need to get into this blasted waterfall",
                                "i've been washed downstream three times already",
                            ],
                        )
                        .await?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(cx, Some(player), Some(n), &["not you still, why don't you give up?"]).await?;
                        say(cx, Some(player), Some(n), &["and miss all the fun!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["you do understand that anything you find you have to share it with me"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["why's that?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["because i told you about the treasure"]).await?;
                        say(cx, Some(player), Some(n), &["well, i wouldn't count on it"]).await?;
                        npcsay(cx, Some(player), Some(n), &["that's not fair"]).await?;
                        say(cx, Some(player), Some(n), &["neither is life kid"]).await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello again"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you stole my treasure i saw you"]).await?;
                        say(cx, Some(player), Some(n), &["i'll make sure it goes to a good cause"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hmmmm"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GERALD.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                    say(cx, Some(player), Some(n), &["hello there"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "good day to you traveller",
                            "are you here to fish or just looking around?",
                            "i've caught some beauties down here",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["really"]).await?;
                    npcsay(cx, Some(player), Some(n), &["the last one was this big"]).await?;
                    mes(cx, &["gerald stretches his arms out to full width"])?;
                    delay(cx, 3).await?;
                } else {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["hello traveller", "are you here to fish or to hunt for treasure?"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["why do you say that?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["adventurers pass through here every week", "they never find anything though"],
                    )
                    .await?;
                }
            } else if n.get_id(cx)? == NpcId::HADLEY.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 0)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == 1)
                {
                    self.hadley_alt_dialogue(cx, player, n, HADLEY::ALL).await?;
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::BOOK_ON_BAXTORIAN.id(),
                    Some(false),
                )? {
                    self.hadley_book_dialogue(cx, player, n).await?;
                } else {
                    self.hadley_main_dialogue(cx, player, n, HADLEY::ALL).await?;
                }
            } else if n.get_id(cx)? == NpcId::GOLRIE.id() {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GLARIALS_PEBBLE.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["is your name golrie?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "that's me",
                            "i've been stuck in here for weeks",
                            "those goblins are trying to steal my families heirlooms",
                            "my grandad gave me all sorts of old junk",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["do you mind if i have a look?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["no, of course not"]).await?;
                    mes(cx, &["mixed with the junk on the floor"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you find glarials pebble"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::GLARIALS_PEBBLE.id(), 1)?;
                    say(cx, Some(player), Some(n), &["could i take this old pebble?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["oh that, yes have it", "it's just some old elven junk i believe"],
                    )
                    .await?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LARGE_KEY.id())?))?;
                    mes(cx, &["you give golrie the key"])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "well thanks again for the key",
                            "i think i'll wait in here until those goblins get bored and leave",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["okay, take care golrie"]).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("golrie_key"))? {
                        player.get_cache(cx)?.store(cx, Some("golrie_key"), true)?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["is your name golrie?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "that's me",
                            "i've been stuck in here for weeks",
                            "those goblins are trying to steal my families heirlooms",
                            "my grandad gave me all sorts of old junk",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["do you mind if i have a look?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["no, of course not"]).await?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LARGE_KEY.id())?))?;
                    mes(cx, &["you find nothing of interest"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you give golrie the key"])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "thanks a lot for the key traveller",
                            "i think i'll wait in here until those goblins get bored and leave",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["okay, take care golrie"]).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("golrie_key"))? {
                        player.get_cache(cx)?.store(cx, Some("golrie_key"), true)?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::ALMERA.id(),
                NpcId::HUDON.id(),
                NpcId::HADLEY.id(),
                NpcId::GERALD.id(),
                NpcId::GOLRIE.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
}
impl UseBoundTrigger for Waterfall_Quest {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 135) && (item.get_catalog_id(cx)? == ItemId::AN_OLD_KEY.id()));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 135) && (item.get_catalog_id(cx)? == ItemId::AN_OLD_KEY.id()) {
                mes(cx, &["you open the door with the key"])?;
                do_door(cx, obj, player)?;
                mes(cx, &["You go through the door"])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for Waterfall_Quest {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((((((item.get_catalog_id(cx)? == ItemId::LARGE_KEY.id()) && (obj.get_id(cx)? == 480))
            || ((item.get_catalog_id(cx)? == ItemId::AN_OLD_KEY.id()) && (obj.get_id(cx)? == 135)))
            || (((((obj.get_id(cx)? == 462) || (obj.get_id(cx)? == 463)) || (obj.get_id(cx)? == 462))
                || (obj.get_id(cx)? == 482))
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())))
            || ((obj.get_id(cx)? == 479) && (item.get_catalog_id(cx)? == ItemId::GLARIALS_PEBBLE.id())))
            || (((obj.get_id(cx)? >= 473) && (obj.get_id(cx)? <= 478))
                && (((item.get_catalog_id(cx)? == ItemId::WATER_RUNE.id())
                    || (item.get_catalog_id(cx)? == ItemId::AIR_RUNE.id()))
                    || (item.get_catalog_id(cx)? == ItemId::EARTH_RUNE.id()))))
            || ((obj.get_id(cx)? == 483) && (item.get_catalog_id(cx)? == ItemId::GLARIALS_AMULET.id())))
            || ((obj.get_id(cx)? == 485) && (item.get_catalog_id(cx)? == ItemId::GLARIALS_URN.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 480) && (item.get_catalog_id(cx)? == ItemId::LARGE_KEY.id()) {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_KEY.id(), Some(false))? {
                    do_gate_player_game_object(cx, player, obj).await?;
                }
            } else if (obj.get_id(cx)? == 479) && (item.get_catalog_id(cx)? == ItemId::GLARIALS_PEBBLE.id()) {
                mes(cx, &["you place the pebble in the gravestones small indent"])?;
                delay(cx, 3).await?;
                mes(cx, &["it fits perfectly"])?;
                delay(cx, 3).await?;
                if self.cant_go(cx, player)? {
                    mes(cx, &["but nothing happens"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                } else {
                    mes(cx, &["You hear a loud creek"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the stone slab slides back revealing a ladder down"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you climb down to an underground passage"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 631, 3305, false)?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 3 {
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                    }
                    return Ok(());
                }
            } else if (((obj.get_id(cx)? == 462) || (obj.get_id(cx)? == 463)) || (obj.get_id(cx)? == 462))
                || ((obj.get_id(cx)? == 482) && (item.get_catalog_id(cx)? == ItemId::ROPE.id()))
            {
                mes(cx, &["you tie one end of the rope around the tree"])?;
                delay(cx, 3).await?;
                mes(cx, &["you tie the other end into a loop"])?;
                delay(cx, 3).await?;
                mes(cx, &["and throw it towards the other dead tree"])?;
                delay(cx, 3).await?;
                if obj.get_id(cx)? == 462 {
                    mes(cx, &["the rope loops around the tree"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you lower yourself into the rapidly flowing stream"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 662, 467, false)?;
                    mes(cx, &["you manage to pull yourself over to the land mound"])?;
                    delay(cx, 3).await?;
                } else if obj.get_id(cx)? == 463 {
                    mes(cx, &["the rope loops around the tree"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you lower yourself into the rapidly flowing stream"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 659, 471, false)?;
                    mes(cx, &["you manage to pull yourself over to the land mound"])?;
                    delay(cx, 3).await?;
                } else if obj.get_id(cx)? == 482 {
                    mes(cx, &["you gently drop to the rock below"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["under the waterfall there is a secret passage"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 659, 3305, false)?;
                }
            } else if (obj.get_id(cx)? == 135) && (item.get_catalog_id(cx)? == ItemId::AN_OLD_KEY.id()) {
                do_door(cx, obj, player)?;
            } else if ((obj.get_id(cx)? >= 473) && (obj.get_id(cx)? <= 478))
                && (((item.get_catalog_id(cx)? == ItemId::WATER_RUNE.id())
                    || (item.get_catalog_id(cx)? == ItemId::AIR_RUNE.id()))
                    || (item.get_catalog_id(cx)? == ItemId::EARTH_RUNE.id()))
            {
                if !player
                    .get_cache(cx)?
                    .has_key(cx, Some(&format!("waterfall_{}_{}", obj.get_id(cx)?, item.get_catalog_id(cx)?)))?
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "you place the {} on the stand",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    player.message(cx, Some("the rune stone crumbles into dust"))?;
                    player.get_cache(cx)?.store(
                        cx,
                        Some(&format!("waterfall_{}_{}", obj.get_id(cx)?, item.get_catalog_id(cx)?)),
                        true,
                    )?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                } else {
                    player.message(
                        cx,
                        Some(&format!(
                            "you have already placed {}{} here",
                            self.article(cx, nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)?,
                            nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                        )),
                    )?;
                }
            } else if (obj.get_id(cx)? == 483) && (item.get_catalog_id(cx)? == ItemId::GLARIALS_AMULET.id()) {
                let mut flag: bool = false;
                // An air, a water and an earth rune on each of the six stands, a deliberate deviation (design §2, U184).
                for i in 473..=478 {
                    {
                        let mut y: i32 = ItemId::WATER_RUNE.id();
                        while y <= ItemId::EARTH_RUNE.id() {
                            if !player.get_cache(cx)?.has_key(cx, Some(&format!("waterfall_{}_{}", i, y)))? {
                                flag = true;
                            }
                            y += 1;
                        }
                    }
                }
                if flag {
                    mes(cx, &["you place the amulet around the statue"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["nothing happens"])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["you place the amulet around the statue"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you hear a loud rumble beneath you"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["the ground raises up before you"])?;
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 647, 3267, false)?;
                }
            } else if (obj.get_id(cx)? == 485) && (item.get_catalog_id(cx)? == ItemId::GLARIALS_URN.id()) {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    // lost info, but possible message
                    player.message(cx, Some("You have already completed this quest"))?;
                    return Ok(());
                }
                mes(cx, &["you carefully poor the ashes in the chalice"])?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GLARIALS_URN.id())?))?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::GLARIALS_URN_EMPTY.id(), 1)?;
                mes(cx, &["as you remove the baxtorian treasure"])?;
                delay(cx, 3).await?;
                mes(cx, &["the chalice remains standing"])?;
                delay(cx, 3).await?;
                mes(cx, &["inside you find a mithril case"])?;
                delay(cx, 3).await?;
                mes(cx, &["containing 40 seeds"])?;
                delay(cx, 3).await?;
                mes(cx, &["two diamond's and two gold bars"])?;
                delay(cx, 3).await?;
                player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
            }
            Ok(())
        })
    }
}
pub struct HADLEY {
    me: Weak<HADLEY>,
}
impl HADLEY {
    pub const ALL: i32 = -1;
    pub const WHAT_HAPPENED: i32 = 0;
    pub const WHERE_ELSE: i32 = 1;
    pub const IS_THERE_TREAS: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<HADLEY>> {
        Ok(Rc::new_cyclic(|me| HADLEY { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HADLEY> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
