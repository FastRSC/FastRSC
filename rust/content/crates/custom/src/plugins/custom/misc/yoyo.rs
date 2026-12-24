// Translated from fastrsc/content/plugins/custom/misc/Yoyo.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::appearance_id::AppearanceId;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Yoyo {
    me: Weak<Yoyo>,
}
impl Yoyo {
    pub fn new(cx: &Cx) -> Result<Rc<Yoyo>> {
        Ok(Rc::new_cyclic(|me| Yoyo { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Yoyo> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn do_anim(cx: &Cx, player: Player) -> Result<()> {
        // start with yoyo in hand in case it's not already
        player.update_worn_items(cx, AppearanceId::YOYO_IN_HAND)?;
        rune_script::delay(cx, 1).await?;
        Yoyo::fast_personal_anim_up_down(cx, player)?; // spams local player only with packets, for a smooth local animation
        Yoyo::slow_global_anim_up_down(cx, player).await?; // all other players see this, a slow up-down animation
        // return yoyo to hand at end of animation
        player.update_worn_items(cx, AppearanceId::YOYO_IN_HAND)?;
        rune_script::delay(cx, 1).await?;
        // When fast_personal_anim ends, the local player will get hit with a sped-up 3 frame long `slow_global_anim_up_down` which has been queued behind the packet spam
        // We will mask this by initiating phase 2: Crazy Yoyo
        Yoyo::fast_personal_anim_crazy_yoyo(cx, player)?;
        Yoyo::slow_global_anim_crazy_yoyo(cx, player).await?;
        Ok(())
    }
    pub async fn slow_global_anim_up_down(cx: &Cx, player: Player) -> Result<()> {
        player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM1)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM4)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM1)?;
        rune_script::delay(cx, 1).await?;
        Ok(())
    }
    pub async fn slow_global_anim_crazy_yoyo(cx: &Cx, player: Player) -> Result<()> {
        // loop de loop but slow
        player.update_worn_items(cx, AppearanceId::YOYO_CRAZY_1_OCLOCK)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_CRAZY_5_OCLOCK)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_CRAZY_9_OCLOCK)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_CRAZY_1_OCLOCK)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_CRAZY_4_OCLOCK)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM4)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM1)?;
        rune_script::delay(cx, 1).await?;
        player.update_worn_items(cx, AppearanceId::YOYO_IN_HAND)?;
        rune_script::delay(cx, 1).await?;
        Ok(())
    }
    pub fn fast_personal_anim_up_down(cx: &Cx, player: Player) -> Result<()> {
        // this is reliant on the fact that the client can only process one packet per frame.
        // therefore, if you spam the player with packets, they will be spaced out over time
        let animation_frames: i32 = 6;
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM1)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM2)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM3)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM4)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM3)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM2)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM1)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        player.update_worn_items(cx, AppearanceId::YOYO_IN_HAND)?;
        nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        Ok(())
    }
    pub fn fast_personal_anim_crazy_yoyo(cx: &Cx, player: Player) -> Result<()> {
        let mut cur_yoyo_anim: AppearanceId;
        let animation_frames: i32 = 4;
        // loop de loop
        for j in 0..18 {
            if (j == 5) || (j == 17) {
                // logic is complicated by this, should have maybe just made YOYO_CRAZY_6_OCLOCK
                cur_yoyo_anim = AppearanceId::YOYO_UP_DOWN_ANIM4;
            } else if j < 12 {
                cur_yoyo_anim = AppearanceId::get_by_id(
                    cx,
                    (AppearanceId::YOYO_CRAZY_1_OCLOCK.id() + j) + (if j > 5 { -1 } else { 0 }),
                )?;
            } else {
                cur_yoyo_anim = AppearanceId::get_by_id(cx, (AppearanceId::YOYO_CRAZY_1_OCLOCK.id() + j) - 12)?;
            }
            for i in 0..animation_frames {
                player.update_worn_items(cx, cur_yoyo_anim)?;
                nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?
                    .update_player_appearances(cx, player)?;
            }
        }
        // return to hand
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM3)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM2)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        for i in 0..animation_frames {
            player.update_worn_items(cx, AppearanceId::YOYO_UP_DOWN_ANIM1)?;
            nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        }
        player.update_worn_items(cx, AppearanceId::YOYO_IN_HAND)?;
        nn(&player.get_world(cx)?.get_server(cx)?.get_game_updater(cx)?)?.update_player_appearances(cx, player)?;
        Ok(())
    }
    pub fn increment_yoyo_plays(&self, cx: &Cx, player: Player) -> Result<()> {
        let mut yoyo_plays: i64 = 1;
        if player.get_cache(cx)?.has_key(cx, Some("yoyo_plays"))? {
            yoyo_plays = player.get_cache(cx)?.get_long(cx, "yoyo_plays")? + 1;
        }
        player.get_cache(cx)?.store_str_i64(cx, Some("yoyo_plays"), yoyo_plays)?;
        Ok(())
    }
}
impl OpInvTrigger for Yoyo {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.set_busy(cx, true)?;
            player.message(cx, Some("You play with the yoyo"))?;
            Yoyo::do_anim(cx, player).await?;
            player.exit_morph(cx)?; // reset appearance in case they are not wielding the yoyo
            self.increment_yoyo_plays(cx, player)?;
            player.set_busy(cx, false)?;
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::YOYO.id());
    }
}
