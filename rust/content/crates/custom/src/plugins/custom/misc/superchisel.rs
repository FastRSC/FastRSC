// Translated from fastrsc/content/plugins/custom/misc/Superchisel.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::misc::reset_crystal::ResetCrystal;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::handlers::command_handler;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::commands::regular_player::RegularPlayer;
use fastrsc_content_common::plugins::authentic::npcs::varrock::reldo::Reldo;

pub struct Superchisel {
    me: Weak<Superchisel>,
}
impl Superchisel {
    pub fn new(cx: &Cx) -> Result<Rc<Superchisel>> {
        Ok(Rc::new_cyclic(|me| Superchisel { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Superchisel> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn tell_how_to_set_command(&self, cx: &Cx, player: Player, saved_command_number: i32) -> Result<()> {
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "To define a saved command here in the superchisel, type @mag@::defineslot{}",
                saved_command_number
            )),
        )?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some("followed by the full command string you would like saved & selectable here."),
        )?;
        Ok(())
    }
    pub fn load_saved_commands(&self, cx: &Cx, player: Player, menu: i32) -> Result<Arr<Option<String>>> {
        let saved_commands: Arr<Option<String>> = Arr::filled(5, None)?;
        for i in 0..saved_commands.len() {
            if player.get_cache(cx)?.has_key(cx, Some(&format!("savedcommand{}", (i + (menu * 5)))))? {
                saved_commands.set(
                    i,
                    Some(player.get_cache(cx)?.get_string(cx, &format!("savedcommand{}", (i + (menu * 5))))?),
                )?;
            } else {
                saved_commands.set(i, Some("(unset)".to_string()))?;
            }
        }
        return Ok(saved_commands.clone());
    }
    pub async fn handle_superchisel_quest_chat(
        &self,
        cx: &Cx,
        player: Player,
        superchisel_quest_state: i32,
        first_time_fluffs: bool,
        started_superchisel_quest: bool,
    ) -> Result<bool> {
        if superchisel_quest_state == (-1) {
            return Ok(true);
        }
        if superchisel_quest_state > 0 {
            // superchisel quest in progress
            match superchisel_quest_state {
                1 => {
                    mes(cx, &["You speak into the superchisel"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["Hey Reldo can you hear me"]).await?;
                    mes(cx, &["@yel@Reldo: What sorcery is this?"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["I'm speaking to you through a superchisel!"]).await?;
                    mes(cx, &["@yel@Reldo: ...a superchisel?"])?;
                    delay(cx, 3).await?;
                    say(
                        cx,
                        Some(player),
                        None,
                        &["Yes, to be honest, I'm not really sure what it is!", "But when I twiddle it, I feel super!"],
                    )
                    .await?;
                    mes(cx, &["@yel@Reldo: Fascinating...!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Reldo: I'd love to have a look at this artifact if you brought it by some time."])?;
                    delay(cx, 3).await?;
                    say(
                        cx,
                        Some(player),
                        None,
                        &[
                            "Sure, I'll see about doing that.",
                            "But I'm talking to you today because",
                            "I've heard you're the man in charge of census keeping",
                        ],
                    )
                    .await?;
                    mes(cx, &["@yel@Reldo: Yes, that is true."])?;
                    delay(cx, 3).await?;
                    say(
                        cx,
                        Some(player),
                        None,
                        &[
                            "Do you think you'd be able to tell me the names",
                            "of all players online at this moment then?",
                        ],
                    )
                    .await?;
                    mes(cx, &["@yel@Reldo: Uhm,... officially no."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Reldo: But if you let me see that \"superchisel\","])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Reldo: I'll see what we can work out."])?;
                    player.get_cache(cx)?.set(cx, "superchiselquest", 2)?;
                    return Ok(false);
                }
                2 => {
                    mes(cx, &["You speak into the superchisel"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["Hey Reldo can you hear me"]).await?;
                    mes(cx, &["@yel@Reldo: Yes, hello!"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["Could you tell me the names of all players online?"]).await?;
                    mes(cx, &["@yel@Reldo: I'm still quite keen to have a look at that thing!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Reldo: I'm waiting for you in the Palace library in Varrock"])?;
                    return Ok(false);
                }
                3 | 4 => {
                    // Portion of the quest where Reldo is holding the superchisel, so the player shouldn't have one to reach here.
                    mes(cx, &["You speak into the superchisel"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["Hey Reldo can you hear me"]).await?;
                    mes(cx, &["@yel@Reldo: Huh?? What's going on??"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Reldo: Is there ... a second superchisel?"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["Yeah actually I can get as many as I want"]).await?;
                    mes(cx, &["@yel@Reldo: ... How?"])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["I just kind of think about it and they appear in my knapsack."])
                        .await?;
                    mes(cx, &["@yel@Reldo: You must surely be a very powerful mage."])?;
                    delay(cx, 3).await?;
                    mes(
                        cx,
                        &[
                            "@yel@Reldo: Perhaps even one of the \"administrators\" this chisel keeps whispering to me about...",
                        ],
                    )?;
                    return Ok(false);
                }
                _ => {
                    mes(cx, &["Nothing interesting happens."])?;
                    return Ok(false);
                }
            }
        } else if first_time_fluffs || ((player.get_client_version(cx)? < 174) && (!started_superchisel_quest)) {
            mes(cx, &["You speak into the superchisel"])?;
            delay(cx, 3).await?;
            say(cx, Some(player), None, &["Uhm, Fluffs, are you in there?"]).await?;
            mes(cx, &["@yel@Fluffs: meow???"])?;
            delay(cx, 3).await?;
            say(cx, Some(player), None, &["Wow it's working!!!"]).await?;
            if player.get_client_version(cx)? < 174 {
                // Fluffs released 2003-07-28
                say(cx, Some(player), None, &["Hey do you know anything about online players in this version?"])
                    .await?;
                mes(cx, &["@yel@Fluffs: uhm.... no, I don't live there."])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@Fluffs: you really want to talk to someone local,"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@Fluffs: someone in charge of census taking"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@Fluffs: There's someone like that in Varrock,"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@Fluffs: smart guy named Reldo"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@Fluffs: I'm trying to convince Gerty to move out there some day"])?;
                delay(cx, 4).await?;
                mes(cx, &["@yel@Fluffs: Away from this podunk nowhere cottage"])?;
                delay(cx, 3).await?;
                mes(cx, &["@yel@Fluffs: closer to those of power and influence"])?;
                delay(cx, 4).await?;
                if nn(&config(cx)?)?.influence_instead_qp(cx)? {
                    say(cx, Some(player), None, &["Yes, well there certainly is Influence here"]).await?;
                }
                say(cx, Some(player), None, &["Thanks for the advice Fluffs,", "I'll try Reldo next time."]).await?;
                mes(cx, &["@yel@Fluffs: Mrrroeow."])?;
                player.get_cache(cx)?.set(cx, "superchiselquest", 1)?;
                return Ok(false);
            } else {
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GERTRUDES_CAT.id())? {
                    mes(cx, &["@yel@Fluffs: I'm literally right here"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Fluffs: stop speaking into that thing it's weird"])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["@yel@Fluffs: Well, I suppose working from home with Gertrude"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@yel@Fluffs: is better than caravanning around with you"])?;
                    delay(cx, 3).await?;
                }
            }
            player.get_cache(cx)?.set(cx, "superchiselfluffsuses", 0)?;
            delay(cx, 3).await?;
        }
        return Ok(true);
    }
}
impl OpInvTrigger for Superchisel {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let first_time: bool = !player.get_cache(cx)?.has_key(cx, Some("superchiseluses"))?;
            if first_time {
                player.get_cache(cx)?.set(cx, "superchiseluses", 1)?;
            } else {
                player.get_cache(cx)?.set(
                    cx,
                    "superchiseluses",
                    player.get_cache(cx)?.get_int(cx, "superchiseluses")? + 1,
                )?;
            }
            mes(cx, &["You twiddle the superchisel"])?;
            if first_time {
                delay(cx, 3).await?;
            }
            mes(cx, &["You remember your mother scolding you..."])?;
            if first_time {
                delay(cx, 3).await?;
            }
            mes(cx, &["@yel@Mum: Stop fidgeting! It's a bad habit!"])?;
            let first_time_fluffs: bool = player.get_cache(cx)?.has_key(cx, Some("superchiselfluffsuses"))?;
            let mut reldo_speak: bool = false;
            let startedsuperchiselquest: bool = player.get_cache(cx)?.has_key(cx, Some("superchiselquest"))?;
            let mut superchiselqueststate: i32 = 0;
            if startedsuperchiselquest {
                superchiselqueststate = player.get_cache(cx)?.get_int(cx, "superchiselquest")?;
            }
            let mut menu: i32 = 0;
            if ((player.get_client_version(cx)? >= 174) || (!first_time_fluffs)) && (!startedsuperchiselquest) {
                menu = multi_player_strs(
                    cx,
                    player,
                    &["Saved commands", "Saved commands 2", "ResetCrystal", "Fluffs", "Stop fidgeting!"],
                )
                .await?;
            } else {
                menu = multi_player_strs(
                    cx,
                    player,
                    &["Saved commands", "Saved commands 2", "ResetCrystal", "Reldo", "Stop fidgeting!"],
                )
                .await?;
                reldo_speak = true;
            }
            'sw2: {
                match menu {
                    // Saved commands
                    0 | 1 => {
                        let saved_commands: Arr<Option<String>> = self.load_saved_commands(cx, player, menu)?;
                        let command_choice: i32 = multi(cx, player, None, &saved_commands.to_vec()).await?;
                        if command_choice == (-1) {
                            break 'sw2;
                        }
                        if fastrsc_java::string::equals_ignore_case(
                            &nn(&saved_commands.get(command_choice)?)?,
                            "(unset)",
                        ) {
                            self.tell_how_to_set_command(cx, player, command_choice + (menu * 5))?;
                        } else {
                            command_handler::handle_command_string(
                                cx,
                                player,
                                saved_commands.get(command_choice)?.as_deref(),
                            )
                            .await?;
                        }
                    }
                    2 => {
                        // Reset Crystal
                        ResetCrystal::do_reset_crystal(cx, player, false).await?;
                    }
                    3 => {
                        // Fluffs / Reldo
                        let allowed_to_query: bool = self
                            .handle_superchisel_quest_chat(
                                cx,
                                player,
                                superchiselqueststate,
                                first_time_fluffs,
                                startedsuperchiselquest,
                            )
                            .await?;
                        if player.get_cache(cx)?.has_key(cx, Some("superchiselfluffsuses"))? {
                            player.get_cache(cx)?.set(
                                cx,
                                "superchiselfluffsuses",
                                player.get_cache(cx)?.get_int(cx, "superchiselfluffsuses")? + 1,
                            )?;
                        } else {
                            player.get_cache(cx)?.set(cx, "superchiselfluffsuses", 1)?;
                        }
                        if allowed_to_query {
                            if reldo_speak {
                                player.player_server_message(cx, MessageType::QUEST, Some("After consulting with Traiborn, Reldo relays a list of all players currently online:"))?;
                            } else {
                                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GERTRUDES_CAT.id())? {
                                    player.player_server_message(cx, MessageType::QUEST, Some("Fluffs seems offended that you won't stroke her, but meows the names of all players online anyway:"))?;
                                } else {
                                    player.player_server_message(cx, MessageType::QUEST, Some("Fluffs meows through the superchisel and you think can hear the names of all players online???"))?;
                                    // what is happening
                                }
                            }
                            RegularPlayer::query_online_players(cx, player, true, false)?;
                        }
                    }
                    4 => {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You put the superchisel back in your sack..."),
                        )?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::SUPERCHISEL.id());
    }
}
impl UseInvTrigger for Superchisel {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // mes("It does kind of look like those would go together, eh?");
            // THIS IS ALL MADE UP.
            // IT IS NOT BASED ON REAL RSC DATA.
            // IT IS A BASELESS GUESS.
            // PLEASE DO NOT MISTAKE THIS WITH THE AUTHENTIC BEHAVIOUR OF THE SUPER CHISEL.
            // -- LOGG 2022-03-17
            let mut not_superchisel: Item = item1;
            if item1.get_catalog_id(cx)? == ItemId::SUPERCHISEL.id() {
                not_superchisel = item2;
            }
            if not_superchisel.get_catalog_id(cx)? == ItemId::BALL_OF_WOOL.id() {
                let choice: i32 = multi_player_strs(
                    cx,
                    player,
                    &[
                        "Make stringed amulet",
                        "Spawn uncut gems",
                        "Spawn cut gems",
                        "Give crafting tools",
                        "Give gold bars",
                    ],
                )
                .await?;
                match choice {
                    0 => {
                        let what_kind_of_amulet: i32 =
                            multi_player_strs(cx, player, &["Gold", "Sapphire", "Emerald", "Ruby", "Diamond"]).await?;
                        match what_kind_of_amulet {
                            0 => {
                                give(cx, Some(player), ItemId::GOLD_AMULET.id(), 1)?;
                                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 30 * 4, true)?;
                            }
                            1 => {
                                give(cx, Some(player), ItemId::SAPPHIRE_AMULET.id(), 1)?;
                                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 65 * 4, true)?;
                            }
                            2 => {
                                give(cx, Some(player), ItemId::EMERALD_AMULET.id(), 1)?;
                                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 70 * 4, true)?;
                            }
                            3 => {
                                give(cx, Some(player), ItemId::RUBY_AMULET.id(), 1)?;
                                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 85 * 4, true)?;
                            }
                            4 => {
                                give(cx, Some(player), ItemId::DIAMOND_AMULET.id(), 1)?;
                                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 100 * 4, true)?;
                            }
                            _ => {}
                        }
                        give(cx, Some(player), ItemId::UNCUT_SAPPHIRE.id(), 3)?;
                        give(cx, Some(player), ItemId::UNCUT_EMERALD.id(), 3)?;
                        give(cx, Some(player), ItemId::UNCUT_RUBY.id(), 3)?;
                        give(cx, Some(player), ItemId::UNCUT_DIAMOND.id(), 3)?;
                    }
                    1 => {
                        give(cx, Some(player), ItemId::UNCUT_SAPPHIRE.id(), 3)?;
                        give(cx, Some(player), ItemId::UNCUT_EMERALD.id(), 3)?;
                        give(cx, Some(player), ItemId::UNCUT_RUBY.id(), 3)?;
                        give(cx, Some(player), ItemId::UNCUT_DIAMOND.id(), 3)?;
                    }
                    2 => {
                        give(cx, Some(player), ItemId::SAPPHIRE.id(), 3)?;
                        give(cx, Some(player), ItemId::EMERALD.id(), 3)?;
                        give(cx, Some(player), ItemId::RUBY.id(), 3)?;
                        give(cx, Some(player), ItemId::DIAMOND.id(), 3)?;
                    }
                    3 => {
                        let tool_choice: i32 =
                            multi_player_strs(cx, player, &["Ball of Wool", "Moulds", "Chisel"]).await?;
                        match tool_choice {
                            0 => {
                                give(cx, Some(player), ItemId::BALL_OF_WOOL.id(), 1)?;
                            }
                            1 => {
                                give(cx, Some(player), ItemId::RING_MOULD.id(), 1)?;
                                give(cx, Some(player), ItemId::NECKLACE_MOULD.id(), 1)?;
                                give(cx, Some(player), ItemId::AMULET_MOULD.id(), 1)?;
                            }
                            2 => {
                                give(cx, Some(player), ItemId::CHISEL.id(), 1)?;
                            }
                            _ => {}
                        }
                        give(cx, Some(player), ItemId::GOLD_BAR.id(), 10)?;
                    }
                    4 => {
                        give(cx, Some(player), ItemId::GOLD_BAR.id(), 10)?;
                    }
                    _ => {}
                }
            } else if not_superchisel.get_catalog_id(cx)? == ItemId::UNCUT_SAPPHIRE.id() {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNCUT_SAPPHIRE.id())?))?
                    > ((-1) as i64)
                {
                    give(cx, Some(player), ItemId::SAPPHIRE.id(), 1)?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 50 * 4, true)?;
                }
            } else if not_superchisel.get_catalog_id(cx)? == ItemId::UNCUT_EMERALD.id() {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNCUT_EMERALD.id())?))?
                    > ((-1) as i64)
                {
                    give(cx, Some(player), ItemId::EMERALD.id(), 1)?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, (67.5 * 4.0) as i32, true)?;
                }
            } else if not_superchisel.get_catalog_id(cx)? == ItemId::UNCUT_RUBY.id() {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNCUT_RUBY.id())?))?
                    > ((-1) as i64)
                {
                    give(cx, Some(player), ItemId::RUBY.id(), 1)?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 85 * 4, true)?;
                }
            } else if not_superchisel.get_catalog_id(cx)? == ItemId::UNCUT_DIAMOND.id() {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNCUT_DIAMOND.id())?))?
                    > ((-1) as i64)
                {
                    give(cx, Some(player), ItemId::DIAMOND.id(), 1)?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, (107.5 * 4.0) as i32, true)?;
                }
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok((((compare_items_ids(cx, item1, item2, ItemId::BALL_OF_WOOL.id(), ItemId::SUPERCHISEL.id())?
            || compare_items_ids(cx, item1, item2, ItemId::SUPERCHISEL.id(), ItemId::UNCUT_SAPPHIRE.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::SUPERCHISEL.id(), ItemId::UNCUT_EMERALD.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::SUPERCHISEL.id(), ItemId::UNCUT_RUBY.id())?)
            || compare_items_ids(cx, item1, item2, ItemId::SUPERCHISEL.id(), ItemId::UNCUT_DIAMOND.id())?);
    }
}
impl UseNpcTrigger for Superchisel {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("superchiselquest"))? {
                let chiselqueststate: i32 = player.get_cache(cx)?.get_int(cx, "superchiselquest")?;
                if chiselqueststate >= 2 {
                    Reldo::superchisel_quest_dialogue(cx, player, npc, chiselqueststate).await?;
                    return Ok(());
                }
            }
            player.message(cx, Some("Nothing interesting happens."))?;
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        // staff_item_superchisel off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        return Ok(((player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "superchisel")?)
            && (item.get_catalog_id(cx)? == ItemId::SUPERCHISEL.id()))
            && (npc.get_id(cx)? == NpcId::RELDO.id()));
    }
}
