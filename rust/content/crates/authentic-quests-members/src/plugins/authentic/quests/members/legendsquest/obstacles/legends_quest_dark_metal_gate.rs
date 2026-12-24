// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestDarkMetalGate.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::external::spell_def::SpellDef;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::net::rsc::handlers::spell_handler;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_loc_trigger::SpellLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestDarkMetalGate {
    me: Weak<LegendsQuestDarkMetalGate>,
}
impl LegendsQuestDarkMetalGate {
    pub const DARK_METAL_GATE: i32 = 1165;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestDarkMetalGate>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestDarkMetalGate { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestDarkMetalGate> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for LegendsQuestDarkMetalGate {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == LegendsQuestDarkMetalGate::DARK_METAL_GATE);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestDarkMetalGate::DARK_METAL_GATE {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    if player.get_y(cx)? <= 3715 {
                        mes(cx, &["You open the gates and walk through.."])?;
                        delay(cx, 2).await?;
                        player.teleport(cx, 474, 3720)?;
                        player.message(cx, Some("You magically appear in another area of the cave system."))?;
                        return Ok(());
                    }
                    mes(cx, &["This gate is fused with rock, it doesn't seem possible to open it."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["But it does look slightly strange in some way."])?;
                    delay(cx, 2).await?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "search") {
                    mes(cx, &["It just looks like a normal gate..."])?;
                    delay(cx, 5).await?;
                    mes(cx, &["At first..."])?;
                    delay_none(cx).await?;
                    mes(cx, &["And then you notice that some of the bars of metal make up letters."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["After some time you manage to make sense of it..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Would you like to read it?"])?;
                    delay(cx, 2).await?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I'll read it.", "No, I don't want to read that.", "Search further..."],
                    )
                    .await?;
                    if menu == 0 {
                        mes(cx, &["You attempt to read the message in the gate..."])?;
                        delay(cx, 2).await?;
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "Gates of metal will not be kind, % %To those who care not for the way of mind. % %To all men of learning and supernatural powers, % %With book and rune spend the long dark hours. % %If passage further you would endure, % %Give me a taste of your power so pure. % %",
                            true,
                        )?;
                    } else if menu == 1 {
                        player.message(cx, Some("You decide not to read the message."))?;
                    } else if menu == 2 {
                        mes(cx, &["You scour the gate for any more clues..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Something etched into the wall nearby catches your eye..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["It looks like a picture of four pillars or constructions."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Over the first pillar is a picture of a cloud..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Over the second pillar are some etched flickering flames..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Over the third pillar is the carved image of a dew drop or a tear..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Over the fourth pillar is the likeness of a ploughed field..."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["All of these images are contained within a sphere."])?;
                        delay(cx, 2).await?;
                        say(cx, Some(player), None, &["Hmmm, I wonder what they could mean?"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl SpellLocTrigger for LegendsQuestDarkMetalGate {
    fn on_spell_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        obj: GameObject,
        spell: SpellDef,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestDarkMetalGate::DARK_METAL_GATE {
                match nn(&spell.get_name(cx)?)?.as_str() {
                    "Charge Fire Orb" | "Charge air Orb" | "Charge Water Orb" | "Charge earth Orb" => {
                        if !spell_handler::check_and_remove_runes(cx, player, Some(spell))? {
                            return Ok(());
                        }
                        mes(cx, &["The orb shatters with the power of the magic."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["The spell works and the gates open."])?;
                        delay(cx, 2).await?;
                        player.teleport(cx, 474, 3714)?;
                        mes(cx, &["You magically appear in a different part of the cave system."])?;
                        delay(cx, 8).await?;
                        mes(cx, &["It seems that the gate was a test of magical ability."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["As soon as you enter this room, you are filled with dread."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["In the centre of the room is a large gaping hole."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["It goes down a long way..."])?;
                        delay(cx, 2).await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_spell_loc(&self, cx: &Cx, player: Player, obj: GameObject, spell: SpellDef) -> Result<bool> {
        return Ok(obj.get_id(cx)? == LegendsQuestDarkMetalGate::DARK_METAL_GATE);
    }
}
