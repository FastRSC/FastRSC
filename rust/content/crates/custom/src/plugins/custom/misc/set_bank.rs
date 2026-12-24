// Translated from fastrsc/content/plugins/custom/misc/SetBank.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::staff_log::StaffLog;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::triggers::command_trigger::CommandTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::system_util;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/*
 * Standalone admin command: ::setbank [player] [id or ItemId name] [amount]
 *
 * Sets the quantity of a given item in a player's bank to an exact amount,
 * adding or removing as needed. The amount may be 0 to clear the item entirely.
 *
 * Banks store every item as a single stack entry (catalogId + amount) regardless
 * of whether the item is stackable in the inventory, so the same add/remove logic
 * works for both stackable and non-stackable items.
 */
pub struct SetBank {
    me: Weak<SetBank>,
}
impl SetBank {
    pub fn new(cx: &Cx) -> Result<Rc<SetBank>> {
        Ok(Rc::new_cyclic(|me| SetBank { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SetBank> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl CommandTrigger for SetBank {
    fn block_command(&self, cx: &Cx, player: Player, command: String, args: Arr<Option<String>>) -> Result<bool> {
        return Ok((system_util::is_embedded(cx)? && player.is_admin(cx)?)
            && fastrsc_java::string::equals_ignore_case(&command, "setbank"));
    }
    fn on_command<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        command: String,
        args: Arr<Option<String>>,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !fastrsc_java::string::equals_ignore_case(&command, "setbank") {
                return Ok(());
            }
            let message_prefix: Option<String> = nn(&config(cx)?)?.message_prefix(cx)?;
            let bad_syntax_prefix: Option<String> = nn(&config(cx)?)?.bad_syntax_prefix(cx)?;
            let syntax: String = format!(
                "{}{} [player] [id or ItemId name] [amount]",
                jstr(&bad_syntax_prefix),
                fastrsc_java::string::to_upper_case(&command)
            );
            if args.len() < 3 {
                player.message(cx, Some(&syntax))?;
                return Ok(());
            }
            // Resolve the item id, accepting either a numeric id or an ItemId enum name.
            let mut id: i32 = 0;
            let caught1: Result<()> = async {
                id = text::parse_int(&nn(&args.get(1)?)?)?;
                Ok(())
            }
            .await;
            if let Err(ex) = caught1 {
                if ex.is(Throwable::NumberFormatException) {
                    let item: ItemId = ItemId::get_by_name(cx, args.get(1)?)?;
                    if item == ItemId::NOTHING {
                        player.message(cx, Some(&syntax))?;
                        return Ok(());
                    }
                    id = item.id();
                } else {
                    return Err(ex);
                }
            }
            let item_def: Option<ItemDefinition> =
                player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, id)?;
            if item_def.is_none() {
                player.message(cx, Some(&format!("{}Invalid item id", jstr(&message_prefix))))?;
                return Ok(());
            }
            // Parse the target amount. 0 is allowed and clears the item from the bank.
            let mut amount: i32 = 0;
            let caught2: Result<()> = async {
                amount = text::parse_int(&nn(&args.get(2)?)?)?;
                Ok(())
            }
            .await;
            if let Err(ex) = caught2 {
                if ex.is(Throwable::NumberFormatException) {
                    player.message(cx, Some(&syntax))?;
                    return Ok(());
                } else {
                    return Err(ex);
                }
            }
            if amount < 0 {
                player.message(cx, Some(&format!("{}Amount must be 0 or greater", jstr(&message_prefix))))?;
                return Ok(());
            }
            let target: Option<Player> = player
                .get_world(cx)?
                .get_player(cx, data_conversions::username_to_hash(cx, args.get(0)?.as_deref())?)?;
            if target.is_none() {
                player.message(cx, Some(&format!("{}Invalid name or player is not online", jstr(&message_prefix))))?;
                return Ok(());
            }
            {
                let current: i32 = nn(&nn(&target)?.get_bank(cx)?)?.count_id(cx, id)?;
                if amount > current {
                    let _ = nn(&nn(&target)?.get_bank(cx)?)?.add(cx, Item::new_i32_i32(cx, id, amount - current)?)?;
                } else if amount < current {
                    let _ = nn(&nn(&target)?.get_bank(cx)?)?.remove_i32_i32(cx, id, current - amount)?;
                }
            }
            let final_count: i32 = nn(&nn(&target)?.get_bank(cx)?)?.count_id(cx, id)?;
            let item_name: String = nn(&item_def)?.get_name(cx)?;
            if final_count == amount {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Set {} in the bank of {} to {}",
                        jstr(&message_prefix),
                        item_name,
                        nn(&target)?.get_username(cx)?,
                        final_count
                    )),
                )?;
            } else {
                player.message(
                    cx,
                    Some(&format!(
                        "{}Set {} in the bank of {} to {} (could not reach {}, the bank may be full)",
                        jstr(&message_prefix),
                        item_name,
                        nn(&target)?.get_username(cx)?,
                        final_count,
                        amount
                    )),
                )?;
            }
            if (player.get_username_hash(cx)? != nn(&target)?.get_username_hash(cx)?)
                && (!player.is_invisible_to(cx, target.map(Into::into))?)
            {
                nn(&target)?.message(
                    cx,
                    Some(&format!(
                        "{}A staff member set your bank {} to {}",
                        jstr(&message_prefix),
                        item_name,
                        final_count
                    )),
                )?;
            }
            player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
                cx,
                StaffLog::new(
                    cx,
                    player,
                    22,
                    Some(&format!(
                        "{}Set bank {} (id {}) of {} to {}",
                        jstr(&message_prefix),
                        item_name,
                        id,
                        nn(&target)?.get_username(cx)?,
                        final_count
                    )),
                )?
                .into(),
            )?;
            Ok(())
        })
    }
}
