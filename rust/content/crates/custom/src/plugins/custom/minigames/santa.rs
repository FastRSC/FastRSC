// Translated from fastrsc/content/plugins/custom/minigames/Santa.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::minigames::micetomeetyou::eak_the_mouse::EakTheMouse;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Santa {
    me: Weak<Santa>,
}
impl Santa {
    pub fn new(cx: &Cx) -> Result<Rc<Santa>> {
        Ok(Rc::new_cyclic(|me| Santa { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Santa> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Santa {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(cx, &["Ho Ho Ho"]).await?;
            rune_script::npcsay(cx, &[Some(format!("Merry Xmas, {}!", player.get_username(cx)?))]).await?;
            rune_script::say(cx, &["Merry Christmas Santa!"]).await?;
            if !player.get_cache(cx)?.has_key(cx, Some("yoyo"))? {
                rune_script::say(cx, &["Do you have anything you need taken care of?"]).await?;
                rune_script::say(cx, &["Like, repairing your sleigh"]).await?;
                rune_script::say(cx, &["or helping feed your reigndeer"]).await?;
                rune_script::say(cx, &["or generally saving Christmas in some way?"]).await?;
                rune_script::npcsay(cx, &["Ho ho, no. Everything is well and jolly this year."]).await?;
                if fastrsc_java::string::to_lower_case(&player.get_username(cx)?).contains("evequill") {
                    // gender neutral
                    rune_script::npcsay(cx, &["Thankyou though. You've been very good this year"]).await?;
                } else {
                    rune_script::npcsay(
                        cx,
                        &[Some(format!(
                            "Thankyou though. You've been a good {} this year",
                            (if player.is_male(cx)? { "boy".to_string() } else { "girl".to_string() })
                        ))],
                    )
                    .await?;
                }
                rune_script::npcsay(cx, &["So I have something special for you"]).await?;
                if player.get_carried_items(cx)?.get_inventory(cx)?.full(cx)? {
                    rune_script::npcsay(cx, &["once you're able to carry it hohoho..."]).await?;
                    return Ok(());
                }
                player.get_cache(cx)?.store_str_i64(
                    cx,
                    Some("yoyo"),
                    player.get_world(cx)?.today(cx)?.get_year(cx)? as i64,
                )?;
                give(cx, Some(player), ItemId::YOYO.id(), 1)?;
                rune_script::npcsay(
                    cx,
                    &["Many years ago, I made yo-yos for all the good boys and girls in RuneScape 2"],
                )
                .await?;
                rune_script::npcsay(
                    cx,
                    &["Though I would have liked to, I couldn't come back to RuneScape 1 that year."],
                )
                .await?;
                rune_script::npcsay(
                    cx,
                    &["It's quite a bit later now, but I hope my yo-yos will still bring you joy."],
                )
                .await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@red@M@whi@e@gre@r@whi@r@red@y @red@C@whi@h@gre@r@whi@i@red@s@whi@t@gre@m@whi@a@red@s@whi@!"),
                )?;
            // "Merry Christmas!"
            } else {
                let santa_multi: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(npc),
                    false,
                    &["Are you sure you really don't need anything?", "Thanks for the yoyo"],
                )
                .await?;
                if santa_multi == 0 {
                    rune_script::say(cx, &["Are you sure you really don't need anything?"]).await?;
                    rune_script::npcsay(cx, &["Well, if you really feel like doing something for me"]).await?;
                    rune_script::npcsay(cx, &["I'm a bit peckish after handing out all these yoyos"]).await?;
                    rune_script::npcsay(cx, &["I do enjoy a delicious christmas cookie, if you could."]).await?;
                    rune_script::npcsay(cx, &["And perhaps a beverage...?"]).await?;
                } else if santa_multi == 1 {
                    rune_script::say(cx, &["Thankyou for the yoyo"]).await?;
                    rune_script::say(cx, &["It's really cool"]).await?;
                    rune_script::npcsay(cx, &["Ho Ho Ho!"]).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("yoyo_plays"))? {
                        rune_script::npcsay(cx, &["That's elven enginuity for you!"]).await?;
                    // {{sic}}
                    } else {
                        rune_script::npcsay(cx, &["You should try Playing with it!"]).await?;
                        rune_script::npcsay(cx, &["Then you'd really see how cool it is"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::SANTA.id());
    }
}
impl UseNpcTrigger for Santa {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut present_amount: i32 = 0;
            match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                ItemId::STAR_COOKIE | ItemId::CANE_COOKIE | ItemId::TREE_COOKIE => {
                    if player.get_carried_items(cx)?.remove_item_bool(cx, Some(item), true)? > ((-1) as i64) {
                        rune_script::npcsay(cx, &["HO HO HO!!"]).await?;
                        rune_script::npcsay(cx, &["These cookies are great, thankyou so much"]).await?;
                        present_amount = 1;
                    }
                }
                ItemId::GNOME_WAITER_CHOC_CRUNCHIES
                | ItemId::GNOME_WAITER_SPICE_CRUNCHIES
                | ItemId::GNOME_WAITER_TOAD_CRUNCHIES
                | ItemId::GNOME_WAITER_WORM_CRUNCHIES => {
                    if player.get_carried_items(cx)?.remove_item_bool(cx, Some(item), true)? > ((-1) as i64) {
                        rune_script::npcsay(cx, &["Gnome crunchies! I love those guys"]).await?;
                        rune_script::npcsay(cx, &["I've sometimes recruited the gnomes out there you know"]).await?;
                        rune_script::npcsay(cx, &["A very smart people, very clever, great at making toys and things"])
                            .await?;
                        rune_script::npcsay(cx, &["And the workshop is already built for their size! Ho Ho Ho!"])
                            .await?;
                        rune_script::mes(
                            cx,
                            &["Santa enjoys the crunchie and really seems touched by your christmas spirit"],
                        )?;
                        present_amount = 1;
                    }
                }
                ItemId::CHOC_CRUNCHIES
                | ItemId::SPICE_CRUNCHIES
                | ItemId::TOAD_CRUNCHIES
                | ItemId::WORM_CRUNCHIES
                | ItemId::GNOMECRUNCHIE => {
                    if player.get_carried_items(cx)?.remove_item_bool(cx, Some(item), true)? > ((-1) as i64) {
                        rune_script::npcsay(cx, &["Homemade crunchies? Gosh, you really are a good one"]).await?;
                        rune_script::npcsay(cx, &["Straight to the top of the Nice list for you!"]).await?;
                        rune_script::mes(
                            cx,
                            &["Santa enjoys the crunchie and really seems touched by your christmas spirit"],
                        )?;
                        present_amount = 3;
                    }
                }
                ItemId::BURNT_GNOMECRUNCHIE => {
                    rune_script::npcsay(cx, &["Oh Oh Oh..."]).await?;
                    rune_script::npcsay(cx, &["Child, you've burned them."]).await?;
                    rune_script::npcsay(
                        cx,
                        &["though i appreciate your effort, ... I know you can do better next time..."],
                    )
                    .await?;
                }
                ItemId::CHOCOLATY_MILK | ItemId::MILK | ItemId::GLASS_MILK => {
                    if player.get_carried_items(cx)?.remove_item_bool(cx, Some(item), true)? > ((-1) as i64) {
                        rune_script::npcsay(cx, &["HO HO HO!!"]).await?;
                        rune_script::npcsay(cx, &["Wonderful, thankyou."]).await?;
                        rune_script::npcsay(
                            cx,
                            &["except, I wonder if you have anything a bit... stiffer, for me to drink?"],
                        )
                        .await?;
                        present_amount = 1;
                    }
                }
                ItemId::ASGARNIAN_ALE
                | ItemId::BEER
                | ItemId::DRAGON_BITTER
                | ItemId::DWARVEN_STOUT
                | ItemId::GREENMANS_ALE
                | ItemId::GROG
                | ItemId::WIZARDS_MIND_BOMB
                | ItemId::BRANDY
                | ItemId::GIN
                | ItemId::KARAMJA_RUM
                | ItemId::KHALI_BREW
                | ItemId::VODKA
                | ItemId::WHISKY
                | ItemId::DRAYNOR_WHISKY
                | ItemId::WINE
                | ItemId::ODD_LOOKING_COCKTAIL
                | ItemId::BLURBERRY_SPECIAL
                | ItemId::CHOCOLATE_SATURDAY
                | ItemId::DRUNK_DRAGON
                | ItemId::FRUIT_BLAST
                | ItemId::PINEAPPLE_PUNCH
                | ItemId::SGG
                | ItemId::WIZARD_BLIZZARD
                | ItemId::BLURBERRY_BARMAN_BLURBERRY_SPECIAL
                | ItemId::BLURBERRY_BARMAN_CHOCOLATE_SATURDAY
                | ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON
                | ItemId::BLURBERRY_BARMAN_FRUIT_BLAST
                | ItemId::BLURBERRY_BARMAN_PINEAPPLE_PUNCH
                | ItemId::BLURBERRY_BARMAN_SGG
                | ItemId::BLURBERRY_BARMAN_WIZARD_BLIZZARD
                | ItemId::POISON_CHALICE => {
                    rune_script::mes(cx, &["There is a twinkle in Santa's eye"])?;
                    rune_script::delay(cx, 3).await?;
                    if player.get_carried_items(cx)?.remove_item_bool(cx, Some(item), true)? > ((-1) as i64) {
                        rune_script::npcsay(cx, &["Cheers!"]).await?;
                        rune_script::mes(
                            cx,
                            &[format!(
                                "Santa downs the {} in one big swig",
                                nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                            .as_str()],
                        )?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::npcsay(cx, &["Straight to the top of the Nice list for you!"]).await?;
                        present_amount = 2;
                    }
                }
                ItemId::SANTAS_HAT => {
                    rune_script::npcsay(cx, &["That looks just like the hat I lost decades ago..."]).await?;
                }
                ItemId::YOYO => {
                    rune_script::npcsay(cx, &["That's for you...!"]).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("yoyo_plays"))? {
                        rune_script::npcsay(cx, &["Try right clicking it and selecting the Play option"]).await?;
                        rune_script::npcsay(cx, &["It took my finest elves to figure out how to make it work here"])
                            .await?;
                    }
                }
                ItemId::RESETCRYSTAL => {
                    rune_script::npcsay(cx, &["Ho ho ho... Well, time to head back to the North Pole!"]).await?;
                    npc.set_unregistering(cx, true)?;
                }
                ItemId::EAK_THE_MOUSE => {
                    rune_script::npcsay(cx, &["Ho ho ho!"]).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("eak_met_santa"))? {
                        rune_script::npcsay(cx, &["And what a brave mouse this one is"]).await?;
                        rune_script::npcsay(cx, &["A very good mouse indeed."]).await?;
                        rune_script::mes(cx, &["Eak looks so proud"])?;
                        rune_script::delay(cx, 4).await?;
                        if EakTheMouse::eak_can_talk(cx, player)? {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: He said I'm a good mouse"])?;
                            rune_script::delay(cx, 4).await?;
                        }
                        rune_script::npcsay(cx, &["Such a good mouse deserves some Christmas cheese"]).await?;
                        player.get_cache(cx)?.store(cx, Some("eak_met_santa"), true)?;
                        give(cx, Some(player), ItemId::CHEESE.id(), 3)?;
                        rune_script::mes(cx, &["Eak squeaks excitedly and immediately eats some of the cheese"])?;
                        rune_script::delay(cx, 4).await?;
                        if EakTheMouse::eak_can_talk(cx, player)? {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Thankyou Santa"])?;
                            rune_script::delay(cx, 4).await?;
                        }
                        rune_script::npcsay(cx, &["You're welcome, sweet Eak"]).await?;
                    } else {
                        rune_script::npcsay(cx, &["Merry Christmas Eak"]).await?;
                        if EakTheMouse::eak_can_talk(cx, player)? {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Merry Christmas Santa!!"])?;
                            rune_script::delay(cx, 4).await?;
                        } else {
                            rune_script::mes(cx, &["@yel@Eak the Mouse: Squeak!!"])?;
                            rune_script::delay(cx, 4).await?;
                        }
                    }
                }
                _ => {
                    rune_script::npcsay(cx, &["Hoohh... thankyou but I don't need that"]).await?;
                }
            }
            if present_amount > 0 {
                if player.get_config(cx)?.santa_gives_presents(cx)? {
                    rune_script::npcsay(cx, &["Here's something extra for you this year"]).await?;
                    give(cx, Some(player), ItemId::PRESENT.id(), present_amount)?;
                } else {
                    rune_script::npcsay(cx, &["Very much appreciated"]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::SANTA.id());
    }
}
