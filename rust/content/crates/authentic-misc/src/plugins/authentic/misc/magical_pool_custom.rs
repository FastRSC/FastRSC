// Translated from fastrsc/content/plugins/authentic/misc/MagicalPoolCustom.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MagicalPoolCustom {
    me: Weak<MagicalPoolCustom>,
}
impl MagicalPoolCustom {
    pub fn new(cx: &Cx) -> Result<Rc<MagicalPoolCustom>> {
        Ok(Rc::new_cyclic(|me| MagicalPoolCustom { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MagicalPoolCustom> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for MagicalPoolCustom {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(
            player.get_config(cx)?.want_openpk_points(cx)? && ((obj.get_id(cx)? == 1166) || (obj.get_id(cx)? == 1155))
        );
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 1155 {
                if !player.can_use_pool(cx)? {
                    player.message(
                        cx,
                        Some(&format!(
                            "You have just died, you must wait for {} seconds before using this pool again",
                            player.seconds_untill_pool(cx)?
                        )),
                    )?;
                    return Ok(());
                }
                while ((player.get_world(cx)?.game_time(cx)? - player.get_last_moved(cx)?) < 10000)
                    && nn(&player.get_location(cx)?)?.in_wilderness(cx)?
                {
                    player.message(cx, Some("You must stand still for 10 seconds before using portal"))?;
                    return Ok(());
                }
                while ((player.get_world(cx)?.game_time(cx)? - player.get_combat_timer(cx)?) < 10000)
                    && nn(&player.get_location(cx)?)?.in_wilderness(cx)?
                {
                    player.message(cx, Some("You must be out of combat for 10 seconds before using portal"))?;
                    return Ok(());
                }
                let option: i32 = multi_player_strs(
                    cx,
                    player,
                    &[
                        "Edgeville",
                        "Varrock",
                        "Lumbridge",
                        "Castle (dangerous)",
                        "Graveyard (dangerous)",
                        "Hobgoblins (dangerous)",
                        "Altar (dangerous)",
                        "Dragon Maze (dangerous)",
                        "Mage Arena (dangerous)",
                        "Rune rocks (dangerous)",
                        "Dragons (dangerous)",
                        "Seers",
                        "Further underground mage arena",
                    ],
                )
                .await?;
                if option == 0 {
                    player.teleport(cx, 218, 456)?;
                } else if option == 1 {
                    player.teleport(cx, 111, 505)?;
                } else if option == 2 {
                    player.teleport(cx, 120, 648)?;
                } else if option == 3 {
                    player.teleport(cx, 272, 354)?;
                } else if option == 4 {
                    player.teleport(cx, 187, 297)?;
                } else if option == 5 {
                    player.teleport(cx, 218, 271)?;
                } else if option == 6 {
                    player.teleport(cx, 316, 199)?;
                } else if option == 7 {
                    player.teleport(cx, 271, 195)?;
                } else if option == 8 {
                    player.teleport(cx, 224, 110)?;
                } else if option == 9 {
                    player.teleport(cx, 264, 148)?;
                } else if option == 10 {
                    player.teleport(cx, 143, 173)?;
                } else if option == 11 {
                    player.teleport(cx, 505, 456)?;
                } else if option == 12 {
                    if player.get_config(cx)?.want_openpk_points(cx)?
                        || (player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                            && (player.get_cache(cx)?.get_int(cx, "mage_arena")? >= 2))
                    {
                        teleport(cx, player, 471, 3385)?;
                        player.message(cx, Some("you are teleported further under ground"))?;
                    } else {
                        mes(cx, &["you step into the pool"])?;
                        delay(cx, 2).await?;
                        mes(cx, &["you wet your boots"])?;
                        delay(cx, 2).await?;
                    }
                }
            }
            if obj.get_id(cx)? == 1166 {
                mes(cx, &["you step into the sparkling water"])?;
                delay(cx, 2).await?;
                mes(cx, &["you feel energy rush through your veins"])?;
                delay(cx, 2).await?;
                teleport(cx, player, 447, 3373)?;
                player.message(cx, Some("you are teleported to kolodions cave"))?;
            }
            Ok(())
        })
    }
}
