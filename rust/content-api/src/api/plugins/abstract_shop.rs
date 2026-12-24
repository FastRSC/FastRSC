// Translated from fastrsc/content/api/plugins/AbstractShop.java by tools/content-tools (RustPort); not edited by hand.

use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::shop::Shop;
use crate::api::model::world::world::World;
use crate::api::net::rsc::action_sender;
use crate::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use crate::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use crate::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use crate::prelude::*;

/* Upstream's {@code AbstractShop} (com/openrsc/server/plugins/AbstractShop.java): core code every shop plugin runs as its own. */
pub trait AbstractShop: OpNpcTrigger + TalkNpcTrigger {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>>;
    fn is_members(&self, cx: &Cx) -> Result<bool>;
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>>;
}
/// AbstractShop.java:20-41: the shop screen on a right-click trade, where the world has it.
pub async fn on_op_npc<T: AbstractShop + ?Sized>(
    this: &T,
    cx: &Cx,
    player: Player,
    n: Npc,
    command: String,
) -> Result<()> {
    let store_owner: Option<Npc> = player.get_world(cx)?.get_npc(
        cx,
        n.get_id(cx)?,
        player.get_x(cx)? - 2,
        player.get_x(cx)? + 2,
        player.get_y(cx)? - 2,
        player.get_y(cx)? + 2,
    )?;
    if store_owner.is_none() {
        return Ok(());
    }
    if (!player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)?)
        && nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, n.get_id(cx)?)?)?
            .is_members(cx)?
    {
        player.message(cx, Some("you must be on a members' world to do that"))?;
        return Ok(());
    }
    if fastrsc_java::string::equals_ignore_case(&command, "Trade") && player.get_config(cx)?.right_click_trade(cx)? {
        if !player.get_qol_opt_out(cx)? {
            let shop: Option<Shop> = this.get_shop(cx)?;
            player.set_accessing_shop(cx, shop)?;
            action_sender::show_shop(cx, Some(player), shop)?;
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Right click trading is a QoL feature which you are opted out of."),
            )?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Consider using an original RSC client so that you don't see the option."),
            )?;
        }
    }
    Ok(())
}
/// AbstractShop.java:43-46.
pub fn block_op_npc<T: AbstractShop + ?Sized>(
    this: &T,
    cx: &Cx,
    player: Player,
    n: Npc,
    command: String,
) -> Result<bool> {
    return Ok(this.block_talk_npc(cx, player, n)?);
}
