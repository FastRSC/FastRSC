// Translated from fastrsc/content/plugins/authentic/npcs/entrana/HighPriestOfEntrana.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct HighPriestOfEntrana {
    me: Weak<HighPriestOfEntrana>,
}
impl HighPriestOfEntrana {
    pub fn new(cx: &Cx) -> Result<Rc<HighPriestOfEntrana>> {
        Ok(Rc::new_cyclic(|me| HighPriestOfEntrana { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HighPriestOfEntrana> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn entrana_priest_dialogue(cx: &Cx, player: Player, mut n: Option<Npc>, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            npcsay(cx, Some(player), n, &["Many greetings welcome to our fair island"]).await?;
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? >= 2 {
                say(cx, Some(player), n, &["Hello, I am in search of the holy grail"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "The object of which you speak did once pass through holy entrana",
                        "I know not where it is now",
                        "Nor do I really care",
                    ],
                )
                .await?;
                n = ifnearvisnpc(cx, Some(player), NpcId::CRONE.id(), 20)?;
                if n.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Wait!",
                            "Did you say the grail?",
                            "You are a grail knight yes?",
                            "Well you'd better hurry, a fisher king is in pain",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), n, &["Well I would but I don't know where I am going"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Go to where the six heads face", "blow the whistle and away you go"],
                    )
                    .await?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? == 2 {
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL,
                            3,
                        )?;
                    }
                    let menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "What are the six heads?",
                            "What's a fisher king?",
                            "Ok I will go searching",
                            "What do you mean by the whistle?",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(cx, player, n, EntranaPriest::SIX_HEADS))
                            .await?;
                    } else if menu == 1 {
                        Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(
                            cx,
                            player,
                            n,
                            EntranaPriest::FISHER_KING,
                        ))
                        .await?;
                    } else if menu == 3 {
                        Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(cx, player, n, EntranaPriest::WHISTLE))
                            .await?;
                    }
                }
                return Ok(());
            } else {
                npcsay(cx, Some(player), n, &["enjoy your stay hear", "May it be spiritually uplifting"]).await?;
            }
        }
        match c_id {
            EntranaPriest::FISHER_KING => {
                npcsay(cx, Some(player), n, &["The fisher king is the owner and slave of the grail"]).await?;
                say(cx, Some(player), n, &["What are the four heads?"]).await?;
            }
            //authentic from replay ended dialogue
            EntranaPriest::SIX_HEADS => {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "The six  stone heads have appeared just recently in the world",
                        "They all face the point of realm crossing",
                        "Find where two of the heads face",
                        "And you should be able to pinpoint where it is",
                    ],
                )
                .await?;
                let m: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    n,
                    false,
                    &[
                        "What's a fisher king?",
                        "Ok I will go searching",
                        "What do you mean by the whistle?",
                        "the point of realm crossing?",
                    ],
                )
                .await?;
                //do not send over
                if m == 0 {
                    say(cx, Some(player), n, &["What's a fisher king?"]).await?;
                    Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(cx, player, n, EntranaPriest::FISHER_KING))
                        .await?;
                } else if m == 1 {
                    say(cx, Some(player), n, &["Ok I will go searching"]).await?;
                } else if m == 2 {
                    say(cx, Some(player), n, &["What do you mean by the whistle?"]).await?;
                    Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(cx, player, n, EntranaPriest::WHISTLE))
                        .await?;
                } else if m == 3 {
                    say(cx, Some(player), n, &["The point of realm crossing"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "The realm of the fisher king is not quite of this reality",
                            "It is of a reality very close to ours though",
                            "Where it's easiest to cross that is a point of realm crossing",
                        ],
                    )
                    .await?;
                }
            }
            EntranaPriest::WHISTLE => {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "You don't know about the whistles yet?",
                        "the whistles are easy",
                        "You will need one to get to and from the fisher king's realm",
                        "they reside in a haunted manor house in Misthalin",
                        "though you may not perceive them unless you carry something",
                        "From the realm of the fisher king",
                    ],
                )
                .await?;
                let m1: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    n,
                    false,
                    &["What are the four heads?", "What's a fisher king?", "Ok I will go searching"],
                )
                .await?;
                //do not send over
                if m1 == 0 {
                    say(cx, Some(player), n, &["What are the six heads?"]).await?;
                    Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(cx, player, n, EntranaPriest::SIX_HEADS))
                        .await?;
                } else if m1 == 1 {
                    say(cx, Some(player), n, &["What's a fisher king?"]).await?;
                    Box::pin(HighPriestOfEntrana::entrana_priest_dialogue(cx, player, n, EntranaPriest::FISHER_KING))
                        .await?;
                } else if m1 == 2 {
                    say(cx, Some(player), n, &["Ok I will go searching"]).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl TalkNpcTrigger for HighPriestOfEntrana {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::HIGH_PRIEST_OF_ENTRANA.id() {
                HighPriestOfEntrana::entrana_priest_dialogue(cx, player, Some(n), -1).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HIGH_PRIEST_OF_ENTRANA.id());
    }
}
pub struct EntranaPriest {
    me: Weak<EntranaPriest>,
}
impl EntranaPriest {
    pub const FISHER_KING: i32 = 0;
    pub const SIX_HEADS: i32 = 1;
    pub const WHISTLE: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<EntranaPriest>> {
        Ok(Rc::new_cyclic(|me| EntranaPriest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<EntranaPriest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
