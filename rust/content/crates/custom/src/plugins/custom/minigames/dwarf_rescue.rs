// Translated from fastrsc/content/plugins/custom/minigames/DwarfRescue.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DwarfRescue {
    me: Weak<DwarfRescue>,
}
impl DwarfRescue {
    pub fn new(cx: &Cx) -> Result<Rc<DwarfRescue>> {
        Ok(Rc::new_cyclic(|me| DwarfRescue { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DwarfRescue> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for DwarfRescue {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::DWARF_SMITHY_NOTE.id() {
                rune_script::mes(cx, &["the note reads...."])?;
                action_sender::send_box(cx, Some(player), &"How to obtain the Dragon Scale Mail% %Required Items:% %500 Dragon Metal Chains% 150 Chipped Dragon Scales% %Dragon metal chains can be smithed(req 90) from dragon metal bars (one bar -> 50 chains)% Speak to the dwarven smithy for details to obtain dragon bars% %Chipped dragon scales are crafted(req 90, chisel) from King Black Dragon scales% %One all items are prepared, seek out Wayne in Falador".to_string(), true)?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::DWARF_SMITHY_NOTE.id());
    }
}
impl TalkNpcTrigger for DwarfRescue {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::GRAMAT.id() {
                let stage: i32 = if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))? {
                    player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")?
                } else {
                    -1
                };
                match stage {
                    -1 => {
                        rune_script::npcsay(
                            cx,
                            &["what is a dwarf to do", "my son has ignored my warnings", "now he is in danger"],
                        )
                        .await?;
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DWARF_CANNON)?
                            == (-1)
                        {
                            rune_script::npcsay(
                                cx,
                                &[
                                    Some(format!("..{}!", player.get_username(cx)?)),
                                    Some("maybe you could help us again".to_string()),
                                    Some("my son has wandered into our new construction zone".to_string()),
                                    Some("could you see to his safe return".to_string()),
                                ],
                            )
                            .await?;
                            rune_script::say(cx, &["where should I look for him"]).await?;
                            rune_script::npcsay(
                                cx,
                                &["just inside the mines there is a ladder", "he's somewhere down there"],
                            )
                            .await?;
                            player.get_cache(cx)?.set(cx, "miniquest_dwarf_youth_rescue", 0)?;
                        }
                    }
                    0 => {
                        rune_script::npcsay(cx, &["please hurry", "my son is in danger"]).await?;
                    }
                    1 => {
                        rune_script::npcsay(
                            cx,
                            &[
                                "my son told me how you helped him",
                                "i'm eternally grateful",
                                "he said you have his teddy",
                            ],
                        )
                        .await?;
                        if rune_script::ifheld(cx, ItemId::TEDDY.id(), 1)? {
                            rune_script::say(cx, &["i do, and i fixed it"]).await?;
                            rune_script::mes(cx, &["You hand over the teddy"])?;
                            rune_script::delay(cx, 3).await?;
                            // The teddy may be gone by the end of the hand-over, a deliberate deviation (design §2, U179).
                            if !rune_script::ifheld(cx, ItemId::TEDDY.id(), 1)? {
                                return Ok(());
                            }
                            player.get_cache(cx)?.set(cx, "miniquest_dwarf_youth_rescue", 2)?;
                            rune_script::remove(cx, ItemId::TEDDY.id(), 1)?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "yet again you've proven a friend to us",
                                    "i will talk to our best smithy",
                                    "he works at the new lava forge deep underground",
                                    "as our ally you will have access to its power",
                                    "please take this and read it",
                                ],
                            )
                            .await?;
                            rune_script::mes(cx, &["Gramat hands you a note"])?;
                            give(cx, Some(player), ItemId::DWARF_SMITHY_NOTE.id(), 1)?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &["if you follow the steps on the note", "you will be rewarded in combat"],
                            )
                            .await?;
                            rune_script::mes(cx, &["You have completed the dwarf youth rescue miniquest!"])?;
                        } else {
                            rune_script::say(cx, &["i do, but it's damaged", "let me repair it first"]).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "he loves that teddy",
                                    "and i love him",
                                    "sew it with some needle and thread",
                                    "then return to me",
                                ],
                            )
                            .await?;
                        }
                    }
                    2 => {
                        rune_script::npcsay(cx, &["thank you for rescuing my son", "you are a hero among us dwarves"])
                            .await?;
                    }
                    _ => {}
                }
            } else if npc.get_id(cx)? == NpcId::DWARVEN_SMITHY.id() {
                let stage: i32 = if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))? {
                    player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")?
                } else {
                    -1
                };
                if stage == 2 {
                    rune_script::npcsay(
                        cx,
                        &[
                            Some(format!("oi {}", player.get_username(cx)?)),
                            Some("Gramat told me about you".to_string()),
                            Some("this forge is yours to use".to_string()),
                            Some("it's hot enough to melt the strongest of metals".to_string()),
                            Some("dragon long swords smelt to one bar".to_string()),
                            Some("dragon axes smelt to two".to_string()),
                        ],
                    )
                    .await?;
                } else {
                    rune_script::npcsay(
                        cx,
                        &[
                            "this is our reason for digging",
                            "it's the latest in dwarven technology",
                            "this furnace uses the intense heat of lava",
                            "our enemies will suffer from its forgings",
                        ],
                    )
                    .await?;
                }
            } else if npc.get_id(cx)? == NpcId::DWARVEN_YOUTH.id() {
                let stage: i32 = if player.get_cache(cx)?.has_key(cx, Some("miniquest_dwarf_youth_rescue"))? {
                    player.get_cache(cx)?.get_int(cx, "miniquest_dwarf_youth_rescue")?
                } else {
                    -1
                };
                if stage < 1 {
                    if rune_script::ifheld(cx, ItemId::TEDDY_HEAD.id(), 1)?
                        && rune_script::ifheld(cx, ItemId::TEDDY_BOTTOM.id(), 1)?
                    {
                        rune_script::npcsay(cx, &["have you found teddy?"]).await?;
                        rune_script::say(cx, &["well.. yes?"]).await?;
                        rune_script::npcsay(cx, &["teddy! i'm so happy!", "let me see him!"]).await?;
                        rune_script::say(cx, &["it's too dangerous here", "let's go back first"]).await?;
                        rune_script::npcsay(cx, &["ok. i have extra runes", "please give teddy to my father"]).await?;
                        player.teleport_i32_i32_bool(cx, 271, 3339, true)?;
                        rune_script::say(
                            cx,
                            &["i'd better repair this", "i bet i could sew it", "with a needle and some thread"],
                        )
                        .await?;
                        player.get_cache(cx)?.set(cx, "miniquest_dwarf_youth_rescue", 1)?;
                    } else {
                        rune_script::npcsay(
                            cx,
                            &[
                                "please help me",
                                "i want to return to father",
                                "but I've lost my teddy",
                                "i can't leave him behind",
                            ],
                        )
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::GRAMAT.id()) || (npc.get_id(cx)? == NpcId::DWARVEN_SMITHY.id()))
            || (npc.get_id(cx)? == NpcId::DWARVEN_YOUTH.id()));
    }
}
