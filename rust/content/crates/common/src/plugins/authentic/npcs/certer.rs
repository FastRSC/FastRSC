// Translated from fastrsc/content/plugins/authentic/npcs/Certer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::external::certer_def::CerterDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_java::format::Arg;

/// The static fields of `Certer` that are no constants, one set per world.
pub struct CerterStatics {
    // For custom content, use item on certer
    pub certer_table: Field<Map<i32, Arr<i32>>>,
    pub cert_to_item_ids: Field<Map<i32, i32>>,
}
impl Statics for CerterStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_certer_table: Map<i32, Arr<i32>> = {
            let made = Map::hash();
            //official certers
            //forester is custom certer if wc guild enabled
            //sidney smith is in its own file
            // Fish
            made.put(
                NpcId::NILES.id(),
                arr![
                    ItemId::SWORDFISH.id(),
                    ItemId::RAW_SWORDFISH.id(),
                    ItemId::LOBSTER.id(),
                    ItemId::RAW_LOBSTER.id(),
                ],
            );
            made.put(
                NpcId::SETH.id(),
                arr![
                    ItemId::SWORDFISH.id(),
                    ItemId::RAW_SWORDFISH.id(),
                    ItemId::LOBSTER.id(),
                    ItemId::RAW_LOBSTER.id(),
                ],
            );
            made.put(
                NpcId::ORVEN.id(),
                arr![
                    ItemId::SWORDFISH.id(),
                    ItemId::RAW_SWORDFISH.id(),
                    ItemId::LOBSTER.id(),
                    ItemId::RAW_LOBSTER.id(),
                ],
            );
            // Member's fish
            made.put(
                NpcId::OWEN.id(),
                arr![ItemId::BASS.id(), ItemId::RAW_BASS.id(), ItemId::SHARK.id(), ItemId::RAW_SHARK.id(),],
            );
            made.put(
                NpcId::PADIK.id(),
                arr![ItemId::BASS.id(), ItemId::RAW_BASS.id(), ItemId::SHARK.id(), ItemId::RAW_SHARK.id(),],
            );
            // Ores
            made.put(
                NpcId::GILES.id(),
                arr![
                    ItemId::IRON_ORE.id(),
                    ItemId::COAL.id(),
                    ItemId::SILVER.id(),
                    ItemId::GOLD.id(),
                    ItemId::MITHRIL_ORE.id(),
                ],
            );
            made.put(
                NpcId::JINNO.id(),
                arr![
                    ItemId::IRON_ORE.id(),
                    ItemId::COAL.id(),
                    ItemId::SILVER.id(),
                    ItemId::GOLD.id(),
                    ItemId::MITHRIL_ORE.id(),
                ],
            );
            // Bars
            made.put(
                NpcId::MILES.id(),
                arr![
                    ItemId::IRON_BAR.id(),
                    ItemId::SILVER_BAR.id(),
                    ItemId::STEEL_BAR.id(),
                    ItemId::GOLD_BAR.id(),
                    ItemId::MITHRIL_BAR.id(),
                ],
            );
            made.put(
                NpcId::WATTO.id(),
                arr![
                    ItemId::IRON_BAR.id(),
                    ItemId::SILVER_BAR.id(),
                    ItemId::STEEL_BAR.id(),
                    ItemId::GOLD_BAR.id(),
                    ItemId::MITHRIL_BAR.id(),
                ],
            );
            // Logs
            made.put(
                NpcId::CHUCK.id(),
                arr![ItemId::WILLOW_LOGS.id(), ItemId::MAPLE_LOGS.id(), ItemId::YEW_LOGS.id(),],
            );
            // The following is custom - only if the Woodcutting guild is enabled.
            made.put(
                NpcId::FORESTER.id(),
                arr![ItemId::WILLOW_LOGS.id(), ItemId::MAPLE_LOGS.id(), ItemId::YEW_LOGS.id(),],
            );
            // Sidney Smith
            made.put(
                NpcId::SIDNEY_SMITH.id(),
                arr![
                    ItemId::FULL_SUPER_ATTACK_POTION.id(),
                    ItemId::FULL_SUPER_STRENGTH_POTION.id(),
                    ItemId::FULL_SUPER_DEFENSE_POTION.id(),
                    ItemId::FULL_RESTORE_PRAYER_POTION.id(),
                    ItemId::DRAGON_BONES.id(),
                    ItemId::LIMPWURT_ROOT.id(),
                ],
            );
            // Mortimer (custom)
            made.put(
                NpcId::MORTIMER.id(),
                arr![
                    ItemId::RUNE_STONE.id(),
                    ItemId::FULL_STAT_RESTORATION_POTION.id(),
                    ItemId::FULL_CURE_POISON_POTION.id(),
                    ItemId::FULL_POISON_ANTIDOTE.id(),
                ],
            );
            // Randolph (custom)
            made.put(
                NpcId::RANDOLPH.id(),
                arr![ItemId::GIANT_CARP.id(), ItemId::LAVA_EEL.id(), ItemId::MANTA_RAY.id(), ItemId::SEA_TURTLE.id(),],
            );
            made
        };
        #[allow(unused_mut)]
        let mut st_cert_to_item_ids: Map<i32, i32> = {
            let made = Map::hash();
            made.put(ItemId::SWORDFISH_CERTIFICATE.id(), ItemId::SWORDFISH.id());
            made.put(ItemId::RAW_SWORDFISH_CERTIFICATE.id(), ItemId::RAW_SWORDFISH.id());
            made.put(ItemId::LOBSTER_CERTIFICATE.id(), ItemId::LOBSTER.id());
            made.put(ItemId::RAW_LOBSTER_CERTIFICATE.id(), ItemId::RAW_LOBSTER.id());
            made.put(ItemId::BASS_CERTIFICATE.id(), ItemId::BASS.id());
            made.put(ItemId::RAW_BASS_CERTIFICATE.id(), ItemId::RAW_BASS.id());
            made.put(ItemId::SHARK_CERTIFICATE.id(), ItemId::SHARK.id());
            made.put(ItemId::RAW_SHARK_CERTIFICATE.id(), ItemId::RAW_SHARK.id());
            made.put(ItemId::IRON_ORE_CERTIFICATE.id(), ItemId::IRON_ORE.id());
            made.put(ItemId::COAL_CERTIFICATE.id(), ItemId::COAL.id());
            made.put(ItemId::SILVER_CERTIFICATE.id(), ItemId::SILVER.id());
            made.put(ItemId::GOLD_CERTIFICATE.id(), ItemId::GOLD.id());
            made.put(ItemId::MITHRIL_ORE_CERTIFICATE.id(), ItemId::MITHRIL_ORE.id());
            made.put(ItemId::IRON_BAR_CERTIFICATE.id(), ItemId::IRON_BAR.id());
            made.put(ItemId::SILVER_BAR_CERTIFICATE.id(), ItemId::SILVER_BAR.id());
            made.put(ItemId::STEEL_BAR_CERTIFICATE.id(), ItemId::STEEL_BAR.id());
            made.put(ItemId::GOLD_BAR_CERTIFICATE.id(), ItemId::GOLD_BAR.id());
            made.put(ItemId::MITHRIL_BAR_CERTIFICATE.id(), ItemId::MITHRIL_BAR.id());
            made.put(ItemId::WILLOW_LOGS_CERTIFICATE.id(), ItemId::WILLOW_LOGS.id());
            made.put(ItemId::MAPLE_LOGS_CERTIFICATE.id(), ItemId::MAPLE_LOGS.id());
            made.put(ItemId::YEW_LOGS_CERTIFICATE.id(), ItemId::YEW_LOGS.id());
            made.put(ItemId::SUPER_ATTACK_POTION_CERTIFICATE.id(), ItemId::FULL_SUPER_ATTACK_POTION.id());
            made.put(ItemId::SUPER_DEFENSE_POTION_CERTIFICATE.id(), ItemId::FULL_SUPER_DEFENSE_POTION.id());
            made.put(ItemId::SUPER_STRENGTH_POTION_CERTIFICATE.id(), ItemId::FULL_SUPER_STRENGTH_POTION.id());
            made.put(ItemId::PRAYER_POTION_CERTIFICATE.id(), ItemId::FULL_RESTORE_PRAYER_POTION.id());
            made.put(ItemId::DRAGON_BONE_CERTIFICATE.id(), ItemId::DRAGON_BONES.id());
            made.put(ItemId::LIMPWURT_ROOT_CERTIFICATE.id(), ItemId::LIMPWURT_ROOT.id());
            made.put(ItemId::RUNE_STONE_CERTIFICATE.id(), ItemId::RUNE_STONE.id());
            made.put(ItemId::STAT_RESTORATION_POTION_CERTIFICATE.id(), ItemId::FULL_STAT_RESTORATION_POTION.id());
            made.put(ItemId::GIANT_CARP_CERTIFICATE.id(), ItemId::GIANT_CARP.id());
            made.put(ItemId::LAVA_EEL_CERTIFICATE.id(), ItemId::LAVA_EEL.id());
            made.put(ItemId::POISON_ANTIDOTE_CERTIFICATE.id(), ItemId::FULL_POISON_ANTIDOTE.id());
            made.put(ItemId::MANTA_RAY_CERTIFICATE.id(), ItemId::MANTA_RAY.id());
            made.put(ItemId::SEA_TURTLE_CERTIFICATE.id(), ItemId::SEA_TURTLE.id());
            made.put(ItemId::CURE_POISON_POTION_CERTIFICATE.id(), ItemId::FULL_CURE_POISON_POTION.id());
            made
        };
        Ok(CerterStatics {
            certer_table: Field::new(st_certer_table),
            cert_to_item_ids: Field::new(st_cert_to_item_ids),
        })
    }
}
pub struct Certer {
    me: Weak<Certer>,
    pub certers: Field<Arr<i32>>,
}
impl Certer {
    pub fn new(cx: &Cx) -> Result<Rc<Certer>> {
        #[allow(unused_mut)]
        let mut this_certers: Arr<i32> = arr![
            NpcId::GILES.id(),
            NpcId::MILES.id(),
            NpcId::NILES.id(),
            NpcId::JINNO.id(),
            NpcId::WATTO.id(),
            NpcId::OWEN.id(),
            NpcId::CHUCK.id(),
            NpcId::ORVEN.id(),
            NpcId::PADIK.id(),
            NpcId::SETH.id(),
        ];
        Ok(Rc::new_cyclic(|me| Certer { me: me.clone(), certers: Field::new(this_certers) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Certer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn begin_cert_exchange(
        &self,
        cx: &Cx,
        certer_def: Option<CerterDef>,
        player: Player,
        npc: Npc,
    ) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[Some(format!("Welcome to my {} exchange stall", nn(&certer_def)?.get_type(cx)?))],
        )
        .await?;
        let ending: String = if ((npc.get_id(cx)? == NpcId::MILES.id()) || (npc.get_id(cx)? == NpcId::CHUCK.id()))
            || (npc.get_id(cx)? == NpcId::WATTO.id())
        {
            "s".to_string()
        } else {
            "".to_string()
        };
        // First Certer Menu
        let mut first_type: i32 = self.first_menu(cx, certer_def, ending.clone(), player, npc).await?;
        if first_type == 0 {
            say(cx, Some(player), Some(npc), &["I have some certificates to trade in"]).await?;
        } else if (first_type == 1) && (!player.get_cert_opt_out(cx)?) {
            say(
                cx,
                Some(player),
                Some(npc),
                &[Some(format!("I have some {}{} to trade in", nn(&certer_def)?.get_type(cx)?, ending))],
            )
            .await?;
        } else if (first_type == 1) && player.get_cert_opt_out(cx)? {
            // convert to an "equivalent" option 2 for the informational menu, handled separately
            first_type += 1;
        }
        let mut second_type: i32 = -1;
        //informational only
        if first_type != 2 {
            // Second Certer Menu
            second_type = self.second_menu(cx, certer_def, ending.clone(), player, npc, first_type).await?;
        }
        // Final Certer Menu
        match first_type {
            0 => {
                //cert to item
                if second_type != (-1) {
                    self.decert_menu(cx, certer_def, ending.clone(), player, npc, second_type).await?;
                }
            }
            1 => {
                //item to cert
                if second_type != (-1) {
                    self.cert_menu(cx, certer_def, ending.clone(), player, npc, second_type).await?;
                }
            }
            2 => {
                //informational
                self.inf_menu(cx, certer_def, ending.clone(), player, npc).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn first_menu(
        &self,
        cx: &Cx,
        certer_def: Option<CerterDef>,
        ending: String,
        player: Player,
        npc: Npc,
    ) -> Result<i32> {
        let options: List<String> = List::new();
        options.add("I have some certificates to trade in".to_string());
        if !player.get_cert_opt_out(cx)? {
            options.add(format!("I have some {}{} to trade in", nn(&certer_def)?.get_type(cx)?, ending));
        }
        options.add(format!("What is a {} exchange stall?", nn(&certer_def)?.get_type(cx)?));
        let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
        return Ok(multi_player_npc_bool_strs(
            cx,
            player,
            Some(npc),
            false,
            &options.to_array_into(&final_options).to_vec(),
        )
        .await?); //do not send over
    }
    pub async fn second_menu(
        &self,
        cx: &Cx,
        certer_def: Option<CerterDef>,
        ending: String,
        player: Player,
        n: Npc,
        option: i32,
    ) -> Result<i32> {
        if option == (-1) {
            return Ok(-1);
        }
        let names: Arr<Option<String>> = nn(&certer_def)?.get_cert_names(cx)?;
        let opts: Arr<Option<String>> = if option == 0 {
            nn(&certer_def)?.get_from_cert_opts(cx)?
        } else {
            if option == 1 { nn(&certer_def)?.get_to_cert_opts(cx)? } else { Arr::filled(0, None)? }
        };
        // authentic bug on original rsc - menu to cert was shifted by 2 for fish
        let shift: i32 =
            if fastrsc_java::string::equals_ignore_case(&nn(&certer_def)?.get_type(cx)?, "fish") && (option == 1) {
                2
            } else {
                0
            };
        names.as_list().rotate(shift);
        opts.as_list().rotate(shift);
        match option {
            0 => {
                player.message(cx, Some("what sort of certificate do you wish to trade in?"))?;
                return Ok(multi_player_npc_bool_strs(cx, player, Some(n), false, &opts.to_vec()).await?);
            }
            1 => {
                player.message(
                    cx,
                    Some(&format!(
                        "what sort of {}{} do you wish to trade in?",
                        nn(&certer_def)?.get_type(cx)?,
                        ending
                    )),
                )?;
                return Ok(multi_player_npc_bool_strs(cx, player, Some(n), false, &opts.to_vec()).await?);
            }
            _ => {
                return Ok(-1);
            }
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
    pub async fn decert_menu(
        &self,
        cx: &Cx,
        certer_def: Option<CerterDef>,
        ending: String,
        player: Player,
        npc: Npc,
        index: i32,
    ) -> Result<()> {
        let names: Arr<Option<String>> = nn(&certer_def)?.get_cert_names(cx)?;
        player.message(cx, Some("How many certificates do you wish to trade in?"))?;
        let mut cert_amount: i32 = 0;
        if nn(&config(cx)?)?.want_certer_bank_exchange(cx)? {
            cert_amount = multi_player_npc_bool_strs(
                cx,
                player,
                Some(npc),
                false,
                &["One", "two", "Three", "four", "five", "All to bank"],
            )
            .await?;
        } else {
            cert_amount =
                multi_player_npc_bool_strs(cx, player, Some(npc), false, &["One", "two", "Three", "four", "five"])
                    .await?;
        }
        if cert_amount < 0 {
            return Ok(());
        }
        let cert_id: i32 = nn(&certer_def)?.get_cert_id(cx, index)?;
        if cert_id < 0 {
            return Ok(());
        }
        let item_id: i32 = nn(&certer_def)?.get_item_id(cx, index)?;
        if cert_amount == 5 {
            if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                player.message(cx, Some("As an Ultimate Ironman, you cannot use certer bank exchange."))?;
                return Ok(());
            }
            cert_amount = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, cert_id, Some(false))?;
            if cert_amount <= 0 {
                player.message(
                    cx,
                    Some(&format!("You don't have any {} certificates to exchange", jstr(&names.get(index)?))),
                )?;
                return Ok(());
            }
            let bank_item: Item = Item::new_i32_i32(cx, item_id, cert_amount * 5)?;
            if nn(&player.get_bank(cx)?)?.can_hold(cx, bank_item)? {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, cert_id, cert_amount)?))?
                    > ((-1) as i64)
                {
                    if nn(&player.get_bank(cx)?)?.add_item_bool(cx, bank_item, false)? {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "You exchange the certificates, {} {} is added to your bank",
                                bank_item.get_amount(cx)?,
                                nn(&bank_item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )),
                        )?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("There was a problem exchanging certificates. Your certificates are returned."),
                        )?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new_i32_i32(cx, cert_id, cert_amount)?))?;
                    }
                }
            } else {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("Your bank seems to be too full to exchange certificates into it at this time."),
                )?;
            }
        } else {
            cert_amount += 1;
            let item_amount: i32 = cert_amount * 5;
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, cert_id, Some(false))? < cert_amount {
                player.message(cx, Some("You don't have that many certificates"))?;
                return Ok(());
            }
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, cert_id, cert_amount)?))?
                > ((-1) as i64)
            {
                player.message(
                    cx,
                    Some(&format!("You exchange your certificates for {}{}", nn(&certer_def)?.get_type(cx)?, ending)),
                )?;
                for x in 0..item_amount {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, item_id, 1)?))?;
                }
            }
        }
        Ok(())
    }
    pub async fn cert_menu(
        &self,
        cx: &Cx,
        certer_def: Option<CerterDef>,
        ending: String,
        player: Player,
        npc: Npc,
        index: i32,
    ) -> Result<()> {
        let names: Arr<Option<String>> = nn(&certer_def)?.get_cert_names(cx)?;
        player.message(
            cx,
            Some(&format!("How many {}{} do you wish to trade in?", nn(&certer_def)?.get_type(cx)?, ending)),
        )?;
        let mut cert_amount: i32 = 0;
        if nn(&config(cx)?)?.want_certer_bank_exchange(cx)? {
            cert_amount = multi_player_npc_bool_strs(
                cx,
                player,
                Some(npc),
                false,
                &["five", "ten", "Fifteen", "Twenty", "Twentyfive", "All from bank"],
            )
            .await?;
        } else {
            cert_amount = multi_player_npc_bool_strs(
                cx,
                player,
                Some(npc),
                false,
                &["five", "ten", "Fifteen", "Twenty", "Twentyfive"],
            )
            .await?;
        }
        if cert_amount < 0 {
            return Ok(());
        }
        let shift: i32 =
            if fastrsc_java::string::equals_ignore_case(&nn(&certer_def)?.get_type(cx)?, "fish") { 2 } else { 0 };
        let use_index: i32 = num::irem((index + shift), names.len())?;
        let cert_id: i32 = nn(&certer_def)?.get_cert_id(cx, use_index)?;
        if cert_id < 0 {
            return Ok(());
        }
        let item_id: i32 = nn(&certer_def)?.get_item_id(cx, use_index)?;
        if cert_amount == 5 {
            if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                player.message(cx, Some("As an Ultimate Ironman. you cannot use certer bank exchange."))?;
                return Ok(());
            }
            cert_amount = (nn(&player.get_bank(cx)?)?.count_id(cx, item_id)? / 5);
            let item_amount: i32 = cert_amount * 5;
            if item_amount <= 0 {
                player.message(
                    cx,
                    Some(&format!("You don't have any {} to certificate", jstr(&names.get(use_index)?))),
                )?;
                return Ok(());
            }
            if nn(&player.get_bank(cx)?)?.remove_item_bool(
                cx,
                Some(Item::new_i32_i32(cx, item_id, item_amount)?),
                false,
            )? {
                player.message(
                    cx,
                    Some(&format!(
                        "You exchange the {}, {} {} is taken from your bank",
                        nn(&certer_def)?.get_type(cx)?,
                        item_amount,
                        nn(&player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_entity_handler(cx)?
                            .get_item_def(cx, item_id)?)?
                        .get_name(cx)?
                    )),
                )?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new_i32_i32(cx, cert_id, cert_amount)?))?;
            }
        } else {
            cert_amount += 1;
            let item_amount: i32 = cert_amount * 5;
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item_id, Some(false))? < item_amount {
                player.message(
                    cx,
                    Some(&format!(
                        "You don't have that {} {}{}",
                        (if ending == "" { "much".to_string() } else { "many".to_string() }),
                        nn(&certer_def)?.get_type(cx)?,
                        ending
                    )),
                )?;
                return Ok(());
            }
            player.message(
                cx,
                Some(&format!("You exchange your {}{} for certificates", nn(&certer_def)?.get_type(cx)?, ending)),
            )?;
            for x in 0..item_amount {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item_id)?))? == ((-1) as i64) {
                    return Ok(());
                }
            }
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, cert_id, cert_amount)?))?;
        }
        Ok(())
    }
    pub async fn inf_menu(
        &self,
        cx: &Cx,
        certer_def: Option<CerterDef>,
        ending: String,
        player: Player,
        npc: Npc,
    ) -> Result<()> {
        let mut item: String;
        match nn(&certer_def)?.get_type(cx)?.as_str() {
            "ore" => {
                item = "ores".to_string();
            }
            "bar" => {
                item = "bars".to_string();
            }
            "fish" => {
                item = "fish".to_string();
            }
            "log" => {
                item = "logs".to_string();
            }
            _ => {
                item = nn(&certer_def)?.get_type(cx)?;
            }
        }
        say(
            cx,
            Some(player),
            Some(npc),
            &[Some(format!("What is a {} exchange store?", nn(&certer_def)?.get_type(cx)?))],
        )
        .await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                Some(format!("You may exchange your {} here", item)),
                Some("For certificates which are light and easy to carry".to_string()),
                Some(format!("You can carry many of these certificates at once unlike {}", item)),
                Some(format!("5 {} will give you one certificate", item)),
                Some(format!("You may also redeem these certificates here for {} again", item)),
                Some("The advantage of doing this is".to_string()),
                Some(format!("You can trade large amounts of {} with other players quickly and safely", item)),
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn uim_cert(cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<()> {
        // Grab a bunch of info about the item and NPC for flavor text
        let is_noted: bool = item.get_noted(cx)?;
        let npc_name: Option<String> =
            nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, npc.get_id(cx)?)?)?
                .get_name(cx)?;
        let item_name: String = nn(&player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_item_def(cx, item.get_catalog_id(cx)?)?)?
        .get_name(cx)?;
        // Determine how much of the item the player is holding.
        // But only look for items of the same notedness that they handed the NPC.
        let total_held: i32 =
            player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, item.get_catalog_id(cx)?, Some(is_noted))?;
        let mut to_exchange: i32 = 0;
        // If the item is noted, we'll ask how many unnoted items they want.
        // If it's just items, we'll just note them all.
        if is_noted && (total_held > 1) {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[Some(format!("How many {} certificates would you like to exchange?", item_name))],
            )
            .await?;
            let option: i32 = multi(cx, player, Some(npc), &["One", "Two", "Five", "Ten", "Twenty-five"]).await?;
            match option {
                -1 => {
                    return Ok(());
                }
                0 => {
                    to_exchange = 1;
                }
                1 => {
                    to_exchange = 2;
                }
                2 => {
                    to_exchange = 5;
                }
                3 => {
                    to_exchange = 10;
                }
                4 => {
                    to_exchange = 25;
                }
                _ => {}
            }
            // Make sure they ain't trying to fib us
            to_exchange = to_exchange.min(total_held);
        } else {
            to_exchange = total_held;
        }
        mes(
            cx,
            &[format!(
                "You hand {} your {}{}{}",
                jstr(&npc_name),
                item_name,
                (if is_noted { " certificate".to_string() } else { "".to_string() }),
                (if to_exchange > 1 { "s".to_string() } else { "".to_string() })
            )
            .as_str()],
        )?;
        delay(cx, 3).await?;
        if is_noted {
            if player
                .get_carried_items(cx)?
                .remove(cx, Some(Item::new_i32_i32_bool(cx, item.get_catalog_id(cx)?, to_exchange, true)?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            {
                let mut i: i32 = 0;
                while i < to_exchange {
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                    i += 1;
                }
            }
        } else {
            // Remove the (non-noted) items
            // The items may be short by the end of the wait, a deliberate deviation (design §2, U179).
            if !ifheld(cx, player, item.get_catalog_id(cx)?, to_exchange)? {
                return Ok(());
            }
            {
                let mut i: i32 = 0;
                while i < to_exchange {
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32_bool(cx, item.get_catalog_id(cx)?, 1, false)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    i += 1;
                }
            }
            // Add back the noted items.
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32_bool(cx, item.get_catalog_id(cx)?, to_exchange, true)?))?;
        }
        mes(
            cx,
            &[format!(
                "{} hands you back {}{}{}{}",
                jstr(&npc_name),
                (if to_exchange > 1 { "some ".to_string() } else { "a ".to_string() }),
                item_name,
                (if is_noted { "".to_string() } else { " certificate".to_string() }),
                (if to_exchange > 1 { "s".to_string() } else { "".to_string() })
            )
            .as_str()],
        )?;
        delay(cx, 3).await?;
        Ok(())
    }
    pub async fn exchange_market_for_bank_certs(cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<()> {
        // Setup variables
        let npc_name: Option<String> = nn(&npc.get_def(cx)?)?.get_name(cx)?;
        let cert_item_name: String = nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
        let amount_held: i32 =
            player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, item.get_catalog_id(cx)?)?;
        // We have to multiply this by 5 since a market cert counts for 5 items.
        let amount_to_get: i32 = amount_held * 5;
        let item_to_get_id: i32 =
            nn(&cx.statics::<CerterStatics>()?.cert_to_item_ids.get().get(&item.get_catalog_id(cx)?))?;
        let item_to_get: Item = Item::new_i32_i32_bool(cx, item_to_get_id, amount_to_get, true)?;
        let new_item_name: String = nn(&item_to_get.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
        // Flavor text
        say(
            cx,
            Some(player),
            Some(npc),
            &[
                "Will you please exchange these near-useless market certificates?",
                "I'd like some much more useful bank certificates",
            ],
        )
        .await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[Some(format!(
                "Of course {}",
                (if player.is_male(cx)? { "sir".to_string() } else { "miss".to_string() })
            ))],
        )
        .await?;
        mes_npc_strs(cx, Some(npc), &[format!("You hand {} your {}", jstr(&npc_name), cert_item_name).as_str()])?;
        delay(cx, 3).await?;
        mes_npc_strs(
            cx,
            Some(npc),
            &[text::format(
                "%s hands you %d %s bank certificates",
                &[Arg::Str(npc_name.as_deref().unwrap_or("null")), Arg::Int(amount_to_get), Arg::Str(&new_item_name)],
            )?
            .as_str()],
        )?;
        delay(cx, 3).await?;
        if player
            .get_carried_items(cx)?
            .remove(cx, Some(Item::new_i32_i32(cx, item.get_catalog_id(cx)?, amount_held)?))?
            != ((-1) as i64)
        {
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(item_to_get))?;
            npcsay(cx, Some(player), Some(npc), &["There you go"]).await?;
            say(cx, Some(player), Some(npc), &["Thankyou very much"]).await?;
        }
        Ok(())
    }
    pub fn cert_exchange_block(cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        // Make sure the player is UIM
        if !player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
            return Ok(false);
        }
        // Make sure notes are enabled
        if !player.get_config(cx)?.want_bank_notes(cx)? {
            return Ok(false);
        }
        // Make sure they're using a market cert on the NPC
        if cx.statics::<CerterStatics>()?.cert_to_item_ids.get().contains_key(&item.get_catalog_id(cx)?) {
            // Make sure they're using it on the right NPC
            let item_id: i32 =
                nn(&cx.statics::<CerterStatics>()?.cert_to_item_ids.get().get(&item.get_catalog_id(cx)?))?;
            if cx.statics::<CerterStatics>()?.certer_table.get().contains_key(&npc.get_id(cx)?) {
                return Ok(in_array(
                    cx,
                    item_id,
                    cx.statics::<CerterStatics>()?.certer_table.get().get(&npc.get_id(cx)?),
                )?);
            }
        }
        return Ok(false);
    }
    pub fn uim_cert_block(cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        if player.get_iron_man(cx)? != IronmanMode::Ultimate.id() {
            return Ok(false);
        }
        // IF bank notes aren't enabled, don't block
        if !player.get_config(cx)?.want_bank_notes(cx)? {
            return Ok(false);
        }
        // If we're not using on a certer, don't block
        if !cx.statics::<CerterStatics>()?.certer_table.get().contains_key(&npc.get_id(cx)?) {
            return Ok(false);
        }
        // If we're using on the Forester, but the WC guild isn't enabled, don't block
        if (npc.get_id(cx)? == NpcId::FORESTER.id()) && (!player.get_config(cx)?.want_woodcutting_guild(cx)?) {
            return Ok(false);
        }
        // If we're using on a certer and it's a certable item, block
        return Ok(in_array(
            cx,
            item.get_catalog_id(cx)?,
            cx.statics::<CerterStatics>()?.certer_table.get().get(&npc.get_id(cx)?),
        )?);
    }
}
impl TalkNpcTrigger for Certer {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Forester (Log certer; custom)
            if (npc.get_id(cx)? == NpcId::FORESTER.id()) && (!nn(&config(cx)?)?.want_woodcutting_guild(cx)?) {
                return Ok(());
            }
            let certer_def: Option<CerterDef> =
                player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_certer_def(cx, npc.get_id(cx)?)?;
            if certer_def.is_none() {
                return Ok(());
            }
            self.begin_cert_exchange(cx, certer_def, player, npc).await?;
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((data_conversions::in_array(cx, Some(self.certers.get()), npc.get_id(cx)?)?)
            || ((npc.get_id(cx)? == NpcId::FORESTER.id()) && player.get_config(cx)?.want_woodcutting_guild(cx)?));
    }
}
impl UseNpcTrigger for Certer {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // If the item is a cert, we probably want to exchange it to a bank cert
            if cx.statics::<CerterStatics>()?.cert_to_item_ids.get().contains_key(&item.get_catalog_id(cx)?) {
                Certer::exchange_market_for_bank_certs(cx, player, npc, item).await?;
            } else {
                // Otherwise we will bank-cert the item
                Certer::uim_cert(cx, player, npc, item).await?;
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? != NpcId::SIDNEY_SMITH.id())
            && (Certer::uim_cert_block(cx, player, npc, item)?
                || Certer::cert_exchange_block(cx, player, npc, item)?));
    }
}
