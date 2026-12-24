// Translated from fastrsc/content/plugins/custom/npcs/CustomCerter.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::npcs::certer::Certer;
use fastrsc_content_common::plugins::authentic::npcs::certer::CerterStatics;

/*
 * This file is used to handle any NPCs that will handle non-authentic certing
 */
pub struct CustomCerter {
    me: Weak<CustomCerter>,
    pub custom_certers: Field<Arr<i32>>,
}
impl CustomCerter {
    pub fn new(cx: &Cx) -> Result<Rc<CustomCerter>> {
        #[allow(unused_mut)]
        let mut this_custom_certers: Arr<i32> = arr![NpcId::MORTIMER.id(), NpcId::RANDOLPH.id(),];
        Ok(Rc::new_cyclic(|me| CustomCerter { me: me.clone(), custom_certers: Field::new(this_custom_certers) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CustomCerter> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_certable_item_names(
        &self,
        cx: &Cx,
        player: Player,
        items_certed: Option<Arr<i32>>,
    ) -> Result<List<String>> {
        let certable_item_names: List<String> = List::new();
        for item in nn(&items_certed)?.to_vec() {
            certable_item_names.add((nn(&Item::new(cx, item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?));
        }
        return Ok(certable_item_names.clone());
    }
    pub async fn cert(&self, cx: &Cx, player: Player, npc: Npc, items_certed: Option<Arr<i32>>) -> Result<()> {
        let certable_item_names: List<String> = self.get_certable_item_names(cx, player, items_certed.clone())?;
        let mut item_to_cert: i32 = -1;
        let mut item_to_cert_name: String = "".to_string();
        rune_script::mes(cx, &["Which items would you like to certificate?"])?;
        let choice: i32 = rune_script::multi_bool_strs(cx, false, &certable_item_names.to_array().to_vec()).await?;
        if choice == (-1) {
            return Ok(());
        }
        item_to_cert = nn(&items_certed)?.get(choice)?;
        item_to_cert_name = certable_item_names.get(choice)?;
        let mut cert_id: i32 = -1;
        // Maybe maintain two maps?
        for entry in cx.statics::<CerterStatics>()?.cert_to_item_ids.get().entries() {
            if entry.1.clone() == item_to_cert {
                cert_id = entry.0.clone();
            }
        }
        if cert_id == (-1) {
            return Ok(());
        }
        rune_script::mes(cx, &[format!("How much {} would you like me to certificate?", item_to_cert_name).as_str()])?;
        let mut cert_amount_choice: i32 = 0;
        if nn(&config(cx)?)?.want_certer_bank_exchange(cx)? {
            cert_amount_choice = rune_script::multi_bool_strs(
                cx,
                false,
                &["five", "ten", "Fifteen", "Twenty", "Twentyfive", "All from bank"],
            )
            .await?;
        } else {
            cert_amount_choice =
                rune_script::multi_bool_strs(cx, false, &["five", "ten", "Fifteen", "Twenty", "Twentyfive"]).await?;
        }
        if cert_amount_choice == (-1) {
            return Ok(());
        }
        if (cert_amount_choice == 5) && nn(&config(cx)?)?.want_certer_bank_exchange(cx)? {
            if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                rune_script::mes(cx, &["As an Ultimate Ironman, you cannot use this feature"])?;
                return Ok(());
            }
            let cert_item_count: i32 = nn(&player.get_bank(cx)?)?.count_id(cx, item_to_cert)?;
            if cert_item_count <= 0 {
                rune_script::mes(cx, &[format!("You don't have any {} in your bank", item_to_cert_name).as_str()])?;
                return Ok(());
            }
            let possible_certs: i32 = cert_item_count / 5;
            if possible_certs <= 0 {
                rune_script::mes(
                    cx,
                    &[format!("You do not have enough {} to certificate", item_to_cert_name).as_str()],
                )?;
                return Ok(());
            }
            let items_to_remove: i32 = possible_certs * 5;
            if nn(&player.get_bank(cx)?)?.remove(cx, item_to_cert, items_to_remove, false)? {
                rune_script::give(cx, cert_id, possible_certs)?;
                rune_script::mes(
                    cx,
                    &[format!(
                        "{} removes {} {} from your bank",
                        jstr(&nn(&npc.get_def(cx)?)?.get_name(cx)?),
                        items_to_remove,
                        item_to_cert_name
                    )
                    .as_str()],
                )?;
                rune_script::delay(cx, 3).await?;
                rune_script::mes(
                    cx,
                    &[format!("And hands you {} {} certificates", possible_certs, item_to_cert_name).as_str()],
                )?;
                rune_script::delay(cx, 3).await?;
            }
        } else {
            let cert_amount: i32 = (1 + cert_amount_choice) * 5;
            if !rune_script::ifheld(cx, item_to_cert, cert_amount)? {
                rune_script::mes(cx, &[format!("You don't have that much {}", item_to_cert_name).as_str()])?;
                return Ok(());
            }
            rune_script::mes(cx, &[format!("You exchange your {} for certificates", item_to_cert_name).as_str()])?;
            rune_script::remove(cx, item_to_cert, cert_amount)?;
            rune_script::give(cx, cert_id, cert_amount_choice + 1)?;
        }
        Ok(())
    }
    pub async fn uncert(&self, cx: &Cx, player: Player, npc: Npc, items_certed: Option<Arr<i32>>) -> Result<()> {
        let certable_item_names: List<String> = self.get_certable_item_names(cx, player, items_certed.clone())?;
        let mut uncert_item: i32 = -1;
        let mut uncert_item_name: String = "".to_string();
        rune_script::mes(cx, &["Which certificates would you like to change?"])?;
        let choice: i32 = rune_script::multi_bool_strs(cx, false, &certable_item_names.to_array().to_vec()).await?;
        if choice == (-1) {
            return Ok(());
        }
        uncert_item = nn(&items_certed)?.get(choice)?;
        uncert_item_name = certable_item_names.get(choice)?;
        let mut cert_id: i32 = -1;
        // Maybe maintain two maps?
        for entry in cx.statics::<CerterStatics>()?.cert_to_item_ids.get().entries() {
            if entry.1.clone() == uncert_item {
                cert_id = entry.0.clone();
            }
        }
        rune_script::mes(
            cx,
            &[format!("How many {} certificates would you like to change?", uncert_item_name).as_str()],
        )?;
        let mut cert_amount_choice: i32 = 0;
        if nn(&config(cx)?)?.want_certer_bank_exchange(cx)? {
            cert_amount_choice =
                rune_script::multi_bool_strs(cx, false, &["One", "two", "Three", "four", "five", "All to bank"])
                    .await?;
        } else {
            cert_amount_choice =
                rune_script::multi_bool_strs(cx, false, &["One", "two", "Three", "four", "five"]).await?;
        }
        if cert_amount_choice == (-1) {
            return Ok(());
        }
        if (cert_amount_choice == 5) && nn(&config(cx)?)?.want_certer_bank_exchange(cx)? {
            if player.is_iron_man(cx, IronmanMode::Ultimate.id())? {
                rune_script::mes(cx, &["As an Ultimate Ironman, you cannot use this feature"])?;
                return Ok(());
            }
            let certs_held: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, cert_id)?;
            if certs_held <= 0 {
                rune_script::mes(cx, &[format!("You don't have any {} certificates!", uncert_item_name).as_str()])?;
                return Ok(());
            }
            let uncert_item_amount: i32 = certs_held * 5;
            // Certificates whose items the bank cannot take stay in the pack, with the authentic certers' line (Certer.java:244), a deliberate deviation (design §2, U173).
            if !nn(&player.get_bank(cx)?)?.can_hold(cx, Item::new_i32_i32(cx, uncert_item, uncert_item_amount)?)? {
                rune_script::mes(
                    cx,
                    &["Your bank seems to be too full to exchange certificates into it at this time."],
                )?;
                return Ok(());
            }
            rune_script::remove(cx, cert_id, certs_held)?;
            let _ = nn(&player.get_bank(cx)?)?.add(cx, Item::new_i32_i32(cx, uncert_item, uncert_item_amount)?)?;
            rune_script::mes(cx, &["You exchange the certificates"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(
                cx,
                &[format!(
                    "{} places {} {} in your bank",
                    jstr(&nn(&npc.get_def(cx)?)?.get_name(cx)?),
                    uncert_item_amount,
                    uncert_item_name
                )
                .as_str()],
            )?;
            rune_script::delay(cx, 3).await?;
        } else {
            let cert_amount: i32 = cert_amount_choice + 1;
            let uncert_item_amount: i32 = (cert_amount_choice + 1) * 5;
            if !rune_script::ifheld(cx, cert_id, cert_amount)? {
                rune_script::mes(cx, &["You don't have that many certificates!"])?;
                return Ok(());
            }
            rune_script::remove(cx, cert_id, cert_amount)?;
            rune_script::mes(cx, &[format!("You exchange your certificates for {}", uncert_item_name).as_str()])?;
            rune_script::give(cx, uncert_item, uncert_item_amount)?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for CustomCerter {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Relevant information
            let npc_name: Option<String> = nn(&npc.get_def(cx)?)?.get_name(cx)?;
            let items_certed: Option<Arr<i32>> =
                cx.statics::<CerterStatics>()?.certer_table.get().get(&npc.get_id(cx)?);
            rune_script::npcsay(
                cx,
                &[Some(format!("Hello I'm {}", jstr(&npc_name))), Some("Welcome to my certificate stall".to_string())],
            )
            .await?;
            let options: List<String> = List::new();
            if !player.get_cert_opt_out(cx)? {
                options.add("I'd like to certificate some things please".to_string());
            }
            options.add("I'd like to change some certificates for items please".to_string());
            options.add("What things do you certificate?".to_string());
            // Specific to these NPCs. Perhaps future quest???
            if (npc.get_id(cx)? == NpcId::MORTIMER.id()) || (npc.get_id(cx)? == NpcId::RANDOLPH.id()) {
                options.add("Who are you?".to_string());
            }
            let mut option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
            if option == (-1) {
                return Ok(());
            }
            if player.get_cert_opt_out(cx)? {
                option += 1;
            }
            match option {
                0 => {
                    // Cert things
                    if items_certed.is_none() {
                        rune_script::npcsay(cx, &["Sorry, I can't help you with that right now"]).await?;
                        return Ok(());
                    }
                    self.cert(cx, player, npc, items_certed.clone()).await?;
                }
                1 => {
                    // Uncert things
                    if items_certed.is_none() {
                        rune_script::npcsay(cx, &["Sorry, I can't help you with that right now"]).await?;
                        return Ok(());
                    }
                    self.uncert(cx, player, npc, items_certed.clone()).await?;
                }
                2 => {
                    // What things do you cert
                    if npc.get_id(cx)? == NpcId::MORTIMER.id() {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I can certificate rune stone",
                                "stat restoration potions",
                                "cure poison potions",
                                "and poison antidotes",
                            ],
                        )
                        .await?;
                    } else if npc.get_id(cx)? == NpcId::RANDOLPH.id() {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I specialize in certificating rare seafood",
                                "Specifically giant carp",
                                "lava eels",
                                "manta rays",
                                "and sea turtles",
                            ],
                        )
                        .await?;
                    }
                }
                3 => {
                    // Who are you?
                    rune_script::npcsay(
                        cx,
                        &[
                            "Why, my brother and I used to be the wealthiest men in the city!",
                            "We practically owned the auction house",
                            "Until we were double crossed by that scoundrel Valentine",
                            "But mark my words, we'll be back!",
                            "You've not yet heard the last of Randolph and Mortimer!",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(cx, Some(self.custom_certers.get()), npc.get_id(cx)?)?);
    }
}
