// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Thrander.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Thrander {
    me: Weak<Thrander>,
}
impl Thrander {
    pub fn new(cx: &Cx) -> Result<Rc<Thrander>> {
        Ok(Rc::new_cyclic(|me| Thrander { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Thrander> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_new_id(&self, cx: &Cx, item: Item) -> Result<i32> {
        let mut new_id: i32 = ItemId::NOTHING.id();
        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
            ItemId::BRONZE_PLATE_MAIL_TOP => {
                new_id = ItemId::BRONZE_PLATE_MAIL_BODY.id();
            }
            ItemId::IRON_PLATE_MAIL_TOP => {
                new_id = ItemId::IRON_PLATE_MAIL_BODY.id();
            }
            ItemId::STEEL_PLATE_MAIL_TOP => {
                new_id = ItemId::STEEL_PLATE_MAIL_BODY.id();
            }
            ItemId::BLACK_PLATE_MAIL_TOP => {
                new_id = ItemId::BLACK_PLATE_MAIL_BODY.id();
            }
            ItemId::MITHRIL_PLATE_MAIL_TOP => {
                new_id = ItemId::MITHRIL_PLATE_MAIL_BODY.id();
            }
            ItemId::ADAMANTITE_PLATE_MAIL_TOP => {
                new_id = ItemId::ADAMANTITE_PLATE_MAIL_BODY.id();
            }
            ItemId::RUNE_PLATE_MAIL_TOP => {
                new_id = ItemId::RUNE_PLATE_MAIL_BODY.id();
            }
            ItemId::BRONZE_PLATE_MAIL_BODY => {
                new_id = ItemId::BRONZE_PLATE_MAIL_TOP.id();
            }
            ItemId::IRON_PLATE_MAIL_BODY => {
                new_id = ItemId::IRON_PLATE_MAIL_TOP.id();
            }
            ItemId::STEEL_PLATE_MAIL_BODY => {
                new_id = ItemId::STEEL_PLATE_MAIL_TOP.id();
            }
            ItemId::BLACK_PLATE_MAIL_BODY => {
                new_id = ItemId::BLACK_PLATE_MAIL_TOP.id();
            }
            ItemId::MITHRIL_PLATE_MAIL_BODY => {
                new_id = ItemId::MITHRIL_PLATE_MAIL_TOP.id();
            }
            ItemId::ADAMANTITE_PLATE_MAIL_BODY => {
                new_id = ItemId::ADAMANTITE_PLATE_MAIL_TOP.id();
            }
            ItemId::RUNE_PLATE_MAIL_BODY => {
                new_id = ItemId::RUNE_PLATE_MAIL_TOP.id();
            }
            ItemId::BRONZE_PLATED_SKIRT => {
                new_id = ItemId::BRONZE_PLATE_MAIL_LEGS.id();
            }
            ItemId::IRON_PLATED_SKIRT => {
                new_id = ItemId::IRON_PLATE_MAIL_LEGS.id();
            }
            ItemId::STEEL_PLATED_SKIRT => {
                new_id = ItemId::STEEL_PLATE_MAIL_LEGS.id();
            }
            ItemId::BLACK_PLATED_SKIRT => {
                new_id = ItemId::BLACK_PLATE_MAIL_LEGS.id();
            }
            ItemId::MITHRIL_PLATED_SKIRT => {
                new_id = ItemId::MITHRIL_PLATE_MAIL_LEGS.id();
            }
            ItemId::ADAMANTITE_PLATED_SKIRT => {
                new_id = ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id();
            }
            ItemId::RUNE_SKIRT => {
                new_id = ItemId::RUNE_PLATE_MAIL_LEGS.id();
            }
            ItemId::BRONZE_PLATE_MAIL_LEGS => {
                new_id = ItemId::BRONZE_PLATED_SKIRT.id();
            }
            ItemId::IRON_PLATE_MAIL_LEGS => {
                new_id = ItemId::IRON_PLATED_SKIRT.id();
            }
            ItemId::STEEL_PLATE_MAIL_LEGS => {
                new_id = ItemId::STEEL_PLATED_SKIRT.id();
            }
            ItemId::BLACK_PLATE_MAIL_LEGS => {
                new_id = ItemId::BLACK_PLATED_SKIRT.id();
            }
            ItemId::MITHRIL_PLATE_MAIL_LEGS => {
                new_id = ItemId::MITHRIL_PLATED_SKIRT.id();
            }
            ItemId::ADAMANTITE_PLATE_MAIL_LEGS => {
                new_id = ItemId::ADAMANTITE_PLATED_SKIRT.id();
            }
            ItemId::RUNE_PLATE_MAIL_LEGS => {
                new_id = ItemId::RUNE_SKIRT.id();
            }
            ItemId::BRONZE_CHAIN_MAIL_TOP => {
                new_id = ItemId::BRONZE_CHAIN_MAIL_BODY.id();
            }
            ItemId::IRON_CHAIN_MAIL_TOP => {
                new_id = ItemId::IRON_CHAIN_MAIL_BODY.id();
            }
            ItemId::STEEL_CHAIN_MAIL_TOP => {
                new_id = ItemId::STEEL_CHAIN_MAIL_BODY.id();
            }
            ItemId::BLACK_CHAIN_MAIL_TOP => {
                new_id = ItemId::BLACK_CHAIN_MAIL_BODY.id();
            }
            ItemId::MITHRIL_CHAIN_MAIL_TOP => {
                new_id = ItemId::MITHRIL_CHAIN_MAIL_BODY.id();
            }
            ItemId::ADAMANTITE_CHAIN_MAIL_TOP => {
                new_id = ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id();
            }
            ItemId::RUNE_CHAIN_MAIL_TOP => {
                new_id = ItemId::RUNE_CHAIN_MAIL_BODY.id();
            }
            ItemId::BRONZE_CHAIN_MAIL_BODY => {
                new_id = ItemId::BRONZE_CHAIN_MAIL_TOP.id();
            }
            ItemId::IRON_CHAIN_MAIL_BODY => {
                new_id = ItemId::IRON_CHAIN_MAIL_TOP.id();
            }
            ItemId::STEEL_CHAIN_MAIL_BODY => {
                new_id = ItemId::STEEL_CHAIN_MAIL_TOP.id();
            }
            ItemId::BLACK_CHAIN_MAIL_BODY => {
                new_id = ItemId::BLACK_CHAIN_MAIL_TOP.id();
            }
            ItemId::MITHRIL_CHAIN_MAIL_BODY => {
                new_id = ItemId::MITHRIL_CHAIN_MAIL_TOP.id();
            }
            ItemId::ADAMANTITE_CHAIN_MAIL_BODY => {
                new_id = ItemId::ADAMANTITE_CHAIN_MAIL_TOP.id();
            }
            ItemId::RUNE_CHAIN_MAIL_BODY => {
                new_id = ItemId::RUNE_CHAIN_MAIL_TOP.id();
            }
            ItemId::IRONMAN_PLATE_TOP => {
                new_id = ItemId::IRONMAN_PLATEBODY.id();
            }
            ItemId::IRONMAN_PLATED_SKIRT => {
                new_id = ItemId::IRONMAN_PLATELEGS.id();
            }
            ItemId::ULTIMATE_IRONMAN_PLATE_TOP => {
                new_id = ItemId::ULTIMATE_IRONMAN_PLATEBODY.id();
            }
            ItemId::ULTIMATE_IRONMAN_PLATED_SKIRT => {
                new_id = ItemId::ULTIMATE_IRONMAN_PLATELEGS.id();
            }
            ItemId::HARDCORE_IRONMAN_PLATE_TOP => {
                new_id = ItemId::HARDCORE_IRONMAN_PLATEBODY.id();
            }
            ItemId::HARDCORE_IRONMAN_PLATED_SKIRT => {
                new_id = ItemId::HARDCORE_IRONMAN_PLATELEGS.id();
            }
            ItemId::IRONMAN_PLATEBODY => {
                new_id = ItemId::IRONMAN_PLATE_TOP.id();
            }
            ItemId::IRONMAN_PLATELEGS => {
                new_id = ItemId::IRONMAN_PLATED_SKIRT.id();
            }
            ItemId::ULTIMATE_IRONMAN_PLATEBODY => {
                new_id = ItemId::ULTIMATE_IRONMAN_PLATE_TOP.id();
            }
            ItemId::ULTIMATE_IRONMAN_PLATELEGS => {
                new_id = ItemId::ULTIMATE_IRONMAN_PLATED_SKIRT.id();
            }
            ItemId::HARDCORE_IRONMAN_PLATEBODY => {
                new_id = ItemId::HARDCORE_IRONMAN_PLATE_TOP.id();
            }
            ItemId::HARDCORE_IRONMAN_PLATELEGS => {
                new_id = ItemId::HARDCORE_IRONMAN_PLATED_SKIRT.id();
            }
            _ => {}
        }
        return Ok(new_id);
    }
    pub fn is_exchangeable(&self, cx: &Cx, player: Player, item: Item) -> Result<bool> {
        let is_authentic_item: bool = in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::BRONZE_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::IRON_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::STEEL_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::BLACK_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::MITHRIL_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::ADAMANTITE_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::RUNE_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::BRONZE_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::IRON_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::STEEL_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::BLACK_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::MITHRIL_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::ADAMANTITE_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::RUNE_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::BRONZE_PLATED_SKIRT.id()),
                Obj::from(ItemId::IRON_PLATED_SKIRT.id()),
                Obj::from(ItemId::STEEL_PLATED_SKIRT.id()),
                Obj::from(ItemId::BLACK_PLATED_SKIRT.id()),
                Obj::from(ItemId::MITHRIL_PLATED_SKIRT.id()),
                Obj::from(ItemId::ADAMANTITE_PLATED_SKIRT.id()),
                Obj::from(ItemId::RUNE_SKIRT.id()),
                Obj::from(ItemId::BRONZE_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::IRON_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::STEEL_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::BLACK_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::MITHRIL_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::RUNE_PLATE_MAIL_LEGS.id()),
            ],
        )?;
        let mut is_chainmail: bool = false;
        if player.get_config(cx)?.want_custom_sprites(cx)? {
            is_chainmail = in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::BRONZE_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::IRON_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::STEEL_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::BLACK_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::MITHRIL_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::ADAMANTITE_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::RUNE_CHAIN_MAIL_TOP.id()),
                    Obj::from(ItemId::BRONZE_CHAIN_MAIL_BODY.id()),
                    Obj::from(ItemId::IRON_CHAIN_MAIL_BODY.id()),
                    Obj::from(ItemId::STEEL_CHAIN_MAIL_BODY.id()),
                    Obj::from(ItemId::BLACK_CHAIN_MAIL_BODY.id()),
                    Obj::from(ItemId::MITHRIL_CHAIN_MAIL_BODY.id()),
                    Obj::from(ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id()),
                    Obj::from(ItemId::RUNE_CHAIN_MAIL_BODY.id()),
                ],
            )?;
        }
        let mut is_ironman_item: bool = false;
        if player.get_config(cx)?.spawn_iron_man_npcs(cx)? {
            is_ironman_item = in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::IRONMAN_PLATEBODY.id()),
                    Obj::from(ItemId::IRONMAN_PLATELEGS.id()),
                    Obj::from(ItemId::ULTIMATE_IRONMAN_PLATEBODY.id()),
                    Obj::from(ItemId::ULTIMATE_IRONMAN_PLATELEGS.id()),
                    Obj::from(ItemId::HARDCORE_IRONMAN_PLATEBODY.id()),
                    Obj::from(ItemId::HARDCORE_IRONMAN_PLATELEGS.id()),
                    Obj::from(ItemId::IRONMAN_PLATE_TOP.id()),
                    Obj::from(ItemId::IRONMAN_PLATED_SKIRT.id()),
                    Obj::from(ItemId::ULTIMATE_IRONMAN_PLATE_TOP.id()),
                    Obj::from(ItemId::ULTIMATE_IRONMAN_PLATED_SKIRT.id()),
                    Obj::from(ItemId::HARDCORE_IRONMAN_PLATE_TOP.id()),
                    Obj::from(ItemId::HARDCORE_IRONMAN_PLATED_SKIRT.id()),
                ],
            )?;
        }
        return Ok((is_authentic_item || is_chainmail) || is_ironman_item);
    }
    pub fn is_dragon(&self, cx: &Cx, player: Player, item: Item) -> Result<bool> {
        if !player.get_config(cx)?.want_custom_sprites(cx)? {
            return Ok(false);
        }
        return Ok(in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::DRAGON_SCALE_MAIL.id()),
                Obj::from(ItemId::DRAGON_SCALE_MAIL_TOP.id()),
                Obj::from(ItemId::DRAGON_PLATE_MAIL_BODY.id()),
                Obj::from(ItemId::DRAGON_PLATE_MAIL_TOP.id()),
                Obj::from(ItemId::DRAGON_PLATE_MAIL_LEGS.id()),
                Obj::from(ItemId::DRAGON_PLATED_SKIRT.id()),
            ],
        )?);
    }
}
impl TalkNpcTrigger for Thrander {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::THRANDER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(
                cx,
                &[
                    "Hello I'm Thrander the smith",
                    "I'm an expert in armour modification",
                    "Give me your armour designed for men",
                    "And I can convert it into something more comfortable for a women",
                    "And visa versa",
                ],
            )
            .await?;
            Ok(())
        })
    }
}
impl UseNpcTrigger for Thrander {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::THRANDER.id())
            && (self.is_exchangeable(cx, player, item)? || self.is_dragon(cx, player, item)?));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if self.is_exchangeable(cx, player, item)? {
                let new_id: i32 = self.get_new_id(cx, item)?;
                let new_item: Item = Item::new(cx, new_id)?;
                let mut item_name_lower: String =
                    fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
                let mut new_item_name_lower: String = fastrsc_java::string::to_lower_case(
                    &nn(&new_item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                );
                // From replays, "Steel" seems to always be capitalized, rune is always lowercase. Unsure about other metals
                let metal: String = text::substring(&item_name_lower, 0, text::index_of_char(&item_name_lower, ' '))?;
                if metal == "steel" {
                    item_name_lower = format!(
                        "{}{}",
                        fastrsc_java::string::to_upper_case(&text::substring(&item_name_lower, 0, 1)?),
                        text::substring_from(&item_name_lower, 1)?
                    );
                    new_item_name_lower = format!(
                        "{}{}",
                        fastrsc_java::string::to_upper_case(&text::substring(&new_item_name_lower, 0, 1)?),
                        text::substring_from(&new_item_name_lower, 1)?
                    );
                }
                if !rune_script::ifheld(cx, item.get_catalog_id(cx)?, 1)? {
                    rune_script::mes(cx, &["Nothing interesting happens."])?;
                    return Ok(());
                }
                rune_script::remove(cx, item.get_catalog_id(cx)?, 1)?;
                if item_name_lower.contains("top") || item_name_lower.contains("body") {
                    rune_script::mes(cx, &[format!("You give Thrander a {}", item_name_lower).as_str()])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["Thrander hammers it for a bit"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &[format!("Thrander gives you a {}", new_item_name_lower).as_str()])?;
                } else if item_name_lower.contains("skirt") {
                    rune_script::mes(cx, &[format!("You give Thrander a {} skirt", metal).as_str()])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["Thrander hammers it for a bit"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &[format!("Thrander gives you some {}", new_item_name_lower).as_str()])?;
                } else if item_name_lower.contains("legs") {
                    rune_script::mes(cx, &[format!("You give Thrander some {}", item_name_lower).as_str()])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["Thrander hammers it for a bit"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &[format!("Thrander gives you a {} skirt", metal).as_str()])?;
                }
                rune_script::give(cx, new_id, 1)?;
            } else if self.is_dragon(cx, player, item)? {
                rune_script::npcsay(
                    cx,
                    &["Where did you get that?", "I'm sorry", "But I can't work this kind of metal"],
                )
                .await?;
            } else {
                rune_script::mes(cx, &["Nothing interesting happens"])?;
            }
            Ok(())
        })
    }
}
