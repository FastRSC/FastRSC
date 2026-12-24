// Translated from fastrsc/content/plugins/authentic/minigames/gnomebar/GnomeBar.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::reset_gnome_bartending;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeBar {
    me: Weak<GnomeBar>,
}
impl GnomeBar {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeBar>> {
        Ok(Rc::new_cyclic(|me| GnomeBar { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeBar> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn randomize_job(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let randomize: i32 = data_conversions::random(cx, 0, 4)?;
        if randomize == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["can you make me one pineapple punch, one choc saturday and one drunk dragon"],
            )
            .await?;
            say(cx, Some(player), Some(n), &["ok then i'll be back soon"]).await?;
        } else if randomize == 1 {
            npcsay(cx, Some(player), Some(n), &["ok, i need two wizard blizzards and an s.g.g."]).await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        } else if randomize == 2 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["ok, i need one wizard blizzard,one pineapple punch, one blurberry special", "and two fruit blasts"],
            )
            .await?;
            say(cx, Some(player), Some(n), &["i'll do my best"]).await?;
        } else if randomize == 3 {
            //dialogue recreated
            npcsay(cx, Some(player), Some(n), &["i just need two s.g.g. and one blurberry special"]).await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        } else if randomize == 4 {
            //dialogue recreated
            npcsay(cx, Some(player), Some(n), &["i just need one fruit blast"]).await?;
            say(cx, Some(player), Some(n), &["no problem"]).await?;
        }
        if !player.get_cache(cx)?.has_key(cx, Some("gnome_bar_job"))? {
            player.get_cache(cx)?.set(cx, "gnome_bar_job", randomize)?;
        }
        Ok(())
    }
    pub async fn my_current_job(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let job: i32 = player.get_cache(cx)?.get_int(cx, "gnome_bar_job")?;
        say(cx, Some(player), Some(n), &["hi"]).await?;
        npcsay(cx, Some(player), Some(n), &["have you made the order?"]).await?;
        if job == 0 {
            if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINEAPPLE_PUNCH.id(), Some(false))?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CHOCOLATE_SATURDAY.id(), Some(false))?)
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DRUNK_DRAGON.id(), Some(false))?
            {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["here you go, one pineapple punch, one choc saturday and one drunk dragon"],
                )
                .await?;
                player.message(
                    cx,
                    Some("you give blurberry one pineapple punch, one choc saturday and one drunk dragon"),
                )?;
                // The drinks may be gone by the end of the say, a deliberate deviation (design §2, U179).
                if ((!ifheld(cx, player, ItemId::PINEAPPLE_PUNCH.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::CHOCOLATE_SATURDAY.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::DRUNK_DRAGON.id(), 1)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PINEAPPLE_PUNCH.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_SATURDAY.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DRUNK_DRAGON.id())?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 360, true)?;
                npcsay(cx, Some(player), Some(n), &["that's blurberry-tastic"]).await?;
                player.message(cx, Some("blurberry gives you 100 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 100)?;
            } else {
                say(cx, Some(player), Some(n), &["not yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "ok, i need one pineapple punch, one choc saturday and one drunk dragon",
                        "let me know when you're done",
                    ],
                )
                .await?;
                return Ok(());
            }
        } else if job == 1 {
            if ifheld(cx, player, ItemId::WIZARD_BLIZZARD.id(), 2)?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SGG.id(), Some(false))?
            {
                say(cx, Some(player), Some(n), &["here you go, two wizard blizzards and an s.g.g."]).await?;
                player.message(cx, Some("you give blurberry two wizard blizzards and an s.g.g."))?;
                // The drinks may be gone by the end of the say, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::WIZARD_BLIZZARD.id(), 2)?)
                    || (!ifheld(cx, player, ItemId::SGG.id(), 1)?)
                {
                    return Ok(());
                }
                for i in 0..2 {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WIZARD_BLIZZARD.id())?))?;
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SGG.id())?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 360, true)?;
                npcsay(cx, Some(player), Some(n), &["that's excellent, here's your share of the profit"]).await?;
                player.message(cx, Some("blurberry gives you 150 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 150)?;
            } else {
                say(cx, Some(player), Some(n), &["not yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["ok, i need two wizard blizzards and an s.g.g.", "let me know when you're done"],
                )
                .await?;
                return Ok(());
            }
        } else if job == 2 {
            //dialogue recreated
            if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WIZARD_BLIZZARD.id(), Some(false))?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINEAPPLE_PUNCH.id(), Some(false))?)
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLURBERRY_SPECIAL.id(), Some(false))?)
                && ifheld(cx, player, ItemId::FRUIT_BLAST.id(), 2)?
            {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "here you go, one wizard blizzard,one pineapple punch, one blurberry special",
                        "and two fruit blasts",
                    ],
                )
                .await?;
                player.message(
                    cx,
                    Some("you give blurberry one wizard blizzard,one pineapple punch, one blurberry special"),
                )?;
                player.message(cx, Some("and two fruit blasts"))?;
                // The drinks may be gone by the end of the say, a deliberate deviation (design §2, U179).
                if (((!ifheld(cx, player, ItemId::WIZARD_BLIZZARD.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::PINEAPPLE_PUNCH.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::BLURBERRY_SPECIAL.id(), 1)?))
                    || (!ifheld(cx, player, ItemId::FRUIT_BLAST.id(), 2)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WIZARD_BLIZZARD.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PINEAPPLE_PUNCH.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLURBERRY_SPECIAL.id())?))?;
                for i in 0..2 {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FRUIT_BLAST.id())?))?;
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 540, true)?;
                npcsay(cx, Some(player), Some(n), &["wow fantastic, here's your share of the profit"]).await?;
                player.message(cx, Some("blurberry gives you 179 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 179)?;
            } else {
                say(cx, Some(player), Some(n), &["not yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "ok, i need one wizard blizzard,one pineapple punch, one blurberry special",
                        "and two fruit blasts",
                        "let me know when you're done",
                    ],
                )
                .await?;
                return Ok(());
            }
        } else if job == 3 {
            //dialogue recreated
            if ifheld(cx, player, ItemId::SGG.id(), 2)?
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLURBERRY_SPECIAL.id(), Some(false))?
            {
                say(cx, Some(player), Some(n), &["here you go, two s.g.g. and one blurberry special"]).await?;
                player.message(cx, Some("you give blurberry two s.g.g. and one blurberry special"))?;
                // The drinks may be gone by the end of the say, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::SGG.id(), 2)?)
                    || (!ifheld(cx, player, ItemId::BLURBERRY_SPECIAL.id(), 1)?)
                {
                    return Ok(());
                }
                for i in 0..2 {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SGG.id())?))?;
                }
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLURBERRY_SPECIAL.id())?))?;
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 360, true)?;
                npcsay(cx, Some(player), Some(n), &["great, here's your share of the profit"]).await?;
                player.message(cx, Some("blurberry gives you 120 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 120)?;
            } else {
                say(cx, Some(player), Some(n), &["not yet"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["ok, i need two s.g.g. and one blurberry special", "let me know when you're done"],
                )
                .await?;
                return Ok(());
            }
        } else if job == 4 {
            //dialogue recreated
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FRUIT_BLAST.id(), Some(false))? {
                say(cx, Some(player), Some(n), &["here you go, one fruit blast"]).await?;
                player.message(cx, Some("you give blurberry one fruit blast"))?;
                // The fruit blast may be gone by the end of the say, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FRUIT_BLAST.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 240, true)?;
                npcsay(cx, Some(player), Some(n), &["that's frutty-licious"]).await?;
                player.message(cx, Some("blurberry gives you 10 gold coins"))?;
                give(cx, Some(player), ItemId::COINS.id(), 10)?;
            } else {
                say(cx, Some(player), Some(n), &["not yet"]).await?;
                npcsay(cx, Some(player), Some(n), &["ok, i need one fruit blast", "let me know when you're done"])
                    .await?;
                return Ok(());
            }
        }
        player.get_cache(cx)?.remove(cx, Some("gnome_bar_job"))?;
        if !player.get_cache(cx)?.has_key(cx, Some("blurberry_jobs_completed"))? {
            player.get_cache(cx)?.set(cx, "blurberry_jobs_completed", 1)?;
        } else {
            let mut completed_jobs: i32 = player.get_cache(cx)?.get_int(cx, "blurberry_jobs_completed")?;
            player.get_cache(cx)?.set(cx, "blurberry_jobs_completed", {
                completed_jobs += 1;
                completed_jobs
            })?;
            if completed_jobs >= 250 {
                if player.get_config(cx)?.want_blurberry_badge(cx)? {
                    let carrrying_badge: bool =
                        player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLURBERRY_BADGE.id(), None)?;
                    let banked_badge: bool =
                        nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::BLURBERRY_BADGE.id())?;
                    if (!carrrying_badge) && (!banked_badge) {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "my my, what a good cocktail maker you have become",
                                "i have this special badge for the services you have offered",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::BLURBERRY_BADGE.id(), 1)?;
                        delay_none(cx).await?;
                        player.message(cx, Some("you are given a special badge"))?;
                    }
                }
                if !player.get_cache(cx)?.has_key(cx, Some("blurberry_complete_feed"))? {
                    player.send_mini_game_complete(
                        cx,
                        self.get_mini_game_id(cx)?,
                        Some("They have completed over 250 orders!".to_string()),
                    )?;
                    player.get_cache(cx)?.store(cx, Some("blurberry_complete_feed"), true)?;
                }
            }
        }
        npcsay(cx, Some(player), Some(n), &["could you make me another order"]).await?;
        let menu: i32 = multi_player_npc_bool_strs(
            cx,
            player,
            Some(n),
            false,
            &["I'm quite busy myself, sorry", "ok then, what do you need"],
        )
        .await?;
        //do not send over
        if menu == 0 {
            say(cx, Some(player), Some(n), &["i'm quite busy myself, sorry"]).await?;
            npcsay(cx, Some(player), Some(n), &["that's ok, come back when you're free"]).await?;
        } else if menu == 1 {
            say(cx, Some(player), Some(n), &["ok then, what do you need"]).await?;
            self.randomize_job(cx, player, n).await?;
        }
        Ok(())
    }
    pub async fn start_gnome_bar(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["hello"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["well hello there traveller", "if your looking for a cocktail the barman will happily make you one"],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["he looks pretty busy"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "I know,i just can't find any skilled staff",
                "I don't suppose your looking for some part time work?",
                "the pay isn't great but it's a good way to meet people",
            ],
        )
        .await?;
        let menu: i32 = multi(
            cx,
            player,
            Some(npc),
            &["no thanks i prefer to stay this side of the bar", "ok then i'll give it a go"],
        )
        .await?;
        if menu == 0 {
            // NOTHING
        } else if menu == 1 {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "excellent",
                    "it's not an easy job, i'll have to test you first",
                    "i'm sure you'll be great though",
                    "here, take this cocktail guide",
                ],
            )
            .await?;
            give(cx, Some(player), ItemId::GNOME_COCKTAIL_GUIDE.id(), 1)?;
            player.message(cx, Some("blurberry gives you a cocktail guide"))?;
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "the book tells you how to make all the cocktails we serve",
                    "I'll tell you what i need and you can make them",
                ],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["sounds easy enough"]).await?;
            npcsay(cx, Some(player), Some(npc), &["take a look at the book and then come and talk to me"]).await?;
            player.get_cache(cx)?.set(cx, "gnome_bartending", 1)?;
        }
        Ok(())
    }
    pub async fn assign_fruit_blast(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["hello blurberry"]).await?;
        npcsay(cx, Some(player), Some(npc), &["hi, are you ready to make your first cocktail?"]).await?;
        say(cx, Some(player), Some(npc), &["absolutely"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "ok then, to start with make me a fruit blast",
                "here, you'll need these ingredients",
                "but I'm afraid i can't give you any more if you mess up",
            ],
        )
        .await?;
        mes(cx, &["blurberry gives you two lemons,one orange, one pineapple"])?;
        delay(cx, 3).await?;
        give(cx, Some(player), ItemId::LEMON.id(), 2)?;
        give(cx, Some(player), ItemId::ORANGE.id(), 1)?;
        give(cx, Some(player), ItemId::FRESH_PINEAPPLE.id(), 1)?;
        give(cx, Some(player), ItemId::COCKTAIL_SHAKER.id(), 1)?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        give(cx, Some(player), ItemId::KNIFE.id(), 1)?;
        player.message(cx, Some("a cocktail shaker, a glass and a knife"))?;
        npcsay(cx, Some(player), Some(npc), &["let me know when you're done"]).await?;
        player.get_cache(cx)?.set(cx, "gnome_bartending", 2)?;
        Ok(())
    }
    pub async fn assign_drunk_dragon(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here you go"]).await?;
        mes(cx, &["you give blurberry the fruit blast"])?;
        delay(cx, 3).await?;
        // The fruit blast may be gone by the end of the wait, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FRUIT_BLAST.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("he takes a sip"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["hmmm... not bad, not bad at all", "now can you make me a drunk dragon", "here's what you need"],
        )
        .await?;
        player.message(cx, Some("blurberry gives you some vodka, some gin, some dwell berries..."))?;
        give(cx, Some(player), ItemId::VODKA.id(), 1)?;
        give(cx, Some(player), ItemId::GIN.id(), 1)?;
        give(cx, Some(player), ItemId::DWELLBERRIES.id(), 1)?;
        give(cx, Some(player), ItemId::FRESH_PINEAPPLE.id(), 1)?;
        give(cx, Some(player), ItemId::CREAM.id(), 1)?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        player.message(cx, Some("... some pineapple and some cream"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "i'm afraid i won't be able to give you anymore if you make a mistake though",
                "let me know when it's done",
            ],
        )
        .await?;
        player.get_cache(cx)?.set(cx, "gnome_bartending", 3)?;
        Ok(())
    }
    pub async fn assign_sgg(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here you go"]).await?;
        mes(cx, &["you give blurberry the drunk dragon"])?;
        delay(cx, 3).await?;
        // The drunk dragon may be gone by the end of the wait, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DRUNK_DRAGON.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 160, true)?;
        player.message(cx, Some("he takes a sip"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["woooo, that's some good stuff", "i can sell that", "there you go, your share of the profit"],
        )
        .await?;
        give(cx, Some(player), ItemId::COINS.id(), 1)?;
        player.message(cx, Some("blurberry gives you 1 gold coin"))?;
        say(cx, Some(player), Some(npc), &["thanks"]).await?;
        npcsay(cx, Some(player), Some(npc), &["okay then now i need an s g g"]).await?;
        say(cx, Some(player), Some(npc), &["a what?"]).await?;
        npcsay(cx, Some(player), Some(npc), &["a short green guy, and don't bring me a gnome", "here's all you need"])
            .await?;
        player.message(cx, Some("blurberry gives you four limes, some vodka and some equa leaves"))?;
        give(cx, Some(player), ItemId::LIME.id(), 4)?;
        give(cx, Some(player), ItemId::VODKA.id(), 1)?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        player.get_cache(cx)?.set(cx, "gnome_bartending", 4)?;
        Ok(())
    }
    pub async fn assign_chocolate_saturday(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here you go"]).await?;
        mes(cx, &["you give blurberry the short green guy"])?;
        delay(cx, 3).await?;
        // The short green guy may be gone by the end of the wait, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SGG.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 160, true)?;
        player.message(cx, Some("he takes a sip"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["hmmm, not bad, not bad at all", "i can sell that", "there you go, that's your share"],
        )
        .await?;
        player.message(cx, Some("blurberry gives you 1 gold coin"))?;
        give(cx, Some(player), ItemId::COINS.id(), 1)?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "you doing quite well, i'm impressed",
                "ok let's try a chocolate saturday, i love them",
                "here's your ingredients",
            ],
        )
        .await?;
        player.message(cx, Some("blurberry gives you some whisky, some milk, some equa leaves..."))?;
        player.message(cx, Some("a chocolate bar, some cream and some chocolate dust"))?;
        give(cx, Some(player), ItemId::WHISKY.id(), 1)?;
        give(cx, Some(player), ItemId::MILK.id(), 1)?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        give(cx, Some(player), ItemId::CHOCOLATE_BAR.id(), 1)?;
        give(cx, Some(player), ItemId::CREAM.id(), 1)?;
        give(cx, Some(player), ItemId::CHOCOLATE_DUST.id(), 1)?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        player.get_cache(cx)?.set(cx, "gnome_bartending", 5)?;
        Ok(())
    }
    pub async fn assign_blurberry_special(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["here.. try some"]).await?;
        mes(cx, &["you give blurberry the cocktail"])?;
        delay(cx, 3).await?;
        // The choc saturday may be gone by the end of the wait, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CHOCOLATE_SATURDAY.id())?))?
            == ((-1) as i64)
        {
            return Ok(());
        }
        player.inc_exp(cx, skill::cooking(cx)?.id(cx)?, 160, true)?;
        player.message(cx, Some("he takes a sip"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "that's blurberry-tastic",
                "you're quite a bartender",
                "okay ,lets test you once more",
                "try and make me a blurberry special",
                "then we'll see if you have what it takes",
                "here's your ingredients",
            ],
        )
        .await?;
        give(cx, Some(player), ItemId::VODKA.id(), 1)?;
        give(cx, Some(player), ItemId::GIN.id(), 1)?;
        give(cx, Some(player), ItemId::BRANDY.id(), 1)?;
        give(cx, Some(player), ItemId::LEMON.id(), 3)?;
        give(cx, Some(player), ItemId::ORANGE.id(), 2)?;
        give(cx, Some(player), ItemId::LIME.id(), 1)?;
        give(cx, Some(player), ItemId::EQUA_LEAVES.id(), 1)?;
        give(cx, Some(player), ItemId::COCKTAIL_GLASS.id(), 1)?;
        say(cx, Some(player), Some(npc), &["ok i'll do best"]).await?;
        npcsay(cx, Some(player), Some(npc), &[Some(player.get_text(cx, "GnomeBarImSureYoullMakeAGreatBartender")?)])
            .await?;
        player.get_cache(cx)?.set(cx, "gnome_bartending", 6)?;
        Ok(())
    }
    pub async fn complete_gnome_bar(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["I think i've made it right"]).await?;
        mes(cx, &["you give the blurberry special to blurberry"])?;
        delay(cx, 3).await?;
        // The cocktail may be gone by the end of the line, a deliberate deviation (design §2, U182).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLURBERRY_SPECIAL.id())?))?
            == ((-1) as i64)
        {
            return Ok(());
        }
        player.message(cx, Some("he takes a sip"))?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "well i never, incredible",
                "not many manage to get that right, but this is perfect",
                "It would be an honour to have you on the team",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["thanks"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "now if you ever want to make some money",
                "or want to improve your cooking skills just come and see me",
                "I'll tell you what drinks we need, and if you can, you make them",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["what about ingredients?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "I'm afraid i can't give you anymore for free",
                "but you can buy them from heckel funch the grocer",
                "I'll always pay you more for the cocktail than you paid for the ingredients",
                "and it's a great way to learn how to prepare food and drink",
            ],
        )
        .await?;
        player.get_cache(cx)?.set(cx, "gnome_bartending", 7)?;
        // COMPLETED TUTORIAL!
        Ok(())
    }
}
impl MiniGameInterface for GnomeBar {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::GNOME_BAR);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Gnome Bar (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-game complete handled already
    }
}
impl DropObjTrigger for GnomeBar {
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((item.get_catalog_id(cx)? == ItemId::FULL_COCKTAIL_GLASS.id())
                || (item.get_catalog_id(cx)? == ItemId::HALF_COCKTAIL_GLASS.id()))
                || (item.get_catalog_id(cx)? == ItemId::ODD_LOOKING_COCKTAIL.id())
            {
                reset_gnome_bartending(cx, player)?;
            }
            Ok(())
        })
    }
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(false);
    }
}
impl OpInvTrigger for GnomeBar {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GNOME_COCKTAIL_GUIDE.id());
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::GNOME_COCKTAIL_GUIDE.id() {
                player.message(cx, Some("you open blurberry's cocktail book"))?;
                player.message(cx, Some("inside are a list of cocktails"))?;
                let menu: i32 = multi_player_strs(cx, player, &["non alcoholic", "alcoholic"]).await?;
                if menu == 0 {
                    let non_alcoholic: i32 = multi_player_strs(cx, player, &["fruit blast", "pineapple punch"]).await?;
                    if non_alcoholic == 0 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Fruit blast% %Mix the juice of one lemon, one orange and one pineapple in the shaker% %Pour into glass and top with slices of lemon.",
                            true,
                        )?;
                    } else if non_alcoholic == 1 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Pineapple Punch% %mix the juice of two pineapples with the juice of one lemon and one orange% %pour the mix into a glass and add diced pineapple followed by diced lime% %top drink with one slice of lime",
                            true,
                        )?;
                    }
                } else if menu == 1 {
                    let alcoholic: i32 = multi_player_strs(
                        cx,
                        player,
                        &["drunkdragon", "sgg", "choc saturday", "blurberry special", "wizard blizzard"],
                    )
                    .await?;
                    if alcoholic == 0 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Drunk Dragon% %Mix vodka with gin and dwellberry juice% %Pour the mixture into a glass and add a diced pineapple.Next add a generous portion of cream% %Heat the drink briefly in a warm oven.. yum.",
                            true,
                        )?;
                    } else if alcoholic == 1 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@s g g - short green guy% %Mix vodka with the juice of three limes and pour into a glass% %sprinkle equa leaves over the top of the drink% %Finally add a slice of lime to finish the drink",
                            true,
                        )?;
                    } else if alcoholic == 2 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Choc Saturday% %Mix together whiskey, milk, equa leaves% %Pour mixture into a glass add some chocolate and briefly heat in the oven% %Then add a generous helping of cream% %Finish of the drink with sprinkled chocolate dust",
                            true,
                        )?;
                    } else if alcoholic == 3 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Blurberry Special% %Mix together vodka, gin and brandy% %Add to this the juice of two lemons and one orange and pour into the glass% %next add to the glass orange chunks and then lemon chunks% %Finish of with one lime slice and then add a sprinkling of equa leaves",
                            true,
                        )?;
                    } else if alcoholic == 4 {
                        action_sender::send_box(
                            cx,
                            Some(player),
                            "@yel@Wizard Blizzard% %thoroughly mix together the juice of one pinapple, one orange, one lemon and one lime% %Add to this two measures of vodka and one measure of gin% %Pour the mixture into a glass, top with pineapple chunks and then add slices of lime",
                            true,
                        )?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GnomeBar {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BLURBERRY.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::BLURBERRY.id() {
                if !player.get_cache(cx)?.has_key(cx, Some("gnome_bartending"))? {
                    self.start_gnome_bar(cx, player, npc).await?;
                } else {
                    let stage: i32 = player.get_cache(cx)?.get_int(cx, "gnome_bartending")?;
                    match stage {
                        // Assigns Fruit Blast
                        1 => {
                            self.assign_fruit_blast(cx, player, npc).await?;
                        }
                        // Returns Fruit Blast, Assigns Drunk Dragon
                        2 => {
                            npcsay(cx, Some(player), Some(npc), &["so where's my fruit blast"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::FRUIT_BLAST.id(),
                                Some(false),
                            )? {
                                self.assign_drunk_dragon(cx, player, npc).await?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["i don't know what you have there but it's no fruit blast"],
                                )
                                .await?;
                            }
                        }
                        // Returns Drunk Dragon, Assigns SGG
                        3 => {
                            say(cx, Some(player), Some(npc), &["hello blurberry"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["hello again traveller", "how did you do?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::DRUNK_DRAGON.id(),
                                Some(false),
                            )? {
                                self.assign_sgg(cx, player, npc).await?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["i dont know what that is but it's no drunk dragon"],
                                )
                                .await?;
                            }
                        }
                        // Returns SGG, Assigns Chocolate Saturday
                        4 => {
                            say(cx, Some(player), Some(npc), &["hi blurberry"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["so have you got my s g g?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SGG.id(), Some(false))? {
                                self.assign_chocolate_saturday(cx, player, npc).await?;
                            } else {
                                npcsay(cx, Some(player), Some(npc), &["i dont know what that is but it's no s g g"])
                                    .await?;
                            }
                        }
                        // Returns Chocolate Saturday, Assigns Blurberry Special
                        5 => {
                            say(cx, Some(player), Some(npc), &["hello blurberry"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["hello, how did it go with the choc saturday"])
                                .await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CHOCOLATE_SATURDAY.id(),
                                Some(false),
                            )? {
                                self.assign_blurberry_special(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["i haven't managed to make it yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["ok, it's one choc saturday i need", "well let me know when you're done"],
                                )
                                .await?;
                            }
                        }
                        // Returns Blurberry Special
                        6 => {
                            say(cx, Some(player), Some(npc), &["hi again"]).await?;
                            npcsay(cx, Some(player), Some(npc), &["so how did you do"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BLURBERRY_SPECIAL.id(),
                                Some(false),
                            )? {
                                self.complete_gnome_bar(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["I haven't managed to make it yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["I need one blurberry special", "well let me know when you're done"],
                                )
                                .await?;
                            }
                        }
                        // Current Job
                        7 => {
                            if player.get_cache(cx)?.has_key(cx, Some("gnome_bar_job"))? {
                                self.my_current_job(cx, player, npc).await?;
                            } else {
                                say(cx, Some(player), Some(npc), &["hello again blurberry"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["well hello traveller", "i'm quite busy as usual, any chance you could help"],
                                )
                                .await?;
                                let menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(npc),
                                    false,
                                    &["I'm quite busy myself, sorry", "ok then, what do you need"],
                                )
                                .await?;
                                //do not send over
                                if menu == 0 {
                                    say(cx, Some(player), Some(npc), &["i'm quite busy myself, sorry"]).await?;
                                    npcsay(cx, Some(player), Some(npc), &["that's ok, come back when you're free"])
                                        .await?;
                                } else if menu == 1 {
                                    say(cx, Some(player), Some(npc), &["ok then, what do you need"]).await?;
                                    self.randomize_job(cx, player, npc).await?;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(())
        })
    }
}
