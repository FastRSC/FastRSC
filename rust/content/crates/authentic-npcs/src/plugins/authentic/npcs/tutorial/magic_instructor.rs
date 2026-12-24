// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/MagicInstructor.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MagicInstructor {
    me: Weak<MagicInstructor>,
}
impl MagicInstructor {
    pub fn new(cx: &Cx) -> Result<Rc<MagicInstructor>> {
        Ok(Rc::new_cyclic(|me| MagicInstructor { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MagicInstructor> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn option_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Ok move your mouse over the book icon on the menu bar",
                "this is your magic menu",
                "You will see at level 1 magic you can only cast wind strike",
                "move your mouse over the wind strike text",
                "If you look at the bottom of the magic window",
                "You will see more information about the spell",
                "runes required for the spell have two numbers over them",
                "The first number is how many runes you have",
                "The second is how many runes the spell requires",
                "Speak to me again when you have checked this",
            ],
        )
        .await?;
        player.get_cache(cx)?.set(cx, "tutorial", 75)?;
        Ok(())
    }
}
impl TalkNpcTrigger for MagicInstructor {
    /// Tutorial island magic instructor
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 70)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["there's good magic potential in this one", "Yes definitely something I can work with"],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["Hmm are you talking about me?", "teach me some magic"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Yes that is the one of which I speak"]).await?;
                    self.option_dialogue(cx, player, n).await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Teacher, yes I am one of them"]).await?;
                    self.option_dialogue(cx, player, n).await?;
                }
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? == 75)
            {
                say(cx, Some(player), Some(n), &["I don't have the runes to cast wind strike"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["How do you expect to do magic without runes?", "Ok I shall have to provide you with runes"],
                )
                .await?;
                player.message(cx, Some("The instructor gives you some runes"))?;
                give(cx, Some(player), ItemId::AIR_RUNE.id(), 12)?;
                give(cx, Some(player), ItemId::MIND_RUNE.id(), 8)?;
                give(cx, Some(player), ItemId::WATER_RUNE.id(), 3)?;
                give(cx, Some(player), ItemId::EARTH_RUNE.id(), 2)?;
                give(cx, Some(player), ItemId::BODY_RUNE.id(), 1)?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ok look at your spell list now",
                        "You will see you have the runes for the spell",
                        "And it shows up yellow in your list",
                    ],
                )
                .await?;
                player.get_cache(cx)?.set(cx, "tutorial", 76)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && ((player.get_cache(cx)?.get_int(cx, "tutorial")? == 76)
                    || (player.get_cache(cx)?.get_int(cx, "tutorial")? == 77))
            {
                // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
                // recordings show.
                let mut chicken: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::CHICKEN.id(), 8)?;
                if chicken.is_none() {
                    // if no chicken around invokes one, see: https://youtu.be/EIOVbx6usE0?t=1095
                    npcsay(cx, Some(player), Some(n), &["I think we need a chicken"]).await?;
                    player.message(cx, Some("The wizard waves his arms around and chants"))?;
                    chicken = addnpc_world_i32_i32_i32(cx, player.get_world(cx)?, NpcId::CHICKEN.id(), 218, 755)?;
                    action_sender::send_tele_bubble(cx, Some(player), 218, 755, true)?;
                    for pe in nn(&player.get_view_area(cx)?)?.get_players_in_view(cx)?.to_vec() {
                        action_sender::send_tele_bubble(cx, Some(pe), 218, 755, true)?;
                    }
                } else {
                    if player.get_cache(cx)?.get_int(cx, "tutorial")? == 76 {
                        npcsay(cx, Some(player), chicken, &["cluck"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Aha a chicken",
                                "An Ideal wind strike target",
                                "ok click on the wind strike spell in your spell list",
                                "then click on the chicken to chose it as a target",
                            ],
                        )
                        .await?;
                        player.get_cache(cx)?.set(cx, "tutorial", 77)?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "To shoot a wind strike at a chicken",
                                "select the book icon in the menu bar",
                                "then click on the yellow wind strike text",
                                "then left click on the chicken to cast the spell",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), chicken, &["cluck"]).await?;
                        player.get_cache(cx)?.set(cx, "tutorial", 78)?;
                    }
                }
            } else {
                // it is authentic that there is no real check on whether or not the user has cast magic.
                // the trigger for advancing is as shown here... just talk to the Magic Instructor a bunch.
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well done",
                        "As you get a higher magic level",
                        "You will be able to cast all sorts of interesting spells",
                        "Now go through the next door",
                    ],
                )
                .await?;
                // A deliberate deviation (design §2, U76): no stage, which only a fixture leaves, is not advanced.
                if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                    && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 80)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 80)?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MAGIC_INSTRUCTOR.id());
    }
}
