// Translated from fastrsc/content/plugins/custom/misc/Fluffs.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::commands::regular_player::RegularPlayer;

// Fluffs is an unobtainable item, so it's safe to use them as a moderator tool.
// Even if someone got Fluffs, they don't do anything very powerful.
// All dialogue and behaviours in this file are inauthentic.
pub struct Fluffs {
    me: Weak<Fluffs>,
}
impl Fluffs {
    pub fn new(cx: &Cx) -> Result<Rc<Fluffs>> {
        Ok(Rc::new_cyclic(|me| Fluffs { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Fluffs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for Fluffs {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Fluffs looks kind of annoyed, but tolerates your gentle caress"),
            )?;
            // staff_item_fluffs off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
            if player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "fluffs")? {
                if player.get_world(cx)?.get_players(cx)?.size() > 1 {
                    // Its staff row, a deliberate deviation (design §2, D-staff-audit).
                    staff_rank::used(
                        cx,
                        player,
                        "fluffs",
                        None,
                        &[Obj::from("players".to_string()), Obj::from("online".to_string())],
                    )?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Eventually, Fluffs meows and you think you can hear the names of all players online?"),
                    )?;
                    RegularPlayer::query_online_players(cx, player, true, false)?;
                } else {
                    // fluffs' pronouns are she/her according to Gertrude's transcript
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Eventually, Fluffs meows and you think you can hear her say something?"),
                    )?;
                    delay(cx, 3).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: @dre@... It's just you and me, kid."),
                    )?;
                    delay(cx, 2).await?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: Could we go visit Gertrude some time?"),
                    )?;
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GERTRUDES_CAT.id());
    }
}
impl UseInvTrigger for Fluffs {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // TODO: make fluffs do some amazing moderator tool thing when using ball of wool on her
            mes(cx, &["Fluffs plays with the ball of wool and purrs"])?;
            delay(cx, 2).await?;
            mes(
                cx,
                &[format!(
                    "@whi@{}: It'd be really cool if you did something useful with that!",
                    player.get_username(cx)?
                )
                .as_str()],
            )?;
            delay(cx, 2).await?;
            mes(cx, &["@yel@Fluffs: Are you not entertained?"])?;
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, ItemId::GERTRUDES_CAT.id(), ItemId::BALL_OF_WOOL.id())?);
    }
}
impl UseNpcTrigger for Fluffs {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(
            (npc.get_id(cx)? == NpcId::GERTRUDE.id()) && (item.get_catalog_id(cx)? == ItemId::GERTRUDES_CAT.id())
        );
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let interaction: NpcInteraction = NpcInteraction::NPC_TALK_TO;
            NpcInteraction::set_interactions(cx, Some(npc), Some(player), interaction)?;
            npcsay(cx, Some(player), Some(npc), &["Oh Fluffs!! It's so good to see you."]).await?;
            mes(cx, &["Fluffs jumps out of your sack and rubs against Gertrude's legs, purring"])?;
            if player.get_carried_items(cx)?.get_inventory(cx)?.has_in_inventory(cx, item.get_catalog_id(cx)?)? {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
            }
            delay(cx, 4).await?;
            npcsay(cx, Some(player), Some(npc), &["I trust you've been taking good care of Fluffs?"]).await?;
            say(cx, Some(player), Some(npc), &["Of course. She's very precious and useful."]).await?;
            say(cx, Some(player), Some(npc), &["I can tell why you love her so much."]).await?;
            delay_none(cx).await?;
            mes(cx, &["Fluffs seems to be very much at home and doesn't want to leave."])?;
            delay(cx, 5).await?;
            say(cx, Some(player), Some(npc), &["... I can let you have her for a bit if you'd like"]).await?;
            delay_none(cx).await?;
            npcsay(cx, Some(player), Some(npc), &["That would be wonderful, thankyou."]).await?;
            npcsay(cx, Some(player), Some(npc), &["I understand she is a very important kitty these days"]).await?;
            npcsay(cx, Some(player), Some(npc), &["with a very important job."]).await?;
            npcsay(cx, Some(player), Some(npc), &["If you need her again, you know how to get her."]).await?;
            say(cx, Some(player), Some(npc), &["1093."]).await?;
            Ok(())
        })
    }
}
impl UsePlayerTrigger for Fluffs {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::GERTRUDES_CAT.id() {
                // staff_item_fluffs off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
                if player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "fluffs")? {
                    // Its staff row, a deliberate deviation (design §2, D-staff-audit).
                    staff_rank::used(
                        cx,
                        player,
                        "fluffs",
                        Some(other_player),
                        &[
                            Obj::from("released".to_string()),
                            Obj::from("on".to_string()),
                            Obj::from(other_player.get_username(cx)?),
                        ],
                    )?;
                    player.face(cx, Some(other_player.into()))?;
                    thinkbubble(cx, Some(item))?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("You release Fluffs upon {}", other_player.get_username(cx)?)),
                    )?;
                    other_player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("fluffs looks at you with great anger..."),
                    )?;
                    delay(cx, 3).await?;
                    thinkbubble(cx, Some(item))?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: @ran@MRRROAOAOUWW!! @dre@ARE YOU BOTTING?? ARE YOU A BOTTER???"),
                    )?;
                    other_player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: @ran@MRRROAOAOUWW!! @dre@ARE YOU BOTTING?? ARE YOU A BOTTER???"),
                    )?;
                    delay(cx, 3).await?;
                    thinkbubble(cx, Some(item))?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: if u are not a botter myeow, then please answers this question nya"),
                    )?;
                    other_player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: if u are not a botter myeow, then please answers this question nya"),
                    )?;
                    delay(cx, 3).await?;
                    thinkbubble(cx, Some(item))?;
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: what food do i think is most delicious? :3"),
                    )?;
                    other_player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@yel@Fluffs: what food do i think is most delicious? :3"),
                    )?;
                    delay(cx, 3).await?;
                    thinkbubble(cx, Some(item))?;
                }
            }
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GERTRUDES_CAT.id());
    }
}
