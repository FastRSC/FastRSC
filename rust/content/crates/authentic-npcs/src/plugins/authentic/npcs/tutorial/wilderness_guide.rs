// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/WildernessGuide.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WildernessGuide {
    me: Weak<WildernessGuide>,
}
impl WildernessGuide {
    pub fn new(cx: &Cx) -> Result<Rc<WildernessGuide>> {
        Ok(Rc::new_cyclic(|me| WildernessGuide { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WildernessGuide> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn options_dialogue_where(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["Where is this wilderness?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Once you get into the main playing area head north",
                "then you will eventually reach the wilderness",
                "The deeper you venture into the wilderness",
                "The greater the level range of players who can attack you",
                "So if you go in really deep",
                "Players much stronger than you can attack you",
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn options_dialogue_die(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["What happens when I die?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "normally when you die",
                "you will lose all of the items in your inventory",
                "Except the three most valuable",
                "You never keep stackable items like coins and runes",
                "which is why it is a good idea to leave things in the bank",
                "However if you attack another player",
                "You get a skull above your head for twenty minutes",
                "If you die with a skull above your head you lose your entire inventory",
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn options_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let menu: i32 = multi_player_npc_bool_strs(
            cx,
            player,
            Some(n),
            false,
            &["Where is this wilderness?", "What happens when I die?"],
        )
        .await?;
        if menu == 0 {
            self.options_dialogue_where(cx, player, n).await?;
            self.options_dialogue_die(cx, player, n).await?;
        } else if menu == 1 {
            self.options_dialogue_die(cx, player, n).await?;
            self.options_dialogue_where(cx, player, n).await?;
        }
        if menu != (-1) {
            npcsay(cx, Some(player), Some(n), &["Now proceed through the next door"]).await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 70)
            {
                player.get_cache(cx)?.set(cx, "tutorial", 70)?;
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for WildernessGuide {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Hi are you someone who likes to fight other players?",
                    "Granted it has big risks",
                    "but it can be very rewarding too",
                ],
            )
            .await?;
            let menu: i32 =
                multi(cx, player, Some(n), &["Yes I'm up for a bit of a fight", "I'd prefer to avoid that"]).await?;
            if menu == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Then the wilderness is the place for you",
                        "That is the area of the game where you can attack other players",
                        "Be careful though",
                        "Other players can be a lot more dangerous than monsters",
                        "they will be much more persistant in chasing after you",
                        "Especially when they hunt in groups",
                    ],
                )
                .await?;
                self.options_dialogue(cx, player, n).await?;
            } else if menu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Then don't stray into the wilderness",
                        "That is the area of the game where you can attack other players",
                    ],
                )
                .await?;
                self.options_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WILDERNESS_GUIDE.id());
    }
}
/*
 * Tutorial island wilderness guide
 */
