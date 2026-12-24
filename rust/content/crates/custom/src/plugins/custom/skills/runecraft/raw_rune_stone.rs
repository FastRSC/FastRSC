// Translated from fastrsc/content/plugins/custom/skills/runecraft/RawRuneStone.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::skills::mining::mining::Mining;

pub struct RawRuneStone {
    me: Weak<RawRuneStone>,
}
impl RawRuneStone {
    pub fn new(cx: &Cx) -> Result<Rc<RawRuneStone>> {
        Ok(Rc::new_cyclic(|me| RawRuneStone { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RawRuneStone> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_rune_stone(&self, cx: &Cx, player: Player) -> Result<()> {
        player.play_sound(cx, "mine")?;
        thinkbubble(cx, Some(Item::new(cx, ItemId::IRON_PICKAXE.id())?))?;
        give(cx, Some(player), ItemId::RUNE_STONE.id(), 1)?;
        player.inc_exp(cx, skill::mining(cx)?.id(cx)?, 20, true)?;
        delay_none(cx).await?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_rune_stone(cx, player)).await?;
        }
        Ok(())
    }
}
impl OpLocTrigger for RawRuneStone {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 1227);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let axe_id: i32 = Mining::get_axe(cx, player)?;
            if axe_id < 0 {
                mes(cx, &["You need a pickaxe to mine rune stones"])?;
                delay(cx, 3).await?;
                return Ok(());
            }
            if player.get_carried_items(cx)?.get_inventory(cx)?.full(cx)? {
                mes(cx, &["You cannot mine rune stone with a full inventory."])?;
                delay(cx, 3).await?;
                return Ok(());
            }
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)?;
            }
            startbatch(cx, repeat)?;
            self.batch_rune_stone(cx, player).await?;
            Ok(())
        })
    }
}
