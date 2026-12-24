// Translated from fastrsc/content/plugins/authentic/npcs/dwarvenmine/Thordur.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Thordur {
    me: Weak<Thordur>,
}
impl Thordur {
    pub const WANTED_SAY_HI: i32 = 0;
    pub const WHO_ARE_YOU: i32 = 1;
    pub const LIKE_IT_HERE: i32 = 2;
    pub const WHAT_DO_YOU_DO: i32 = 3;
    pub const NICE_TO_MEET_YOU: i32 = 4;
    pub const PRISON_BAD_PLAYERS: i32 = 5;
    pub const CAN_I_VISIT: i32 = 6;
    pub const HAVE_TO_GO: i32 = 7;
    pub const CAN_I_BUY_IT: i32 = 8;
    pub const BE_RIGHT_BACK: i32 = 9;
    pub fn new(cx: &Cx) -> Result<Rc<Thordur>> {
        Ok(Rc::new_cyclic(|me| Thordur { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Thordur> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn thordur_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        match c_id {
            Thordur::WANTED_SAY_HI => {
                npcsay(cx, Some(player), Some(n), &["Well hello there"]).await?;
            }
            Thordur::WHO_ARE_YOU => {
                npcsay(cx, Some(player), Some(n), &["I am Thordur though names don't mean much"]).await?;
                let opts: i32 =
                    multi(cx, player, Some(n), &["So what do you do", "Do you like it here?", "Nice to meet you"])
                        .await?;
                if opts == 0 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::WHAT_DO_YOU_DO)).await?;
                } else if opts == 1 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::LIKE_IT_HERE)).await?;
                } else if opts == 2 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::NICE_TO_MEET_YOU)).await?;
                }
            }
            Thordur::LIKE_IT_HERE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Yes, its nice and quiet", "I get visitors once in a while", "this place is home to me"],
                )
                .await?;
                let opts1: i32 = multi(cx, player, Some(n), &["Visitors? what do you do?", "Nice to meet you"]).await?;
                if opts1 == 0 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::WHAT_DO_YOU_DO)).await?;
                } else if opts1 == 1 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::NICE_TO_MEET_YOU)).await?;
                }
            }
            Thordur::WHAT_DO_YOU_DO => {
                npcsay(cx, Some(player), Some(n), &["I run a tourist attraction called the Black Hole"]).await?;
                let opts2: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Oooh fancy, tell me more",
                        "You mean like the prison where bad players are sent?",
                        "Sounds good, how can I visit it?",
                    ],
                )
                .await?;
                if opts2 == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well back in the day players tried",
                            "to play unfairly and get advantage over other",
                            "players, so moderators would trap them in the void space,",
                            "often refered as the Black Hole",
                        ],
                    )
                    .await?;
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::PRISON_BAD_PLAYERS)).await?;
                } else if opts2 == 1 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::PRISON_BAD_PLAYERS)).await?;
                } else if opts2 == 2 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::CAN_I_VISIT)).await?;
                }
            }
            Thordur::NICE_TO_MEET_YOU => {
                npcsay(cx, Some(player), Some(n), &["Nice to meet you too"]).await?;
            }
            Thordur::PRISON_BAD_PLAYERS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "The prison used to be an old style of prisoning players",
                        "who abused the rules",
                        "Nowadays they use other methods",
                        "My place allows players experience the void, allowing them",
                        "to make it back here",
                    ],
                )
                .await?;
                let opts3: i32 =
                    multi(cx, player, Some(n), &["I see, so can I visit the Black Hole", "I have to go"]).await?;
                if opts3 == 0 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::CAN_I_VISIT)).await?;
                } else if opts3 == 1 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::HAVE_TO_GO)).await?;
                }
            }
            Thordur::CAN_I_VISIT => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You will need a special disk that allows you to get there",
                        "and when you want to come back just spin it",
                    ],
                )
                .await?;
                let opts4: i32 =
                    multi(cx, player, Some(n), &["So about this disk, can I buy it?", "I'll be right back"]).await?;
                if opts4 == 0 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::CAN_I_BUY_IT)).await?;
                } else if opts4 == 1 {
                    Box::pin(self.thordur_dialogue(cx, player, n, Thordur::BE_RIGHT_BACK)).await?;
                }
            }
            Thordur::HAVE_TO_GO => {
                npcsay(cx, Some(player), Some(n), &["Ok, have a nice day"]).await?;
            }
            Thordur::CAN_I_BUY_IT => {
                npcsay(cx, Some(player), Some(n), &["I sell the disks for 10 coins", "Would you like to buy one?"])
                    .await?;
                let opts5: i32 = multi(cx, player, Some(n), &["Yes please", "No thankyou"]).await?;
                if opts5 == 0 {
                    if !ifheld(cx, player, ItemId::COINS.id(), 10)? {
                        say(cx, Some(player), Some(n), &["Oh dear I don't actually seem to have enough money"]).await?;
                    } else {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 10)?))?;
                        give(cx, Some(player), ItemId::DISK_OF_RETURNING.id(), 1)?;
                        player.message(cx, Some("Thordur hands you a special disk"))?;
                        delay(cx, 2).await?;
                        say(cx, Some(player), Some(n), &["Thank you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "If you ever happen to lose the disk whilst being in the Black Hole,",
                                "the magical pool on the other side will allow you",
                                "to safely return here",
                            ],
                        )
                        .await?;
                    }
                } else if opts5 == 1 {
                    // NOTHING
                }
            }
            Thordur::BE_RIGHT_BACK => {
                npcsay(cx, Some(player), Some(n), &["Ok"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Thordur {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["Hello"]).await?;
            npcsay(cx, Some(player), Some(n), &["Hello adventurer", "What brings you to this place?"]).await?;
            let opts: i32 = multi(
                cx,
                player,
                Some(n),
                &["I just wanted to come by and say Hi", "Who are you?", "Do you like it here?"],
            )
            .await?;
            if opts == 0 {
                self.thordur_dialogue(cx, player, n, Thordur::WANTED_SAY_HI).await?;
            } else if opts == 1 {
                self.thordur_dialogue(cx, player, n, Thordur::WHO_ARE_YOU).await?;
            } else if opts == 2 {
                self.thordur_dialogue(cx, player, n, Thordur::LIKE_IT_HERE).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::THORDUR.id());
    }
}
