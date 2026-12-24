// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/CommunityInstructor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CommunityInstructor {
    me: Weak<CommunityInstructor>,
    pub how_to_communicate: Field<String>,
    pub are_there_rules: Field<String>,
    pub goodbye: Field<String>,
    pub global_chat: Field<String>,
}
impl CommunityInstructor {
    pub fn new(cx: &Cx) -> Result<Rc<CommunityInstructor>> {
        #[allow(unused_mut)]
        let mut this_how_to_communicate: String = "How can I communicate with other players?".to_string();
        #[allow(unused_mut)]
        let mut this_are_there_rules: String = "Are there rules on ingame behaviour?".to_string();
        #[allow(unused_mut)]
        let mut this_goodbye: String = "goodbye then".to_string();
        #[allow(unused_mut)]
        let mut this_global_chat: String = "Is there a global chat?".to_string();
        Ok(Rc::new_cyclic(|me| CommunityInstructor {
            me: me.clone(),
            how_to_communicate: Field::new(this_how_to_communicate),
            are_there_rules: Field::new(this_are_there_rules),
            goodbye: Field::new(this_goodbye),
            global_chat: Field::new(this_global_chat),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CommunityInstructor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn communicate_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "typing in the game window will bring up chat",
                "Which players in the nearby area will be able to see",
                "If you want to speak to a particular friend anywhere in the game",
                "You will be able to select the smiley face icon",
                "then click to add a friend, and type in your friend's name",
                "If that player is logged in on the same world as you",
                "their name will go green",
                "If they are logged in on a different world their name will go yellow",
                "clicking on their name will allow you to send a message",
            ],
        )
        .await?;
        let options: List<String> = self.create_multi_menu(cx, self.how_to_communicate.get())?;
        let menu: i32 = multi(cx, player, Some(n), &options.to_array().to_vec()).await?;
        // A deliberate deviation (design §2, U12): an unanswered menu ends the dialogue.
        if menu == (-1) {
            return Ok(());
        }
        if options.get(menu)? == self.are_there_rules.get().as_str() {
            Box::pin(self.behaviour_dialogue(cx, player, n)).await?;
        } else if options.get(menu)? == self.goodbye.get().as_str() {
            npcsay(cx, Some(player), Some(n), &["Good luck"]).await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 100)
            {
                player.get_cache(cx)?.set(cx, "tutorial", 100)?;
            }
        } else if nn(&config(cx)?)?.want_global_chat(cx)? && (options.get(menu)? == self.global_chat.get().as_str()) {
            Box::pin(self.global_chat_dialog(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn behaviour_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Yes you should read the rules of conduct on our front page",
                "To make sure you do nothing to get yourself banned",
                "but as general guide always try to be courteous to people in game",
                "Remember the people in the game are real people somewhere",
                "With real feelings",
                "If you go round being abusive or causing trouble",
                "your character could quickly be the one in trouble",
            ],
        )
        .await?;
        let options: List<String> = self.create_multi_menu(cx, self.are_there_rules.get())?;
        let menu: i32 = multi(cx, player, Some(n), &options.to_array().to_vec()).await?;
        // A deliberate deviation (design §2, U12): an unanswered menu ends the dialogue.
        if menu == (-1) {
            return Ok(());
        }
        if options.get(menu)? == self.how_to_communicate.get().as_str() {
            Box::pin(self.communicate_dialogue(cx, player, n)).await?;
        } else if options.get(menu)? == self.goodbye.get().as_str() {
            npcsay(cx, Some(player), Some(n), &["Good luck"]).await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 100)
            {
                player.get_cache(cx)?.set(cx, "tutorial", 100)?;
            }
        } else if nn(&config(cx)?)?.want_global_chat(cx)? && (options.get(menu)? == self.global_chat.get().as_str()) {
            Box::pin(self.global_chat_dialog(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn global_chat_dialog(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let global_cooldown_seconds: i32 = nn(&config(cx)?)?.global_message_cooldown(cx)? / 1000;
        // Figure out global chat minutes/second cooldown
        let minutes: i32 = global_cooldown_seconds / 60;
        let seconds: i32 = global_cooldown_seconds % 60;
        // Figure out a String for the time
        let mut cooldown: String = "".to_string();
        if global_cooldown_seconds > 0 {
            if minutes > 0 {
                cooldown = format!("{}{} minutes", cooldown.clone(), minutes);
                if seconds > 0 {
                    cooldown = format!("{} and {} seconds", cooldown.clone(), seconds);
                }
            } else {
                cooldown = format!("{}{} seconds", cooldown.clone(), seconds);
            }
        }
        let global_total_level: i32 = nn(&config(cx)?)?.global_message_total_level_req(cx)?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "Why yes",
                "You can talk to everyone on the server at once",
                "All you have to do is start your message with ::g",
                "There are a couple caveats though",
                "Firstly, you cannot use global chat until you leave this island",
            ],
        )
        .await?;
        if global_total_level > 0 {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[Some(format!(
                    "Secondly, you must reach a total skill level of {} to speak in global chat",
                    global_total_level
                ))],
            )
            .await?;
        }
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "And lastly, remember that everyone can see your messages!",
                "Make sure that you're following all the rules and behaving yourself",
                "Nobody wants to see spam in global chat either, I'm sure you'll agree",
            ],
        )
        .await?;
        if global_cooldown_seconds > 0 {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    Some("To help alleviate this...".to_string()),
                    Some(format!("...players can only send global chat messages every {}", cooldown)),
                ],
            )
            .await?;
        }
        let options: List<String> = self.create_multi_menu(cx, self.global_chat.get())?;
        let menu: i32 = multi(cx, player, Some(npc), &options.to_array().to_vec()).await?;
        // A deliberate deviation (design §2, U12): an unanswered menu ends the dialogue.
        if menu == (-1) {
            return Ok(());
        }
        if options.get(menu)? == self.how_to_communicate.get().as_str() {
            Box::pin(self.communicate_dialogue(cx, player, npc)).await?;
        } else if options.get(menu)? == self.are_there_rules.get().as_str() {
            Box::pin(self.behaviour_dialogue(cx, player, npc)).await?;
        } else if options.get(menu)? == self.goodbye.get().as_str() {
            npcsay(cx, Some(player), Some(npc), &["Good luck"]).await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 100)
            {
                player.get_cache(cx)?.set(cx, "tutorial", 100)?;
            }
        }
        Ok(())
    }
    /// Create the array for the multi menu
    /// @param justSelected The dialog choice that was just selected.
    /// @return The array of options to use for the multi menu
    pub fn create_multi_menu(&self, cx: &Cx, just_selected: String) -> Result<List<String>> {
        let options: List<String> = List::new();
        // Add the authentic options
        options.add(self.how_to_communicate.get());
        options.add(self.are_there_rules.get());
        options.add(self.goodbye.get());
        /*
        Add the option to ask about global chat if the config is enabled.
        We only want to add this option if global chat itself is enabled, not just the global friend
        This way, we can keep the authentic feel of Preservation-style worlds that choose to still
        enable global friend.
         */
        if nn(&config(cx)?)?.want_global_chat(cx)? {
            options.add_at(2, self.global_chat.get())?;
        }
        // Remove the option that was just selected
        options.remove(&just_selected.clone());
        return Ok(options.clone());
    }
}
impl TalkNpcTrigger for CommunityInstructor {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "You're almost ready to go out into the main game area",
                    "When you get out there",
                    "You will be able to interact with thousands of other players",
                ],
            )
            .await?;
            let options: List<String> = self.create_multi_menu(cx, self.goodbye.get())?;
            let menu: i32 = multi(cx, player, Some(n), &options.to_array().to_vec()).await?;
            if menu == 0 {
                self.communicate_dialogue(cx, player, n).await?;
            } else if menu == 1 {
                self.behaviour_dialogue(cx, player, n).await?;
            } else if nn(&config(cx)?)?.want_global_chat(cx)? && (menu == 2) {
                self.global_chat_dialog(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::COMMUNITY_INSTRUCTOR.id());
    }
}
/*
 * Tutorial island community instructor
 */
