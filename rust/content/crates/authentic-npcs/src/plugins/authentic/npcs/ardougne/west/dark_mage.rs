// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/west/DarkMage.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;

pub struct DarkMage {
    me: Weak<DarkMage>,
}
impl DarkMage {
    pub fn new(cx: &Cx) -> Result<Rc<DarkMage>> {
        Ok(Rc::new_cyclic(|me| DarkMage { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DarkMage> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for DarkMage {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::DARK_MAGE.id() {
                if nn(&config(cx)?)?.want_combat_odyssey(cx)? {
                    let current_tier: i32 = CombatOdyssey::get_current_tier(cx, player)?;
                    if (current_tier == 3) && CombatOdyssey::is_tier_completed(cx, player)? {
                        if CombatOdyssey::biggum_missing(cx).await? {
                            return Ok(());
                        }
                        let new_tier: i32 = 4;
                        CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                        npcsay(cx, Some(player), Some(n), &["Why do you interrupt me traveller?"]).await?;
                        say(cx, Some(player), Some(n), &["Grew sent me here on the next part of Radimus' quest"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah, you're one of those",
                                "My brutish associate to the south asked me to give you this",
                                "A rather primitive weapon if you ask me",
                            ],
                        )
                        .await?;
                        CombatOdyssey::give_rewards(cx, player, n).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Now, for the things I'm supposed to send you off to kill"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                .get_tasks_and_counts(cx)?
                                .to_vec(),
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Afterwards, come back to see me again"]).await?;
                        CombatOdyssey::biggum_say(
                            cx,
                            player,
                            arr![Some("Biggum keeps track, Biggum big help!".to_string()),],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Begone, and take your green friend with you before I turn him into a newt"],
                        )
                        .await?;
                        return Ok(());
                    } else if (current_tier == 4) && CombatOdyssey::is_tier_completed(cx, player)? {
                        if CombatOdyssey::biggum_missing(cx).await? {
                            return Ok(());
                        }
                        let new_tier: i32 = 5;
                        CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Welcome back traveller", "The last thing you need to kill before I send you off is"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                .get_tasks_and_counts(cx)?
                                .to_vec(),
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Take these, they might help"]).await?;
                        CombatOdyssey::give_rewards(cx, player, n).await?;
                        npcsay(cx, Some(player), Some(n), &["Afterwards, go see Hazelmere the gnome"]).await?;
                        return Ok(());
                    }
                }
                say(cx, Some(player), Some(n), &["hello there"]).await?;
                npcsay(cx, Some(player), Some(n), &["why do do you interupt me traveller?"]).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? != (-1) {
                    say(cx, Some(player), Some(n), &["i'm just looking around"]).await?;
                    npcsay(cx, Some(player), Some(n), &["there's nothing to see here", "just despair and death"])
                        .await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["i just wondered what you're doing?"]).await?;
                npcsay(cx, Some(player), Some(n), &["i experiment with dark magic", "it's a dangerous craft"]).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STAFF_OF_IBAN_BROKEN.id(), Some(false))? {
                    say(cx, Some(player), Some(n), &["could you fix this staff?"]).await?;
                    player.message(cx, Some("you show the mage your staff of iban"))?;
                    npcsay(cx, Some(player), Some(n), &["almighty zamorak! the staff of iban!"]).await?;
                    say(cx, Some(player), Some(n), &["can you fix it?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "this truly is dangerous magic traveller",
                            "i can fix it, but it will cost you",
                            "the process could kill me",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["how much?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["200,000 gold pieces, not a penny less"]).await?;
                    let menu: i32 = multi(cx, player, Some(n), &["no chance, that's ridiculous", "ok then"]).await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["fine by me"]).await?;
                    } else if menu == 1 {
                        if !ifheld(cx, player, ItemId::COINS.id(), 200000)? {
                            player.message(cx, Some("you don't have enough money"))?;
                            say(cx, Some(player), Some(n), &["oops, i'm a bit short"]).await?;
                        } else {
                            mes(cx, &["you give the mage 200,000 coins"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["and the staff of iban"])?;
                            delay(cx, 3).await?;
                            if player.get_carried_items(cx)?.remove_items(
                                cx,
                                &[
                                    Item::new_i32_i32(cx, ItemId::COINS.id(), 200000)?,
                                    Item::new(cx, ItemId::STAFF_OF_IBAN_BROKEN.id())?,
                                ],
                            )? {
                                player.message(cx, Some("the mage fixes the staff and returns it to you"))?;
                                give(cx, Some(player), ItemId::STAFF_OF_IBAN.id(), 1)?;
                                say(cx, Some(player), Some(n), &["thanks mage"]).await?;
                                npcsay(cx, Some(player), Some(n), &["you be carefull with that thing"]).await?;
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DARK_MAGE.id());
    }
}
