// Translated from fastrsc/content/plugins/authentic/npcs/shilo/Yohnus.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Yohnus {
    me: Weak<Yohnus>,
}
impl Yohnus {
    pub fn new(cx: &Cx) -> Result<Rc<Yohnus>> {
        Ok(Rc::new_cyclic(|me| Yohnus { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Yohnus> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn fast_yohnus(&self, cx: &Cx, player: Player) -> Result<bool> {
        if player.get_iron_man(cx)? == IronmanMode::Ultimate.id() {
            if ifheld(cx, player, ItemId::COINS.id(), 20)? {
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
                return Ok(true);
            }
        }
        if nn(&player.get_bank(cx)?)?.count_id(cx, ItemId::COINS.id())? >= 20 {
            let _ = nn(&player.get_bank(cx)?)?.remove(cx, ItemId::COINS.id(), 20, false)?;
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn yohnus_chat(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let fast_pay_config: bool = player.get_world(cx)?.get_server(cx)?.get_config(cx)?.faster_yohnus(cx)?
            && (!player.get_qol_opt_out(cx)?);
        let is_ultimate: bool = player.get_iron_man(cx)? == IronmanMode::Ultimate.id();
        let options: List<String> = List::new();
        // Authentic options
        options.add("Use Furnace - 20 Gold".to_string());
        options.add("No thanks!".to_string());
        // Custom option
        if fast_pay_config {
            if is_ultimate {
                options.add("Take from Inventory Until Logout".to_string());
            } else {
                options.add("Take from Bank Until Logout".to_string());
            }
        }
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        let menu: i32 =
            multi_player_npc_bool_strs(cx, player, n, false, &options.to_array_into(&final_options).to_vec()).await?; //do not send over
        if menu == 0 {
            if ifheld(cx, player, ItemId::COINS.id(), 20)? {
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
                npcsay(cx, Some(player), n, &["Thanks Bwana!", "Enjoy the facilities!"]).await?;
                player.teleport(cx, 400, 844)?;
                player.message(cx, Some("You're shown into the Blacksmiths where you can see a furnace"))?;
            } else {
                npcsay(cx, Some(player), n, &["Sorry Bwana, it seems that you are short of funds."]).await?;
            }
        } else if menu == 1 {
            say(cx, Some(player), n, &["No thanks!"]).await?;
            npcsay(cx, Some(player), n, &["Very well Bwana, have a nice day."]).await?;
        } else if fast_pay_config && (menu == 2) {
            say(
                cx,
                Some(player),
                n,
                &[Some(format!(
                    "Sure, you can just take it from my {}",
                    (if is_ultimate { "inventory".to_string() } else { "bank".to_string() })
                ))],
            )
            .await?;
            if self.fast_yohnus(cx, player)? {
                npcsay(cx, Some(player), n, &["Thanks Bwana!", "Enjoy the facilities!"]).await?;
                player.teleport(cx, 400, 844)?;
                player.set_attribute(cx, "fast_yohnus", Obj::from(true))?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        Some("Sorry Bwana".to_string()),
                        Some(format!(
                            "You don't have enough coins in your {}",
                            (if is_ultimate { "inventory".to_string() } else { "bank".to_string() })
                        )),
                    ],
                )
                .await?;
                player.set_attribute(cx, "fast_yohnus", Obj::from(false))?;
            }
        }
        Ok(())
    }
}
impl OpBoundTrigger for Yohnus {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 165);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 165 {
                if player.get_y(cx)? <= 844 {
                    player.teleport(cx, 400, 845)?;
                    return Ok(());
                }
                // Custom fast pay feature
                let fast_pay_config: bool = player.get_world(cx)?.get_server(cx)?.get_config(cx)?.faster_yohnus(cx)?
                    && (!player.get_qol_opt_out(cx)?);
                let fast_pay: bool = nn(&player.get_attribute::<bool>(cx, "fast_yohnus", Some(false))?)?;
                if fast_pay_config && fast_pay {
                    let is_ultimate: bool = player.get_iron_man(cx)? == IronmanMode::Ultimate.id();
                    if self.fast_yohnus(cx, player)? {
                        player.message(
                            cx,
                            Some(&format!(
                                "Yohnus takes 20 coins from your {} and shows you inside",
                                (if is_ultimate { "inventory".to_string() } else { "bank".to_string() })
                            )),
                        )?;
                        player.teleport(cx, 400, 844)?;
                    } else {
                        player.message(
                            cx,
                            Some(&format!(
                                "You don't have enough coins in your {}",
                                (if is_ultimate { "inventory".to_string() } else { "bank".to_string() })
                            )),
                        )?;
                        player.set_attribute(cx, "fast_yohnus", Obj::from(false))?;
                    }
                    return Ok(());
                }
                let yohnus: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::YOHNUS.id(), 5)?;
                if yohnus.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        yohnus,
                        &[
                            "Sorry but the blacksmiths is closed.",
                            "But I can let you use the furnace at the cost",
                            "of 20 gold pieces.",
                        ],
                    )
                    .await?;
                    self.yohnus_chat(cx, player, yohnus).await?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Yohnus {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::YOHNUS.id() {
                say(cx, Some(player), Some(n), &["Hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["Hello Bwana, can I help you in anyway?"]).await?;
                self.yohnus_chat(cx, player, Some(n)).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::YOHNUS.id());
    }
}
