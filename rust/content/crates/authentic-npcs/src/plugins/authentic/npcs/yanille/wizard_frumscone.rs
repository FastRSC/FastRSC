// Translated from fastrsc/content/plugins/authentic/npcs/yanille/WizardFrumscone.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WizardFrumscone {
    me: Weak<WizardFrumscone>,
}
impl WizardFrumscone {
    pub fn new(cx: &Cx) -> Result<Rc<WizardFrumscone>> {
        Ok(Rc::new_cyclic(|me| WizardFrumscone { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WizardFrumscone> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for WizardFrumscone {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WIZARD_FRUMSCONE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::WIZARD_FRUMSCONE.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Do you like my magic zombies",
                        "Feel free to kill them",
                        "Theres plenty more where these came from",
                    ],
                )
                .await?;
                if nn(&config(cx)?)?.want_custom_sprites(cx)?
                    && (get_max_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? >= 99)
                {
                    if multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Does your cape have any magical properties?",
                            "I was going to kill them with or without your permission",
                        ],
                    )
                    .await?
                        == 0
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes it does",
                                "Only masters of magic can harness its power",
                                "It seems that you are ready for such power",
                                "It will only cost you 99,000 coins.",
                            ],
                        )
                        .await?;
                        if multi(cx, player, Some(n), &["I am ready", "I am not ready"]).await? == 0 {
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                                >= 99000
                            {
                                mes(cx, &["Wizard Frumscone takes your coins"])?;
                                delay(cx, 3).await?;
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                    > ((-1) as i64)
                                {
                                    mes(cx, &["And hands you a Magic cape"])?;
                                    delay(cx, 3).await?;
                                    give(cx, Some(player), ItemId::MAGIC_CAPE.id(), 1)?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "You have now been bestowed with great power",
                                            "This cape will allow you to cast some spells without using runes",
                                        ],
                                    )
                                    .await?;
                                }
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["You do not have enough coins to unlock your full power"],
                                )
                                .await?;
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
