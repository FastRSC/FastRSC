// Translated from fastrsc/content/plugins/authentic/misc/PickFromTree.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PickFromTree {
    me: Weak<PickFromTree>,
    pub banana_tree_id: Field<i32>,
    pub empty_banana_tree_id: Field<i32>,
    pub pineapple_tree_id: Field<i32>,
    pub empty_pineapple_tree_id: Field<i32>,
}
impl PickFromTree {
    pub fn new(cx: &Cx) -> Result<Rc<PickFromTree>> {
        #[allow(unused_mut)]
        let mut this_banana_tree_id: i32 = 183;
        #[allow(unused_mut)]
        let mut this_empty_banana_tree_id: i32 = 184;
        #[allow(unused_mut)]
        let mut this_pineapple_tree_id: i32 = 430;
        #[allow(unused_mut)]
        let mut this_empty_pineapple_tree_id: i32 = 431;
        Ok(Rc::new_cyclic(|me| PickFromTree {
            me: me.clone(),
            banana_tree_id: Field::new(this_banana_tree_id),
            empty_banana_tree_id: Field::new(this_empty_banana_tree_id),
            pineapple_tree_id: Field::new(this_pineapple_tree_id),
            empty_pineapple_tree_id: Field::new(this_empty_pineapple_tree_id),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PickFromTree> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_tree_pick(&self, cx: &Cx, player: Player, tree: GameObject) -> Result<()> {
        let mut fruit_count: i32 = 1;
        if player.get_cache(cx)?.has_key(cx, Some(&format!("{}_pick", self.get_fruit_name(cx, tree.get_id(cx)?)?)))? {
            fruit_count =
                player.get_cache(cx)?.get_int(cx, &format!("{}_pick", self.get_fruit_name(cx, tree.get_id(cx)?)?))? + 1;
        }
        player.get_cache(cx)?.set(cx, &format!("{}_pick", self.get_fruit_name(cx, tree.get_id(cx)?)?), fruit_count)?;
        give(cx, Some(player), self.get_fruit_id(cx, tree.get_id(cx)?)?, 1)?;
        if self.is_tree_empty(cx, tree.get_id(cx)?, fruit_count)? {
            if tree.get_id(cx)? == self.banana_tree_id.get() {
                player.message(cx, Some("you pick the last banana"))?;
            }
            changeloc(
                cx,
                Some(tree),
                nn(&config(cx)?)?.game_tick(cx)? * 750,
                self.get_empty_tree_id(cx, tree.get_id(cx)?)?,
            )?; // 8 minutes respawn time.
            player.get_cache(cx)?.remove(cx, Some(&format!("{}_pick", self.get_fruit_name(cx, tree.get_id(cx)?)?)))?;
            return Ok(());
        } else {
            player.message(cx, Some(&format!("you pick a {}", self.get_fruit_name(cx, tree.get_id(cx)?)?)))?;
        }
        delay_none(cx).await?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_tree_pick(cx, player, tree)).await?;
        }
        Ok(())
    }
    pub fn get_total_picks(&self, cx: &Cx, tree_id: i32) -> Result<i32> {
        if tree_id == self.banana_tree_id.get() {
            return Ok(5);
        }
        if tree_id == self.pineapple_tree_id.get() {
            return Ok(4);
        }
        return Ok(-1);
    }
    pub fn is_tree_empty(&self, cx: &Cx, tree_id: i32, fruit_count: i32) -> Result<bool> {
        if ((tree_id == self.banana_tree_id.get()) && (fruit_count >= self.get_total_picks(cx, tree_id)?))
            || ((tree_id == self.pineapple_tree_id.get()) && (fruit_count >= self.get_total_picks(cx, tree_id)?))
        {
            return Ok(true);
        }
        return Ok(false);
    }
    pub fn get_fruit_name(&self, cx: &Cx, tree_id: i32) -> Result<String> {
        if (tree_id == self.banana_tree_id.get()) || (tree_id == self.empty_banana_tree_id.get()) {
            return Ok("banana".to_string());
        } else if (tree_id == self.pineapple_tree_id.get()) || (tree_id == self.empty_pineapple_tree_id.get()) {
            return Ok("pineapple".to_string());
        }
        return Ok("".to_string());
    }
    pub fn get_fruit_id(&self, cx: &Cx, tree_id: i32) -> Result<i32> {
        if tree_id == self.banana_tree_id.get() {
            return Ok(ItemId::BANANA.id());
        } else if tree_id == self.pineapple_tree_id.get() {
            return Ok(ItemId::FRESH_PINEAPPLE.id());
        }
        return Ok(-1);
    }
    pub fn get_empty_tree_id(&self, cx: &Cx, tree_id: i32) -> Result<i32> {
        if tree_id == self.banana_tree_id.get() {
            return Ok(self.empty_banana_tree_id.get());
        }
        if tree_id == self.pineapple_tree_id.get() {
            return Ok(self.empty_pineapple_tree_id.get());
        }
        return Ok(-1);
    }
}
impl OpLocTrigger for PickFromTree {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == self.banana_tree_id.get())
            || (obj.get_id(cx)? == self.empty_banana_tree_id.get()))
            || (obj.get_id(cx)? == self.pineapple_tree_id.get()))
            || (obj.get_id(cx)? == self.empty_pineapple_tree_id.get()));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == self.banana_tree_id.get()) || (obj.get_id(cx)? == self.pineapple_tree_id.get()) {
                let mut repeat: i32 = 1;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat = self.get_total_picks(cx, obj.get_id(cx)?)?;
                }
                startbatch(cx, repeat)?;
                self.batch_tree_pick(cx, player, obj).await?;
            }
            if (obj.get_id(cx)? == self.empty_banana_tree_id.get())
                || (obj.get_id(cx)? == self.empty_pineapple_tree_id.get())
            {
                player.message(
                    cx,
                    Some(&format!("there are no {}s left on the tree", self.get_fruit_name(cx, obj.get_id(cx)?)?)),
                )?;
            }
            Ok(())
        })
    }
}
