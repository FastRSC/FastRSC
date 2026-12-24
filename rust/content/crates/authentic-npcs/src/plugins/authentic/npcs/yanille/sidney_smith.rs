// Translated from fastrsc/content/plugins/authentic/npcs/yanille/SidneySmith.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::npcs::certer::Certer;

pub struct SidneySmith {
    me: Weak<SidneySmith>,
}
impl SidneySmith {
    pub const SIDNEY_SMITH: i32 = NpcId::SIDNEY_SMITH.id();
    /// ITEM UNCERTED
    pub const PRAYER_RESTORE_POT: i32 = ItemId::FULL_RESTORE_PRAYER_POTION.id();
    pub const SUPER_ATTACK_POT: i32 = ItemId::FULL_SUPER_ATTACK_POTION.id();
    pub const SUPER_STRENGTH_POT: i32 = ItemId::FULL_SUPER_STRENGTH_POTION.id();
    pub const SUPER_DEFENSE_POT: i32 = ItemId::FULL_SUPER_DEFENSE_POTION.id();
    pub const DRAGON_BONES: i32 = ItemId::DRAGON_BONES.id();
    pub const LIMPWURT_ROOT: i32 = ItemId::LIMPWURT_ROOT.id();
    /// ITEM CERTED
    pub const PRAYER_CERT: i32 = ItemId::PRAYER_POTION_CERTIFICATE.id();
    pub const SUPER_ATTACK_CERT: i32 = ItemId::SUPER_ATTACK_POTION_CERTIFICATE.id();
    pub const SUPER_DEFENSE_CERT: i32 = ItemId::SUPER_DEFENSE_POTION_CERTIFICATE.id();
    pub const SUPER_STRENGTH_CERT: i32 = ItemId::SUPER_STRENGTH_POTION_CERTIFICATE.id();
    pub const DRAGON_BONES_CERT: i32 = ItemId::DRAGON_BONE_CERTIFICATE.id();
    pub const LIMPWURT_ROOT_CERT: i32 = ItemId::LIMPWURT_ROOT_CERTIFICATE.id();
    pub fn new(cx: &Cx) -> Result<Rc<SidneySmith>> {
        Ok(Rc::new_cyclic(|me| SidneySmith { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SidneySmith> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn sidney_cert(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Hello, I'm Sidney Smith, the certification Clerk.", "How can I help you ?"],
            )
            .await?;
            let options: List<String> = List::new();
            if !player.get_cert_opt_out(cx)? {
                options.add("I'd like to certificate some goods please.".to_string());
            }
            options.add("I'd like to change some certificates for goods please.".to_string());
            options.add("What is certification ?".to_string());
            options.add("Which goods do you certificate ?".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let mut menu: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_array_into(&final_options).to_vec())
                    .await?; //do not send over
            if (menu >= 0) && player.get_cert_opt_out(cx)? {
                menu += 1;
            }
            if menu == 0 {
                say(cx, Some(player), Some(n), &["I'd like to certificate some goods please."]).await?;
                Box::pin(self.sidney_cert(cx, player, n, Sidney::GOODS_TO_CERTIFICATE)).await?;
            } else if menu == 1 {
                say(cx, Some(player), Some(n), &["I'd like to change some certificates for goods please."]).await?;
                Box::pin(self.sidney_cert(cx, player, n, Sidney::CERTIFICATE_TO_GOODS)).await?;
            } else if menu == 2 {
                say(cx, Some(player), Some(n), &["What is certification?"]).await?;
                Box::pin(self.sidney_cert(cx, player, n, Sidney::WHAT_IS_CERTIFICATION)).await?;
            } else if menu == 3 {
                say(cx, Some(player), Some(n), &["Which goods do you certificate ?"]).await?;
                Box::pin(self.sidney_cert(cx, player, n, Sidney::WHICH_GOODS_DO_YOU_CERTIFICATE)).await?;
            }
        }
        match c_id {
            Sidney::WHICH_GOODS_DO_YOU_CERTIFICATE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, I can certificate the following items.",
                        "Prayer Restore Potion,",
                        "Super Attack Potion,",
                        "Super Defense Potion,",
                        "Super Strength Potion,",
                        "Dragon Bones,",
                        "and Limpwurt Root.",
                    ],
                )
                .await?;
                let options1: List<String> = List::new();
                options1.add("How many items do you need to make a certificate.".to_string());
                if !player.get_cert_opt_out(cx)? {
                    options1.add("I'd like to certificate some goods please.".to_string());
                }
                options1.add("I'd like to change some certificates for goods please.".to_string());
                options1.add("Ok, thanks.".to_string());
                let final_options: Arr<Option<String>> = Arr::filled(options1.size(), None)?;
                let mut sub_menu_one: i32 =
                    multi(cx, player, Some(n), &options1.to_array_into(&final_options).to_vec()).await?;
                if (sub_menu_one >= 1) && player.get_cert_opt_out(cx)? {
                    sub_menu_one += 1;
                }
                if sub_menu_one == 0 {
                    Box::pin(self.sidney_cert(cx, player, n, Sidney::HOW_MANY_ITEMS_TO_MAKE_CERTIFICATE)).await?;
                } else if sub_menu_one == 1 {
                    Box::pin(self.sidney_cert(cx, player, n, Sidney::GOODS_TO_CERTIFICATE)).await?;
                } else if sub_menu_one == 2 {
                    Box::pin(self.sidney_cert(cx, player, n, Sidney::CERTIFICATE_TO_GOODS)).await?;
                }
            }
            Sidney::WHAT_IS_CERTIFICATION => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It's quite easy really..",
                        "You swap some goods for certificates which are easier to store.",
                        "I specialise in certificating very rare items.",
                        "The kinds of items only Legendary Runescape citizens will own.",
                    ],
                )
                .await?;
                let options2: List<String> = List::new();
                if !player.get_cert_opt_out(cx)? {
                    options2.add("I'd like to certificate some goods please.".to_string());
                }
                options2.add("I'd like to change some certificates for goods please.".to_string());
                options2.add("Ok thanks.".to_string());
                let final_options2: Arr<Option<String>> = Arr::filled(options2.size(), None)?;
                let mut sub_menu_two: i32 =
                    multi(cx, player, Some(n), &options2.to_array_into(&final_options2).to_vec()).await?;
                if (sub_menu_two >= 0) && player.get_cert_opt_out(cx)? {
                    sub_menu_two += 1;
                }
                if sub_menu_two == 0 {
                    Box::pin(self.sidney_cert(cx, player, n, Sidney::GOODS_TO_CERTIFICATE)).await?;
                } else if sub_menu_two == 1 {
                    Box::pin(self.sidney_cert(cx, player, n, Sidney::CERTIFICATE_TO_GOODS)).await?;
                }
            }
            Sidney::HOW_MANY_ITEMS_TO_MAKE_CERTIFICATE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, you need at the least five items to make a certificate.",
                        "We'll turn any five items into one certificate.",
                        "It makes storage and transportation much easier.",
                    ],
                )
                .await?;
                let sub_menu_three: i32 =
                    multi(cx, player, Some(n), &["Which goods do you certificate?", "Ok, thanks."]).await?;
                if sub_menu_three == 0 {
                    Box::pin(self.sidney_cert(cx, player, n, Sidney::WHICH_GOODS_DO_YOU_CERTIFICATE)).await?;
                }
            }
            Sidney::CERTIFICATE_TO_GOODS => {
                if (((((!player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::PRAYER_CERT, Some(false))?)
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        SidneySmith::SUPER_ATTACK_CERT,
                        Some(false),
                    )?))
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        SidneySmith::SUPER_DEFENSE_CERT,
                        Some(false),
                    )?))
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        SidneySmith::SUPER_STRENGTH_CERT,
                        Some(false),
                    )?))
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        SidneySmith::DRAGON_BONES_CERT,
                        Some(false),
                    )?))
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        SidneySmith::LIMPWURT_ROOT_CERT,
                        Some(false),
                    )?)
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Sorry, but you don't have any certificates that I can change.",
                            "I can only change the following certificates into goods.",
                            "Dragon Bone Certificates,",
                            "Limpwurt Root Certificates,",
                            "Prayer Potion Certificates,",
                            "Super Attack Potion Certificates,",
                            "Super Defense Potion Certificates,",
                            "and Super Strength Potion Certificates.",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Ok then, which certificates would you like to change?"])
                        .await?;
                    self.cert_menu_one(cx, player, n).await?;
                }
            }
            Sidney::GOODS_TO_CERTIFICATE => {
                if (((((!ifheld(cx, player, SidneySmith::PRAYER_RESTORE_POT, 5)?)
                    && (!ifheld(cx, player, SidneySmith::SUPER_ATTACK_POT, 5)?))
                    && (!ifheld(cx, player, SidneySmith::SUPER_DEFENSE_POT, 5)?))
                    && (!ifheld(cx, player, SidneySmith::SUPER_STRENGTH_POT, 5)?))
                    && (!ifheld(cx, player, SidneySmith::DRAGON_BONES, 5)?))
                    && (!ifheld(cx, player, SidneySmith::LIMPWURT_ROOT, 5)?)
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Sorry, but you either don't have enough items for me to certificate.",
                            "or you don't have the right type of items for me to certificate.",
                        ],
                    )
                    .await?;
                    let sub_menu_four: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Which goods do you certificate?", "How many items do you need to make a certificate."],
                    )
                    .await?;
                    if sub_menu_four == 0 {
                        Box::pin(self.sidney_cert(cx, player, n, Sidney::WHICH_GOODS_DO_YOU_CERTIFICATE)).await?;
                    } else if sub_menu_four == 1 {
                        Box::pin(self.sidney_cert(cx, player, n, Sidney::HOW_MANY_ITEMS_TO_MAKE_CERTIFICATE)).await?;
                    }
                } else {
                    npcsay(cx, Some(player), Some(n), &["Which goods would you like to certificate?"]).await?;
                    self.goods_menu_one(cx, player, n).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn goods_menu_one(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let goods: i32 = multi_player_strs(
            cx,
            player,
            &[
                "* Prayer Restore Potion * ",
                "* Super Attack Potion *",
                "* Super Defense Potion *",
                "* Super Strength Potion *",
                "-*- Menu 2 -*-",
            ],
        )
        .await?;
        if goods == 0 {
            if ifheld(cx, player, SidneySmith::PRAYER_RESTORE_POT, 5)? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    false,
                    Item::new(cx, SidneySmith::PRAYER_RESTORE_POT)?,
                    Item::new(cx, SidneySmith::PRAYER_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You don't have any Prayer potions to certificate.",
                        "Which goods would you like to certificate?",
                    ],
                )
                .await?;
                Box::pin(self.goods_menu_one(cx, player, n)).await?;
            }
        } else if goods == 1 {
            if ifheld(cx, player, SidneySmith::SUPER_ATTACK_POT, 5)? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    false,
                    Item::new(cx, SidneySmith::SUPER_ATTACK_POT)?,
                    Item::new(cx, SidneySmith::SUPER_ATTACK_CERT)?,
                )
                .await?;
            } else {
                npcsay(cx, Some(player), Some(n), &["You don't have enough Super Attack potions to certificate."])
                    .await?;
                say(cx, Some(player), Some(n), &["Ok thanks."]).await?;
            }
        } else if goods == 2 {
            if ifheld(cx, player, SidneySmith::SUPER_DEFENSE_POT, 5)? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    false,
                    Item::new(cx, SidneySmith::SUPER_DEFENSE_POT)?,
                    Item::new(cx, SidneySmith::SUPER_DEFENSE_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You don't have any Super Defense potions to certificate.",
                        "Which goods would you like to certificate?",
                    ],
                )
                .await?;
                Box::pin(self.goods_menu_one(cx, player, n)).await?;
            }
        } else if goods == 3 {
            if ifheld(cx, player, SidneySmith::SUPER_STRENGTH_POT, 5)? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    false,
                    Item::new(cx, SidneySmith::SUPER_STRENGTH_POT)?,
                    Item::new(cx, SidneySmith::SUPER_STRENGTH_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You don't have any Super Strength potions to certificate.",
                        "Which goods would you like to certificate?",
                    ],
                )
                .await?;
                Box::pin(self.goods_menu_one(cx, player, n)).await?;
            }
        } else if goods == 4 {
            Box::pin(self.goods_menu_two(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn goods_menu_two(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let goods: i32 =
            multi_player_strs(cx, player, &["* Dragon Bones *", "* Limpwurt Root *", "-*- Menu 1 -*-"]).await?;
        if goods == 0 {
            if ifheld(cx, player, SidneySmith::DRAGON_BONES, 5)? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    false,
                    Item::new(cx, SidneySmith::DRAGON_BONES)?,
                    Item::new(cx, SidneySmith::DRAGON_BONES_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["You don't have any Dragon Bones to certificate.", "Which goods would you like to certificate?"],
                )
                .await?;
                Box::pin(self.goods_menu_one(cx, player, n)).await?;
            }
        } else if goods == 1 {
            if ifheld(cx, player, SidneySmith::LIMPWURT_ROOT, 5)? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    false,
                    Item::new(cx, SidneySmith::LIMPWURT_ROOT)?,
                    Item::new(cx, SidneySmith::LIMPWURT_ROOT_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You don't have any Limpwurt Roots to certificate.",
                        "Which goods would you like to certificate?",
                    ],
                )
                .await?;
                Box::pin(self.goods_menu_one(cx, player, n)).await?;
            }
        } else if goods == 2 {
            Box::pin(self.goods_menu_one(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn cert_menu_one(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let certs: i32 = multi_player_strs(
            cx,
            player,
            &[
                "* Restore Prayer Potion Certificates * ",
                "* Super Attack Potion Certificates *",
                "* Super Defense Potion Certificates *",
                "* Super Strength Potion Certificates *",
                "-*- Menu 2 -*-",
            ],
        )
        .await?;
        if certs == 0 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::PRAYER_CERT, Some(false))? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    true,
                    Item::new(cx, SidneySmith::PRAYER_RESTORE_POT)?,
                    Item::new(cx, SidneySmith::PRAYER_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Sorry, but you don't have any ", "Prayer Restore Potion Certificates to change."],
                )
                .await?;
            }
        } else if certs == 1 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::SUPER_ATTACK_CERT, Some(false))? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    true,
                    Item::new(cx, SidneySmith::SUPER_ATTACK_POT)?,
                    Item::new(cx, SidneySmith::SUPER_ATTACK_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Sorry, but you don't have any ", "Super attack Potion Certificates to change."],
                )
                .await?;
            }
        } else if certs == 2 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::SUPER_DEFENSE_CERT, Some(false))? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    true,
                    Item::new(cx, SidneySmith::SUPER_DEFENSE_POT)?,
                    Item::new(cx, SidneySmith::SUPER_DEFENSE_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Sorry, but you don't have any ", "Super Defense Potion Certificates to change."],
                )
                .await?;
            }
        } else if certs == 3 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::SUPER_STRENGTH_CERT, Some(false))? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    true,
                    Item::new(cx, SidneySmith::SUPER_STRENGTH_POT)?,
                    Item::new(cx, SidneySmith::SUPER_STRENGTH_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Sorry, but you don't have any ", "Super Strength Potion Certificates to change."],
                )
                .await?;
            }
        } else if certs == 4 {
            Box::pin(self.cert_menu_two(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn cert_menu_two(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let menu: i32 = multi_player_strs(
            cx,
            player,
            &["* Dragon Bones Certificates *", "* Limpwurt Root Certificates *", "-*- Menu 1 -*-"],
        )
        .await?;
        if menu == 0 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::DRAGON_BONES_CERT, Some(false))? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    true,
                    Item::new(cx, SidneySmith::DRAGON_BONES)?,
                    Item::new(cx, SidneySmith::DRAGON_BONES_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Sorry, but you don't have any ", "Dragon Bone Certificates to change."],
                )
                .await?;
            }
        } else if menu == 1 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, SidneySmith::LIMPWURT_ROOT_CERT, Some(false))? {
                self.calculate_exchange_menu(
                    cx,
                    player,
                    n,
                    true,
                    Item::new(cx, SidneySmith::LIMPWURT_ROOT)?,
                    Item::new(cx, SidneySmith::LIMPWURT_ROOT_CERT)?,
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Sorry, but you don't have any ", "Limpwurt Root Certificates to change."],
                )
                .await?;
            }
        } else if menu == 2 {
            Box::pin(self.cert_menu_one(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn calculate_exchange_menu(
        &self,
        cx: &Cx,
        player: Player,
        n: Npc,
        use_certificate: bool,
        i: Item,
        certificate: Item,
    ) -> Result<()> {
        let count: i32 = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .count_id_i32(cx, if use_certificate { certificate.get_catalog_id(cx)? } else { i.get_catalog_id(cx)? })?;
        let mut main_menu: i32 = -1;
        if use_certificate {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[Some(format!(
                    "How many {} certificates do you want to change?",
                    nn(&i.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                ))],
            )
            .await?;
            if count == 1 {
                let first_menu: i32 =
                    multi_player_strs(cx, player, &["None thanks.", "One Certificate please"]).await?;
                if first_menu != (-1) {
                    if first_menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["Ok, suit yourself."]).await?;
                        return Ok(());
                    } else if first_menu == 1 {
                        main_menu = 0;
                    }
                }
            } else if count == 2 {
                main_menu =
                    multi_player_strs(cx, player, &["One Certificate please", "Two Certificates Please"]).await?;
            } else if count == 3 {
                main_menu = multi_player_strs(
                    cx,
                    player,
                    &["One Certificate please", "Two Certificates Please", "Three Certificates Please."],
                )
                .await?;
            } else if count == 4 {
                main_menu = multi_player_strs(
                    cx,
                    player,
                    &[
                        "One Certificate please",
                        "Two Certificates Please",
                        "Three Certificates Please.",
                        "Four Certificates Please",
                    ],
                )
                .await?;
            } else if count >= 5 {
                main_menu = multi_player_strs(
                    cx,
                    player,
                    &[
                        "One Certificate please",
                        "Two Certificates Please",
                        "Three Certificates Please.",
                        "Four Certificates Please",
                        "Five Certificates Please.",
                    ],
                )
                .await?;
            }
        } else {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[Some(format!(
                    "How many {} would you like to certificate?",
                    nn(&i.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                ))],
            )
            .await?;
            if (count >= 5) && (count < 10) {
                let first_menu: i32 = multi_player_strs(cx, player, &["None", "Five"]).await?;
                if first_menu != (-1) {
                    if first_menu == 0 {
                        player.message(cx, Some("You decide not to change any items."))?;
                        return Ok(());
                    } else if first_menu == 1 {
                        main_menu = 0;
                    }
                }
            } else if (count >= 10) && (count < 15) {
                main_menu = multi_player_strs(cx, player, &["Five", "Ten"]).await?;
            } else if (count >= 15) && (count < 20) {
                main_menu = multi_player_strs(cx, player, &["Five", "Ten", "Fifteen"]).await?;
            } else if (count >= 20) && (count < 25) {
                main_menu = multi_player_strs(cx, player, &["Five", "Ten", "Fifteen", "Twenty"]).await?;
            } else if count >= 25 {
                main_menu = multi_player_strs(cx, player, &["Five", "Ten", "Fifteen", "Twenty", "Twenty Five"]).await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(format!(
                            "Sorry, but you don't have enough {}.",
                            nn(&i.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                        )),
                        Some("You need at least five to make a certificate.".to_string()),
                    ],
                )
                .await?;
                return Ok(());
            }
        }
        if main_menu != (-1) {
            if use_certificate {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[Some(format!(
                        "Ok, that's your {} certificates done.",
                        nn(&i.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    ))],
                )
                .await?;
                main_menu += 1;
                let item_amount: i32 = main_menu * 5;
                if player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new_i32_i32(cx, certificate.get_catalog_id(cx)?, main_menu)?))?
                    > ((-1) as i64)
                {
                    for x in 0..item_amount {
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new_i32_i32(cx, i.get_catalog_id(cx)?, 1)?))?;
                    }
                }
                say(cx, Some(player), Some(n), &["Ok thanks."]).await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[Some(format!(
                        "Ok, that's your {} certificated.",
                        nn(&i.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    ))],
                )
                .await?;
                main_menu += 1;
                let item_amount: i32 = main_menu * 5;
                // The items may be gone by the end of the dialogue, a deliberate deviation (design §2, U179).
                if !ifheld(cx, player, i.get_catalog_id(cx)?, item_amount)? {
                    return Ok(());
                }
                for x in 0..item_amount {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, i.get_catalog_id(cx)?)?))?;
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new_i32_i32(cx, certificate.get_catalog_id(cx)?, main_menu)?))?;
                say(cx, Some(player), Some(n), &["Ok thanks."]).await?;
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for SidneySmith {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == SidneySmith::SIDNEY_SMITH);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == SidneySmith::SIDNEY_SMITH {
                self.sidney_cert(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for SidneySmith {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == SidneySmith::SIDNEY_SMITH)
            && in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(SidneySmith::PRAYER_RESTORE_POT),
                    Obj::from(SidneySmith::SUPER_ATTACK_POT),
                    Obj::from(SidneySmith::SUPER_STRENGTH_POT),
                    Obj::from(SidneySmith::SUPER_DEFENSE_POT),
                    Obj::from(SidneySmith::DRAGON_BONES),
                    Obj::from(SidneySmith::LIMPWURT_ROOT),
                    Obj::from(SidneySmith::PRAYER_CERT),
                    Obj::from(SidneySmith::SUPER_ATTACK_CERT),
                    Obj::from(SidneySmith::SUPER_DEFENSE_CERT),
                    Obj::from(SidneySmith::SUPER_STRENGTH_CERT),
                    Obj::from(SidneySmith::DRAGON_BONES_CERT),
                    Obj::from(SidneySmith::LIMPWURT_ROOT_CERT),
                ],
            )?);
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Check if UIM want to exchange for bank or market certs
            if Certer::uim_cert_block(cx, player, npc, item)? {
                if item.get_noted(cx)? {
                    Certer::uim_cert(cx, player, npc, item).await?;
                    return Ok(());
                } else {
                    mes(cx, &["Would you like to exchange this item for bank or market certificates?"])?;
                    delay(cx, 3).await?;
                    let option: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &["Bank certificates", "Market certificates", "Nevermind"],
                    )
                    .await?;
                    if (option == (-1)) || (option == 2) {
                        return Ok(());
                    } else if option == 0 {
                        Certer::uim_cert(cx, player, npc, item).await?;
                        return Ok(());
                    }
                    // If they chose option 2, we do not return and carry on to the code below
                }
            } else if Certer::cert_exchange_block(cx, player, npc, item)? {
                mes(cx, &["Would you like to exchange this market certification for bank certifications or items?"])?;
                delay(cx, 3).await?;
                let option: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(npc),
                    false,
                    &["Bank certificates", "Items", "Nevermind"],
                )
                .await?;
                if (option == (-1)) || (option == 2) {
                    return Ok(());
                } else if option == 0 {
                    Certer::exchange_market_for_bank_certs(cx, player, npc, item).await?;
                    return Ok(());
                }
                // If they chose option 2, we do not return and carry on to the code below
            }
            if (npc.get_id(cx)? == SidneySmith::SIDNEY_SMITH)
                && in_array_object_objects(
                    cx,
                    Obj::from(item.get_catalog_id(cx)?),
                    &[
                        Obj::from(SidneySmith::PRAYER_RESTORE_POT),
                        Obj::from(SidneySmith::SUPER_ATTACK_POT),
                        Obj::from(SidneySmith::SUPER_STRENGTH_POT),
                        Obj::from(SidneySmith::SUPER_DEFENSE_POT),
                        Obj::from(SidneySmith::DRAGON_BONES),
                        Obj::from(SidneySmith::LIMPWURT_ROOT),
                        Obj::from(SidneySmith::PRAYER_CERT),
                        Obj::from(SidneySmith::SUPER_ATTACK_CERT),
                        Obj::from(SidneySmith::SUPER_DEFENSE_CERT),
                        Obj::from(SidneySmith::SUPER_STRENGTH_CERT),
                        Obj::from(SidneySmith::DRAGON_BONES_CERT),
                        Obj::from(SidneySmith::LIMPWURT_ROOT_CERT),
                    ],
                )?
            {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::FULL_RESTORE_PRAYER_POTION => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            false,
                            item,
                            Item::new(cx, SidneySmith::PRAYER_CERT)?,
                        )
                        .await?;
                    }
                    ItemId::FULL_SUPER_ATTACK_POTION => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            false,
                            item,
                            Item::new(cx, SidneySmith::SUPER_ATTACK_CERT)?,
                        )
                        .await?;
                    }
                    ItemId::FULL_SUPER_STRENGTH_POTION => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            false,
                            item,
                            Item::new(cx, SidneySmith::SUPER_STRENGTH_CERT)?,
                        )
                        .await?;
                    }
                    ItemId::FULL_SUPER_DEFENSE_POTION => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            false,
                            item,
                            Item::new(cx, SidneySmith::SUPER_DEFENSE_CERT)?,
                        )
                        .await?;
                    }
                    ItemId::DRAGON_BONES => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            false,
                            item,
                            Item::new(cx, SidneySmith::DRAGON_BONES_CERT)?,
                        )
                        .await?;
                    }
                    ItemId::LIMPWURT_ROOT => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            false,
                            item,
                            Item::new(cx, SidneySmith::LIMPWURT_ROOT_CERT)?,
                        )
                        .await?;
                    }
                    ItemId::PRAYER_POTION_CERTIFICATE => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            true,
                            Item::new(cx, SidneySmith::PRAYER_RESTORE_POT)?,
                            item,
                        )
                        .await?;
                    }
                    ItemId::SUPER_ATTACK_POTION_CERTIFICATE => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            true,
                            Item::new(cx, SidneySmith::SUPER_ATTACK_POT)?,
                            item,
                        )
                        .await?;
                    }
                    ItemId::SUPER_STRENGTH_POTION_CERTIFICATE => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            true,
                            Item::new(cx, SidneySmith::SUPER_STRENGTH_POT)?,
                            item,
                        )
                        .await?;
                    }
                    ItemId::SUPER_DEFENSE_POTION_CERTIFICATE => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            true,
                            Item::new(cx, SidneySmith::SUPER_DEFENSE_POT)?,
                            item,
                        )
                        .await?;
                    }
                    ItemId::DRAGON_BONE_CERTIFICATE => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            true,
                            Item::new(cx, SidneySmith::DRAGON_BONES)?,
                            item,
                        )
                        .await?;
                    }
                    ItemId::LIMPWURT_ROOT_CERTIFICATE => {
                        self.calculate_exchange_menu(
                            cx,
                            player,
                            npc,
                            true,
                            Item::new(cx, SidneySmith::LIMPWURT_ROOT)?,
                            item,
                        )
                        .await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
pub struct Sidney {
    me: Weak<Sidney>,
}
impl Sidney {
    pub const CERTIFICATE_TO_GOODS: i32 = 0;
    pub const GOODS_TO_CERTIFICATE: i32 = 1;
    pub const WHAT_IS_CERTIFICATION: i32 = 2;
    pub const WHICH_GOODS_DO_YOU_CERTIFICATE: i32 = 3;
    pub const HOW_MANY_ITEMS_TO_MAKE_CERTIFICATE: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<Sidney>> {
        Ok(Rc::new_cyclic(|me| Sidney { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Sidney> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
