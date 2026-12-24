// Translated from fastrsc/content/plugins/authentic/quests/members/touristtrap/Tourist_Trap_Mechanism.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::touristtrap::tourist_trap::TouristTrap;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::struct_::unequip_request::RequestType;
use fastrsc_content_api::api::model::struct_::unequip_request::UnequipRequest;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::remove_obj_trigger::RemoveObjTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Tourist_Trap_Mechanism` that are no constants, one set per world.
pub struct Tourist_Trap_MechanismStatics {
    pub proto_dart_smith_rates: Field<Option<Arr<f64>>>,
    pub proto_dart_fletch_rates: Field<Option<Arr<f64>>>,
}
impl Statics for Tourist_Trap_MechanismStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_proto_dart_smith_rates: Option<Arr<f64>> = None;
        #[allow(unused_mut)]
        let mut st_proto_dart_fletch_rates: Option<Arr<f64>> = None;
        Ok(Tourist_Trap_MechanismStatics {
            proto_dart_smith_rates: Field::new(st_proto_dart_smith_rates),
            proto_dart_fletch_rates: Field::new(st_proto_dart_fletch_rates),
        })
    }
}
pub struct Tourist_Trap_Mechanism {
    me: Weak<Tourist_Trap_Mechanism>,
}
impl Tourist_Trap_Mechanism {
    pub const MINING_CAVE: i32 = 963;
    pub const MINING_CART: i32 = 976;
    pub const MINING_CAVE_BACK: i32 = 964;
    pub const TRACK: i32 = 974;
    pub const MINING_BARREL: i32 = 967;
    pub const LIFT_PLATFORM: i32 = 977;
    pub const LIFT_UP: i32 = 966;
    pub const MINING_CART_ABOVE: i32 = 1025;
    pub const DISTURBED_SAND1: i32 = 944;
    pub const DISTURBED_SAND2: i32 = 945;
    pub fn new(cx: &Cx) -> Result<Rc<Tourist_Trap_Mechanism>> {
        Ok(Rc::new_cyclic(|me| Tourist_Trap_Mechanism { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Tourist_Trap_Mechanism> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn is_pineapple_based(&self, cx: &Cx, item: Item) -> Result<bool> {
        return Ok((!item.get_noted(cx)?)
            && data_conversions::in_array(
                cx,
                Some(arr![
                    ItemId::TENTI_PINEAPPLE.id(),
                    ItemId::PINEAPPLE.id(),
                    ItemId::FRESH_PINEAPPLE.id(),
                    ItemId::PINEAPPLE_CHUNKS.id(),
                    ItemId::PINEAPPLE_RING.id(),
                ]),
                item.get_catalog_id(cx)?,
            )?);
    }
    pub async fn make_dart_tip(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        if obj.get_id(cx)? == 1006 {
            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TECHNICAL_PLANS.id(), Some(false))? {
                mes(cx, &["This anvil is experimental..."])?;
                delay(cx, 2).await?;
                mes(cx, &["You need detailed plans of the item you want to make in order to use it."])?;
                return Ok(());
            }
            mes(cx, &["Do you want to follow the technical plans ?"])?;
            let menu: i32 = multi_player_strs(cx, player, &["Yes. I'd like to try.", "No, not just yet."]).await?;
            if menu == 0 {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HAMMER.id(), Some(false))? {
                    player.message(cx, Some("You need a hammer to work anything on the anvil."))?;
                    return Ok(());
                }
                if get_current_level(cx, Some(player), skill::smithing(cx)?.id(cx)?)? < 20 {
                    player.message(cx, Some("You need level 20 in smithing before you can attempt this."))?;
                    return Ok(());
                }
                mes(cx, &["You begin experimenting in forging the weapon..."])?;
                delay(cx, 2).await?;
                // The anvil never checks for a bronze bar, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BRONZE_BAR.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["You follow the plans carefully."])?;
                delay(cx, 2).await?;
                mes(cx, &["And after a long time of careful work."])?;
                delay(cx, 2).await?;
                if Tourist_Trap_Mechanism::proto_dart_smith_successful(
                    cx,
                    player.get_skills(cx)?.get_level(cx, skill::smithing(cx)?.id(cx)?)?,
                )? {
                    mes(cx, &["You finally manage to forge a sharp, pointed..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["... dart tip..."])?;
                    delay(cx, 2).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::PROTOTYPE_DART_TIP.id(),
                        Some(false),
                    )? {
                        give(cx, Some(player), ItemId::PROTOTYPE_DART_TIP.id(), 1)?;
                    }
                    mes(cx, &["You study the technical plans even more..."])?;
                    mes(cx, &["You need to attach feathers to the tip to complete the weapon."])?;
                } else {
                    mes(cx, &["You waste the bronze bar through an unlucky accident."])?;
                }
            } else if menu == 1 {
                player.message(cx, Some("You decide not follow the technical plans."))?;
            }
        }
        Ok(())
    }
    pub async fn attach_feathers_to_prototype(&self, cx: &Cx, player: Player, i: Item, i2: Item) -> Result<()> {
        if compare_items_ids(cx, i, i2, ItemId::FEATHER.id(), ItemId::PROTOTYPE_DART_TIP.id())? {
            if !ifheld(cx, player, ItemId::FEATHER.id(), 10)? {
                player.message(cx, Some("You need at least ten feathers to make this item."))?;
                return Ok(());
            }
            if get_current_level(cx, Some(player), skill::fletching(cx)?.id(cx)?)? < 10 {
                player.message(cx, Some("You need a fletching level of at least 10 to complete this."))?;
                return Ok(());
            }
            mes(cx, &["You try to attach feathers to the bronze dart tip."])?;
            delay(cx, 2).await?;
            mes(cx, &["Following the plans is tricky, but you persevere."])?;
            delay(cx, 2).await?;
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::FEATHER.id(), 10)?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            if Tourist_Trap_Mechanism::proto_dart_fletch_successful(
                cx,
                player.get_skills(cx)?.get_level(cx, skill::fletching(cx)?.id(cx)?)?,
            )? {
                mes(cx, &["You succesfully attach the feathers to the dart tip."])?;
                delay(cx, 2).await?;
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PROTOTYPE_DART_TIP.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::PROTOTYPE_THROWING_DART.id())?))?;
                //kosher: dependent on fletching level!
                player.inc_exp(
                    cx,
                    skill::fletching(cx)?.id(cx)?,
                    get_max_level(cx, Some(player), skill::fletching(cx)?.id(cx)?)? * 50,
                    true,
                )?;
            } else {
                mes(cx, &["An unlucky accident causes you to waste the feathers."])?;
                delay(cx, 2).await?;
                mes(cx, &["But you feel that you're close to making this item though."])?;
            }
        }
        Ok(())
    }
    // TODO: this is entirely made up as far as I know. 60% successful cart.
    pub fn get_into_cart_successful(&self, cx: &Cx, player: Player) -> Result<bool> {
        let random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 5)?;
        if (random == 4) || (random == 3) {
            return Ok(false);
        } else {
            return Ok(true);
        }
    }
    // See https://oldschool.runescape.wiki/w/Prototype_dart
    pub fn proto_dart_smith_successful(cx: &Cx, smithing_level: i32) -> Result<bool> {
        if cx.statics::<Tourist_Trap_MechanismStatics>()?.proto_dart_smith_rates.get().is_none() {
            Tourist_Trap_Mechanism::define_success_rates(cx)?;
        }
        let success_rate: f64 =
            nn(&cx.statics::<Tourist_Trap_MechanismStatics>()?.proto_dart_smith_rates.get())?.get(smithing_level)?;
        let roll: f64 = data_conversions::random_double(cx)?;
        return Ok(success_rate > roll);
    }
    // See https://oldschool.runescape.wiki/w/Prototype_dart_tip
    pub fn proto_dart_fletch_successful(cx: &Cx, fletching_level: i32) -> Result<bool> {
        if cx.statics::<Tourist_Trap_MechanismStatics>()?.proto_dart_fletch_rates.get().is_none() {
            Tourist_Trap_Mechanism::define_success_rates(cx)?;
        }
        let success_rate: f64 =
            nn(&cx.statics::<Tourist_Trap_MechanismStatics>()?.proto_dart_fletch_rates.get())?.get(fletching_level)?;
        let roll: f64 = data_conversions::random_double(cx)?;
        return Ok(success_rate > roll);
    }
    /// Each table is filled before it is published: servers sharing these classes in one JVM would
    /// otherwise read a table another server has published and not yet filled, all zeros.
    pub fn define_success_rates(cx: &Cx) -> Result<()> {
        let max_level_to_calc_for: i32 = 138;
        let smith_rates: Arr<f64> = Arr::filled(max_level_to_calc_for, 0.0)?;
        for level in 0..max_level_to_calc_for {
            if level >= 20 {
                smith_rates.set(level, formulae::interp(cx, 61.0, 245.0, level)?)?;
            }
        }
        let fletch_rates: Arr<f64> = Arr::filled(max_level_to_calc_for, 0.0)?;
        for level in 0..max_level_to_calc_for {
            if level >= 10 {
                fletch_rates.set(level, formulae::interp(cx, 61.0, 254.0, level)?)?;
            }
        }
        cx.statics::<Tourist_Trap_MechanismStatics>()?.proto_dart_smith_rates.set(Some(smith_rates.clone()));
        cx.statics::<Tourist_Trap_MechanismStatics>()?.proto_dart_fletch_rates.set(Some(fletch_rates.clone()));
        Ok(())
    }
    pub async fn get_out_with_ana_in_cart(&self, cx: &Cx, player: Player, n: Option<Npc>, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            mes(cx, &["The cart driver seems to be festidiously cleaning his cart."])?;
            delay(cx, 3).await?;
            mes(cx, &["It doesn't look as if he wants to be disturbed."])?;
            delay(cx, 3).await?;
            let menu: i32 =
                multi_player_npc_bool_strs(cx, player, n, false, &["Hello.", "Nice cart.", "Pssst..."]).await?;
            //do not send over
            if menu == 0 {
                say(cx, Some(player), n, &["Hello"]).await?;
                npcsay(cx, Some(player), n, &["Can't you see I'm busy?", "Now get out of here!"]).await?;
                let get_go: i32 = multi(cx, player, n, &["Oh, ok, sorry.", "Nice cart.", "Pssst..."]).await?;
                if get_go == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::OKSORRY)).await?;
                } else if get_go == 1 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::NICECART)).await?;
                } else if get_go == 2 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST)).await?;
                }
            } else if menu == 1 {
                say(cx, Some(player), n, &["Nice cart."]).await?;
                Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::NICECART)).await?;
            } else if menu == 2 {
                say(cx, Some(player), n, &["Pssst..."]).await?;
                Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST)).await?;
            }
        }
        match c_id {
            CartDriver::PSSST => {
                mes(cx, &["The cart driver completely ignores you."])?;
                delay(cx, 3).await?;
                let pst: i32 = multi(cx, player, n, &["Psssst...", "Psssssst...", "Pssssssssttt!!!"]).await?;
                if pst == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST2)).await?;
                } else if pst == 1 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST3)).await?;
                } else if pst == 2 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSSTFINAL)).await?;
                }
            }
            CartDriver::PSSST2 => {
                mes(cx, &["The driver completely ignores you."])?;
                delay(cx, 3).await?;
                let m: i32 = multi(cx, player, n, &["Psssssst...", "Pssst...", "Pssssssssttt!!!"]).await?;
                if m == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST3)).await?;
                } else if m == 1 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST)).await?;
                } else if m == 2 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSSTFINAL)).await?;
                }
            }
            CartDriver::PSSST3 => {
                mes(cx, &["The driver completely ignores you."])?;
                delay(cx, 3).await?;
                let me: i32 = multi(cx, player, n, &["Psssst...", "Pssst...", "Pssssssssttt!!!"]).await?;
                if me == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST2)).await?;
                } else if me == 1 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSST)).await?;
                } else if me == 2 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::PSSSTFINAL)).await?;
                }
            }
            CartDriver::PSSSTFINAL => {
                mes(cx, &["The cart driver turns around quickly to face you."])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), n, &["What!", "Can't you see I'm busy?"]).await?;
                let shh: i32 = multi(cx, player, n, &["Oh, ok, sorry.", "Shhshhh!"]).await?;
                if shh == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::OKSORRY)).await?;
                } else if shh == 1 {
                    npcsay(cx, Some(player), n, &["Shush yourself!"]).await?;
                    player.message(cx, Some("The cart driver goes back to his work."))?;
                }
            }
            CartDriver::OKSORRY => {
                npcsay(cx, Some(player), n, &["Look just leave me alone!"]).await?;
                player.message(cx, Some("The cart driver goes back to his work."))?;
            }
            CartDriver::NICECART => {
                mes(cx, &["The cart driver looks around at you and tries to weigh you up."])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), n, &["Hmmm."]).await?;
                mes(cx, &["He tuts to himself and starts checking the wheels."])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), n, &["Tut !"]).await?;
                let tut: i32 = multi(
                    cx,
                    player,
                    n,
                    &[
                        "I wonder if you could help me?",
                        "One wagon wheel says to the other,'I'll see you around'.",
                        "Can I help you at all?",
                    ],
                )
                .await?;
                if tut == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::WONDERIF)).await?;
                } else if tut == 1 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::WAGON)).await?;
                } else if tut == 2 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::HELPYOU)).await?;
                }
            }
            CartDriver::WAGON => {
                mes(cx, &["The cart driver smirks a little."])?;
                delay(cx, 3).await?;
                mes(cx, &["He starts checking the steering on the cart."])?;
                delay(cx, 3).await?;
                let menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    n,
                    false,
                    &["'One good turn deserves another'", "Can you get me the heck out of here please?"],
                )
                .await?;
                //do not send over
                if menu == 0 {
                    say(cx, Some(player), n, &["'One good turn deserves another."]).await?;
                    mes(cx, &["The cart driver smiles a bit and then turns to you."])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), n, &["Are you trying to get me fired?"]).await?;
                    let menu2: i32 = multi(cx, player, n, &["No", "Yes", "Fired...no, shot perhaps!"]).await?;
                    if menu2 == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "It certainly sounds like it, now leave me alone.",
                                "If you bug me again, I'm gonna call the guards.",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The cart driver goes back to his work."))?;
                    } else if menu2 == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "And why would you want to do a crazy thing like that for?",
                                "I ought to teach you a lesson!",
                            ],
                        )
                        .await?;
                        self.driver_call_guards(cx, player, n).await?;
                    } else if menu2 == 2 {
                        npcsay(cx, Some(player), n, &["Ha ha ha! You're funny!"]).await?;
                        mes(cx, &["The cart driver checks that the guards aren't watching him."])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), n, &["What're you in fer?"]).await?;
                        let menu3: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Oh, I'm not supposed to be here at all actually.",
                                "I'm in for murder, so you'd better get me out of here!",
                                "In for a penny in for a pound.",
                            ],
                        )
                        .await?;
                        if menu3 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Hmmm, interesting...let me guess.",
                                    "You're completely innocent...",
                                    "like all the other inmates in here.",
                                    "Ha ha ha!",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The Cart driver goes back to his work."))?;
                        } else if menu3 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["Hmm, well, I wonder what the guards are gonna say about that!"],
                            )
                            .await?;
                            self.driver_call_guards(cx, player, n).await?;
                        } else if menu3 == 2 {
                            mes(cx, &["The cart driver laughs at your pun..."])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), n, &["Ha ha ha, oh Stoppit!"]).await?;
                            mes(cx, &["The cart driver seems much happier now."])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), n, &["What can I do for you anyway?"]).await?;
                            let menu4: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                n,
                                false,
                                &[
                                    "Can you smuggle me out on your cart?",
                                    "Can you smuggle my friend Ana out on your cart?",
                                    "Well, you see, it's like this...",
                                ],
                            )
                            .await?;
                            //do not send over
                            if menu4 == 0 {
                                say(cx, Some(player), n, &["Can you smuggle me out on your cart?"]).await?;
                                mes(cx, &["The cart driver points at a nearby guard."])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &["Ask that man over there if it's OK and I'll consider it!", "Ha ha ha!"],
                                )
                                .await?;
                                player
                                    .message(cx, Some("The cart driver goes back to his work, laughing to himself."))?;
                            } else if menu4 == 1 {
                                say(cx, Some(player), n, &["Can you smuggle my friend out on your cart?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "As long as your friend is a barrel full of rocks.",
                                        "I don't think it would be a problem at all!",
                                        "Ha ha ha!",
                                    ],
                                )
                                .await?;
                                player
                                    .message(cx, Some("The cart driver goes back to his work, laughing to himself."))?;
                            } else if menu4 == 2 {
                                say(cx, Some(player), n, &["Well, you see, it's like this..."]).await?;
                                npcsay(cx, Some(player), n, &["yeah!"]).await?;
                                let menu5: i32 = multi(
                                    cx,
                                    player,
                                    n,
                                    &[
                                        "Prison riot in ten minutes, get your cart out of here!",
                                        "There's ten gold in it for you if you leave now - no questions asked.",
                                    ],
                                )
                                .await?;
                                if menu5 == 0 {
                                    player.message(cx, Some("The cart driver seems visibly shaken..."))?;
                                    npcsay(cx, Some(player), n, &["Oh, right..yes...yess, Ok..."]).await?;
                                    mes(cx, &["The cart driver quickly starts preparing the cart."])?;
                                    delay(cx, 3).await?;
                                    let menu6: i32 = multi(
                                        cx,
                                        player,
                                        n,
                                        &["Good luck!", "You can't leave me here, I'll get killed!"],
                                    )
                                    .await?;
                                    if menu6 == 0 {
                                        npcsay(cx, Some(player), n, &["Yeah, you too!"]).await?;
                                        mes(cx, &["The cart sets off at a hectic pace."])?;
                                        delay(cx, 3).await?;
                                        mes(cx, &["The guards at the gate get suspiscious and search the cart."])?;
                                        delay(cx, 3).await?;
                                        mes(cx, &["They find Ana in the Barrel and take her back into the mine."])?;
                                        delay(cx, 3).await?;
                                        if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                                            player.get_cache(cx)?.remove(cx, Some("ana_in_cart"))?;
                                        }
                                    } else if menu6 == 1 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            n,
                                            &["Oh, right...ok, you'd better jump in the cart then!", "Quickly!"],
                                        )
                                        .await?;
                                        if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                                            player.get_cache(cx)?.remove(cx, Some("ana_in_cart"))?;
                                            player.get_cache(cx)?.store(cx, Some("rescue"), true)?;
                                        }
                                    }
                                } else if menu5 == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        n,
                                        &[
                                            "If you're going to bribe me, at least make it worth my while.",
                                            "Now, let's say 100 Gold pieces should we?",
                                            "Ha ha ha!",
                                        ],
                                    )
                                    .await?;
                                    let menu6: i32 = multi_player_npc_bool_strs(
                                        cx,
                                        player,
                                        n,
                                        false,
                                        &["A hundred it is!", "Forget it!"],
                                    )
                                    .await?;
                                    //do not send over
                                    if menu6 == 0 {
                                        say(cx, Some(player), n, &["A hundred it is."]).await?;
                                        npcsay(cx, Some(player), n, &["Great!"]).await?;
                                        if ifheld(cx, player, ItemId::COINS.id(), 100)? {
                                            npcsay(cx, Some(player), n, &["Ok, get in the back of the cart then!"])
                                                .await?;
                                            // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                                            if player
                                                .get_carried_items(cx)?
                                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 100)?))?
                                                == ((-1) as i64)
                                            {
                                                return Ok(());
                                            }
                                            if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                                                player.get_cache(cx)?.remove(cx, Some("ana_in_cart"))?;
                                                player.get_cache(cx)?.store(cx, Some("rescue"), true)?;
                                            }
                                        } else {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &["You little cheat, trying to trick me!", "I'll show you!"],
                                            )
                                            .await?;
                                            self.driver_call_guards(cx, player, n).await?;
                                        }
                                    } else if menu6 == 1 {
                                        say(cx, Some(player), n, &["Forget it!"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            n,
                                            &["Ok, fair enough!", "But don't bother me anymore."],
                                        )
                                        .await?;
                                        player.message(cx, Some("The cart driver goes back to work."))?;
                                    }
                                }
                            }
                        }
                    }
                } else if menu == 1 {
                    say(cx, Some(player), n, &["Can you get me the heck out of here please?"]).await?;
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::HECKOUT)).await?;
                }
            }
            CartDriver::HELPYOU => {
                npcsay(cx, Some(player), n, &["I'm quite capable thanks...", "Now get lost before I call the guards."])
                    .await?;
                let help: i32 = multi(
                    cx,
                    player,
                    n,
                    &["Can you get me the heck out of here please?", "I could help, I know a lot about carts."],
                )
                .await?;
                if help == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::HECKOUT)).await?;
                } else if help == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Are you saying I don't know anything about carts?", "Why you cheeky little...."],
                    )
                    .await?;
                    mes(cx, &["The cart driver seems mortally offended..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["his temper explodes as he shouts the guards."])?;
                    delay(cx, 3).await?;
                    self.driver_call_guards(cx, player, n).await?;
                }
            }
            CartDriver::WONDERIF => {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &["Sorry friend, I'm busy, go bug the guards,", "I'm sure they'll give ya the time of day."],
                )
                .await?;
                mes(cx, &["The cart driver chuckles to himself."])?;
                delay(cx, 3).await?;
                let ok: i32 =
                    multi(cx, player, n, &["Can I help you at all?", "Can you get me the heck out of here please?"])
                        .await?;
                if ok == 0 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::HELPYOU)).await?;
                } else if ok == 1 {
                    Box::pin(self.get_out_with_ana_in_cart(cx, player, n, CartDriver::HECKOUT)).await?;
                }
            }
            CartDriver::HECKOUT => {
                npcsay(cx, Some(player), n, &["No way, and if you bug me again, I'm gonna call the guards."]).await?;
                mes(cx, &["The cart driver goes back to his work."])?;
                delay(cx, 3).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn driver_call_guards(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let succeed: i32 = data_conversions::random(cx, 0, 1)?;
        npcsay(cx, Some(player), n, &["Guards! Guards!"]).await?;
        if succeed == 0 {
            mes(cx, &["Some guards notice you and come over."])?;
            let mut mercenary: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 15)?;
            // a deliberate deviation (design §2, U187)
            // The one near comes, as on Jagex's, and one is added when none is; then Jagex's pacing: "Oi" in the notice's
            // tick, the attack two ticks on, the search one after.
            if mercenary.is_none() {
                mercenary = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::MERCENARY.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    60000,
                )?;
                delay(cx, 2).await?;
            }
            if !player.in_combat(cx)? {
                NpcInteraction::set_interactions(cx, mercenary, Some(player), NpcInteraction::NPC_TALK_TO)?;
            }
            nn(&mercenary)?.get_update_flags(cx)?.set_chat_message(
                cx,
                Some(ChatMessage::new(
                    cx,
                    mercenary.map(Into::into),
                    "Oi, what are you two doing?",
                    Some(player.into()),
                )?),
            )?;
            delay(cx, 2).await?;
            nn(&mercenary)?.start_combat(cx, Some(player.into()))?;
            delay(cx, 1).await?;
            // a deliberate deviation (design §2, U188)
            // Jagex's searched a player holding a key and took them, and paced the scene from the search: the next line two
            // ticks on, the beating three after it, the cell's line five after that.
            TouristTrap::guards_search(cx, player).await?;
            mes(cx, &["More guards rush to catch you."])?;
            delay(cx, 3).await?;
            mes(cx, &["You are roughed up a bit by the guards as you're manhandlded to a cell."])?;
            delay(cx, 5).await?;
            npcsay(cx, Some(player), mercenary, &["Into the cell you go! I hope this teaches you a lesson."]).await?;
            player.teleport(cx, 89, 801)?;
        } else {
            mes(cx, &["You quickly slope away and hide from the guards."])?;
            delay(cx, 3).await?;
        }
        Ok(())
    }
    pub async fn repeat_lift_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>, c_id: i32) -> Result<()> {
        match c_id {
            RepeatLift::THING => {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "It is quite clearly a lift.",
                        "Any fool can see that it's used to transport rock to the surface.",
                    ],
                )
                .await?;
                let opt: i32 = multi(cx, player, n, &["Can I use this?", "Ok, thanks."]).await?;
                if opt == 0 {
                    Box::pin(self.repeat_lift_dialogue(cx, player, n, RepeatLift::USETHIS)).await?;
                }
            }
            RepeatLift::USETHIS => {
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Of course not, you'd be doing me out of a job.",
                        "Anyway, you haven't got any barrels that need to go to the surface.",
                        "Now, move along and get some work done before you get a good beating.",
                    ],
                )
                .await?;
                let options: i32 =
                    multi_player_npc_bool_strs(cx, player, n, false, &["What is this thing?,", "Ok, thanks."]).await?;
                //do not send over
                if options == 0 {
                    say(cx, Some(player), n, &["What is this thing?"]).await?;
                    Box::pin(self.repeat_lift_dialogue(cx, player, n, RepeatLift::THING)).await?;
                } else if options == 1 {
                    say(cx, Some(player), n, &["Ok, thanks."]).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn fail_cave_ana_in_barrel(&self, cx: &Cx, player: Player, mut n: Option<Npc>) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
            n = addnpc(cx, player.get_world(cx)?, NpcId::MERCENARY.id(), player.get_x(cx)?, player.get_y(cx)?, 60000)?;
            delay_none(cx).await?;
            npcsay(cx, Some(player), n, &["Hey, where d'ya think you're going with that Barrel?"]).await?;
            player.message(cx, Some("A guard comes over and takes the barrel off you."))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
            npcsay(
                cx,
                Some(player),
                n,
                &["'Cor! This barrel is really heavy!", "Have you been mining lead?", "Har, har har!"],
            )
            .await?;
            mes(cx, &["@gre@Ana: How rude! Why I ought to teach you a lesson."])?;
            delay(cx, 3).await?;
            npcsay(cx, Some(player), n, &["What was that!"]).await?;
            player.message(cx, Some("The guards kick the barrel open.!"))?;
            let ana: Option<Npc> =
                addnpc(cx, player.get_world(cx)?, NpcId::ANA.id(), player.get_x(cx)?, player.get_y(cx)?, 30000)?;
            delay_none(cx).await?;
            npcsay(cx, Some(player), ana, &["How dare you say that I'm as heavy as lead?"]).await?;
            player.message(cx, Some("The guards drag Ana of and then throw you into a cell."))?;
            if ana.is_some() {
                nn(&ana)?.remove(cx)?;
            }
            mes(cx, &["@yel@Guards: Into the cell you go!"])?;
            delay(cx, 3).await?;
            mes(cx, &["@yel@I hope this teaches you a lesson."])?;
            delay(cx, 3).await?;
            if n.is_some() {
                nn(&n)?.remove(cx)?;
            }
            player.teleport(cx, 75, 3626)?;
        }
        Ok(())
    }
    pub async fn ana_to_lift(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        player.message(cx, Some("The guard notices the barrel (with Ana in it) that you're carrying."))?;
        npcsay(cx, Some(player), n, &["Hey, that Barrel looks heavy, do you need a hand?"]).await?;
        let menu: i32 = multi(cx, player, n, &["Yes please.", "No thanks, I can manage."]).await?;
        if menu == 0 {
            player.message(cx, Some("The guard comes over and helps you. He takes one end of the barrel."))?;
            npcsay(cx, Some(player), n, &["Blimey! This is heavy!"]).await?;
            mes(cx, &["@gre@Ana in a barrel: Why you cheeky....!"])?;
            delay(cx, 3).await?;
            mes(cx, &["The guard looks around suprised at Ana's outburst."])?;
            delay(cx, 3).await?;
            npcsay(cx, Some(player), n, &["What was that?"]).await?;
            say(cx, Some(player), n, &["Oh, it was nothing."]).await?;
            npcsay(cx, Some(player), n, &["I could have sworn I heard something!"]).await?;
            player.message(cx, Some("@gre@Ana in a barrel: Yes you did you ignaramus."))?;
            npcsay(cx, Some(player), n, &["What was that you said?"]).await?;
            let opt: i32 = multi(cx, player, n, &["I said you were very gregarious!", "Oh, nothing."]).await?;
            if opt == 0 {
                mes(cx, &["@gre@Ana in a barrel: You creep!"])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), n, &["Oh, right, how very nice of you to say so."]).await?;
                player.message(cx, Some("The guard seems flattered."))?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &["Anyway, let's get this barrel up to the surface, plenty more work to you to do!"],
                )
                .await?;
                player.message(cx, Some("The guard places the barrel carefully on the lift platform."))?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Oh, there's no one operating the lift up top, hope this barrel isn't urgent?",
                        "You'd better get back to work!",
                    ],
                )
                .await?;
                // Ana in the barrel may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("ana_lift"))? {
                    player.get_cache(cx)?.store(cx, Some("ana_lift"), true)?;
                }
            // use cache again maybe?
            } else if opt == 1 {
                npcsay(cx, Some(player), n, &["I heard you say something, now spit it out!"]).await?;
            }
        } else if menu == 1 {
            npcsay(cx, Some(player), n, &["Ok, fair enough, I was only offering."]).await?;
        }
        Ok(())
    }
    pub fn outside_camp(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(((player.get_y(cx)? < 795)
            || ((player.get_x(cx)? >= 92) && ((player.get_y(cx)? >= 795) && (player.get_y(cx)? <= 814))))
            || ((player.get_x(cx)? <= 78) && ((player.get_y(cx)? >= 795) && (player.get_y(cx)? <= 814))));
    }
}
impl DropObjTrigger for Tourist_Trap_Mechanism {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id());
    }
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id() {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == (-1) {
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
                    return Ok(());
                }
                player.message(cx, Some("Are you sure you want to drop this?"))?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'm sure.", "Erm, no I've had second thoughts."]).await?;
                if menu == 0 {
                    if self.outside_camp(cx, player)? {
                        mes(cx, &["@gre@Ana: You can't drop me here!"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@Ana: I'll die in the desert on my own!"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@Ana: Take me back to the Shantay pass."])?;
                        delay(cx, 3).await?;
                        return Ok(());
                    }
                    let mut diff_x: i32 = 0;
                    //inside mining prison cell
                    if ((player.get_x(cx)? >= 72) && (player.get_x(cx)? <= 77))
                        && ((player.get_y(cx)? >= 3613) && (player.get_y(cx)? <= 3631))
                    {
                        //mercenary does not get placed in jail if player is there
                        diff_x = -8;
                    }
                    mes(cx, &["You drop the barrel to the floor and Ana gets out."])?;
                    delay(cx, 3).await?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
                    let ana: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::ANA.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        20000,
                    )?;
                    delay_none(cx).await?;
                    npcsay(cx, Some(player), ana, &["How dare you put me in that barrel you barbarian!"]).await?;
                    mes(cx, &["Ana's outburst attracts the guards, they come running over."])?;
                    delay(cx, 3).await?;
                    let mut guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 15)?;
                    if guard.is_none() || nn(&guard)?.in_combat(cx)? {
                        guard = addnpc(
                            cx,
                            player.get_world(cx)?,
                            NpcId::MERCENARY.id(),
                            player.get_x(cx)? + diff_x,
                            player.get_y(cx)?,
                            30000,
                        )?;
                    }
                    delay_none(cx).await?;
                    npcsay(cx, Some(player), guard, &["Hey! What's going on here then?"]).await?;
                    if diff_x == 0 {
                        nn(&guard)?.start_combat(cx, Some(player.into()))?;
                    }
                    mes(cx, &["The guards drag Ana away and then throw you into a cell."])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 75, 3626)?;
                } else if menu == 1 {
                    mes(cx, &["You think twice about dropping the barrel to the floor."])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for Tourist_Trap_Mechanism {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(Tourist_Trap_Mechanism::DISTURBED_SAND1),
                Obj::from(Tourist_Trap_Mechanism::DISTURBED_SAND2),
                Obj::from(1006),
                Obj::from(Tourist_Trap_Mechanism::MINING_CAVE),
                Obj::from(Tourist_Trap_Mechanism::MINING_CAVE_BACK),
                Obj::from(Tourist_Trap_Mechanism::MINING_CART),
                Obj::from(Tourist_Trap_Mechanism::MINING_BARREL),
                Obj::from(Tourist_Trap_Mechanism::TRACK),
                Obj::from(Tourist_Trap_Mechanism::LIFT_PLATFORM),
                Obj::from(Tourist_Trap_Mechanism::LIFT_UP),
                Obj::from(Tourist_Trap_Mechanism::MINING_CART_ABOVE),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            //closest to irena
            if obj.get_id(cx)? == Tourist_Trap_Mechanism::DISTURBED_SAND1 {
                if command == "look" {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? <= 0 {
                        mes(cx, &["You see some footsteps in the sand."])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["This looks like some disturbed sand."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["footsteps seem to be heading of towards the south west."])?;
                        delay(cx, 3).await?;
                    }
                } else if command == "search" {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? <= 0 {
                        mes(cx, &["You just see some footsteps in the sand."])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["You search the footsteps more closely."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You can see that there are five sets of footprints."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["One set of footprints seems lighter than the others."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The four other footsteps were made by heavier people with boots."])?;
                        delay(cx, 3).await?;
                    }
                }
            } else {
                //closest to camp
                if obj.get_id(cx)? == Tourist_Trap_Mechanism::DISTURBED_SAND2 {
                    if command == "look" {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? <= 0 {
                            mes(cx, &["You just see some footsteps in the sand."])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["You find footsteps heading south."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["And this time evidence of a struggle..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The footsteps head off due south."])?;
                            delay(cx, 3).await?;
                        }
                    } else if command == "search" {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? <= 0 {
                            mes(cx, &["You just see some footsteps in the sand!"])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["You search the area thoroughly..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You notice something colourful in the sand."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You dig around and find a piece of red silk scarf."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["It looks as if Ana has been this way!"])?;
                            delay(cx, 3).await?;
                        }
                    }
                } else if obj.get_id(cx)? == 1006 {
                    self.make_dart_tip(cx, player, obj).await?;
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CAVE_BACK {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                        self.fail_cave_ana_in_barrel(cx, player, None).await?;
                        return Ok(());
                    }
                    mes(cx, &["You walk into the dark of the cavern..."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("And emerge in a different part of this huge underground complex."))?;
                    player.teleport(cx, 84, 3640)?;
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CAVE {
                    let n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY_ESCAPEGATES.id(), 10)?;
                    if ((!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?)
                        || (!player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::SLAVES_ROBE_TOP.id())?))
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)?
                            != (-1))
                    {
                        player.message(cx, Some("This guard looks as if he's been down here a while."))?;
                        npcsay(cx, Some(player), n, &["Hey, you're no slave!"]).await?;
                        npcsay(cx, Some(player), n, &["What are you doing down here?"]).await?;
                        nn(&n)?.set_chasing(cx, Some(player))?;
                        mes(cx, &["More guards rush to catch you."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You are roughed up a bit by the guards as you're manhandlded to a cell."])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), n, &["Into the cell you go! I hope this teaches you a lesson."])
                            .await?;
                        player.teleport(cx, 89, 801)?;
                        return Ok(());
                    }
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? >= 9)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)?
                            == (-1))
                    {
                        mes(cx, &["You walk into the dark of the cavern..."])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("And emerge in a different part of this huge underground complex."))?;
                        player.teleport(cx, 76, 3640)?;
                        return Ok(());
                    }
                    player.message(cx, Some("Two guards block your way further into the caves"))?;
                    if n.is_some() {
                        npcsay(cx, Some(player), n, &["Hey you, move away from there!"]).await?;
                    }
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CART {
                    if command == "look" {
                        if (obj.get_x(cx)? == 62) && (obj.get_y(cx)? == 3639) {
                            player.message(cx, Some("This cart is being unloaded into this section of the mine."))?;
                            player.message(cx, Some("Before being sent back for another load."))?;
                        } else {
                            player.message(cx, Some("This mine cart is being loaded up with new rocks and stone."))?;
                            player
                                .message(cx, Some("It gets sent to a different section of the mine for unloading."))?;
                        }
                    } else if command == "search" {
                        player.message(cx, Some("You search the mine cart."))?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ANA_IN_A_BARREL.id(),
                            Some(false),
                        )? {
                            player.message(cx, Some("There isn't enough space for both you and Ana in the cart."))?;
                            return Ok(());
                        }
                        player
                            .message(cx, Some("There may be just enough space to squeeze yourself into the cart."))?;
                        player.message(cx, Some("Would you like to try?"))?;
                        let menu: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Yes, of course.", "No Thanks, it looks pretty dangerous."],
                        )
                        .await?;
                        if menu == 0 {
                            if self.get_into_cart_successful(cx, player)? {
                                player.message(cx, Some("You succeed!"))?;
                                if (obj.get_x(cx)? == 56) && (obj.get_y(cx)? == 3631) {
                                    player.teleport(cx, 62, 3640)?;
                                } else if (obj.get_x(cx)? == 62) && (obj.get_y(cx)? == 3639) {
                                    player.teleport(cx, 55, 3632)?;
                                }
                            } else {
                                player.message(
                                    cx,
                                    Some(
                                        "You fail to fit yourself into the cart in time before it starts it's journey.",
                                    ),
                                )?;
                                player.message(cx, Some("You fall and hurt yourself."))?;
                                player.damage(cx, 2)?;
                            }
                        } else if menu == 1 {
                            player.message(cx, Some("You decide not to get into the dangerous looking mine cart."))?;
                        }
                    }
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::TRACK {
                    player.message(cx, Some("You see that this track is too dangerous to cross."))?;
                    player.message(cx, Some("High speed carts are crossing the track most of the time."))?;
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_BARREL {
                    if player.get_cache(cx)?.has_key(cx, Some("ana_is_up"))? {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MINING_BARREL.id(), Some(false))? {
                            player.message(cx, Some("You can only manage one of these at a time."))?;
                            return Ok(());
                        }
                        mes(cx, &["You find the barrel with ana in it."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["@gre@Ana: Let me out of here, I feel sick!"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::ANA_IN_A_BARREL.id(), 1)?;
                        player.get_cache(cx)?.remove(cx, Some("ana_is_up"))?;
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("ana_cart"))? {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MINING_BARREL.id(), Some(false))? {
                            player.message(cx, Some("You can only manage one of these at a time."))?;
                            return Ok(());
                        }
                        player.message(cx, Some("You search the barrels and find the one with Ana in it."))?;
                        player.message(cx, Some("@gre@Ana: Let me out!"))?;
                        give(cx, Some(player), ItemId::ANA_IN_A_BARREL.id(), 1)?;
                        player.get_cache(cx)?.remove(cx, Some("ana_cart"))?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                        player.message(cx, Some("You cannot carry another barrel while you're carrying Ana."))?;
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("ana_lift"))? {
                        player.message(cx, Some("You search for Ana, but cannot find her."))?;
                    }
                    player.message(cx, Some("This barrel is quite big, but you may be able to carry one. "))?;
                    player.message(cx, Some("Would you like to take one?"))?;
                    let menu: i32 = multi_player_strs(cx, player, &["Yeah, cool!", "No thanks."]).await?;
                    if menu == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MINING_BARREL.id(), Some(false))? {
                            player.message(cx, Some("You can only manage one of these at a time."))?;
                        } else {
                            player.message(cx, Some("You take the barrel, it's not that heavy, just awkward."))?;
                            give(cx, Some(player), ItemId::MINING_BARREL.id(), 1)?;
                        }
                    } else if menu == 1 {
                        player.message(cx, Some("You decide not to take the barrel."))?;
                    }
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::LIFT_PLATFORM {
                    let n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY_LIFTPLATFORM.id(), 5)?;
                    if n.is_some() {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ANA_IN_A_BARREL.id(),
                            Some(false),
                        )? {
                            self.ana_to_lift(cx, player, n).await?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), n, &["Hey there, what do you want?"]).await?;
                        let menu: i32 = multi(cx, player, n, &["What is this thing?", "Can I use this?"]).await?;
                        if menu == 0 {
                            self.repeat_lift_dialogue(cx, player, n, RepeatLift::THING).await?;
                        } else if menu == 1 {
                            self.repeat_lift_dialogue(cx, player, n, RepeatLift::USETHIS).await?;
                        }
                    }
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::LIFT_UP {
                    player.message(cx, Some("You pull on the winch"))?;
                    if player.get_cache(cx)?.has_key(cx, Some("ana_lift"))? {
                        mes(cx, &["You see a barrel coming to the surface."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Before too long you haul it onto the side."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The barrel seems quite heavy and you hear a muffled sound coming from inside."])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("@gre@Ana: Get me OUT OF HERE!"))?;
                        player.get_cache(cx)?.remove(cx, Some("ana_lift"))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("ana_is_up"))? {
                            player.get_cache(cx)?.store(cx, Some("ana_is_up"), true)?;
                        }
                    } else {
                        player.message(
                            cx,
                            Some("You pull on the winch and a heavy barrel filled with stone comes to the surface."),
                        )?;
                    }
                } else if obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CART_ABOVE {
                    player.message(cx, Some("You search the mine cart."))?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                        mes(cx, &["There should be enough space for Ana (in the barrel) to go on here."])?;
                        delay(cx, 3).await?;
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                        mes(cx, &["You can see the barrel with Ana in it on the cart already."])?;
                        delay(cx, 3).await?;
                    }
                    mes(cx, &["There is space on the cart for you get on, would you like to try?"])?;
                    delay(cx, 3).await?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I'll get on.", "No, I've got other plans.", "Attract mine cart drivers attention."],
                    )
                    .await?;
                    if menu == 0 {
                        player.message(cx, Some("You decide to climb onto the cart."))?;
                        if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                            mes(cx, &["You hear Ana starting to bang on the barrel for her to be let out."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@gre@Ana: Get me out of here, I'm suffocating!"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@gre@Ana: It smells like dwarven underwear in here!"])?;
                            delay(cx, 3).await?;
                        }
                        player.teleport(cx, 86, 808)?;
                        if player.get_cache(cx)?.has_key(cx, Some("rescue"))? {
                            mes(cx, &["As soon as you get on the cart, it starts to move."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Before too long you are past the gates."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You jump off the cart taking Ana with you."])?;
                            delay(cx, 3).await?;
                            player.teleport(cx, 106, 806)?;
                            player.get_cache(cx)?.remove(cx, Some("rescue"))?;
                            give(cx, Some(player), ItemId::ANA_IN_A_BARREL.id(), 1)?;
                        }
                    } else if menu == 1 {
                        player.message(cx, Some("You decide not to get onto the cart."))?;
                    } else if menu == 2 {
                        let cart_driver: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::MINING_CART_DRIVER.id(), 10)?;
                        if cart_driver.is_some() {
                            npcsay(cx, Some(player), cart_driver, &["Ahem."]).await?;
                            if player.get_cache(cx)?.has_key(cx, Some("rescue"))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    cart_driver,
                                    &["Hurry up, get in the cart or I'll go without you!"],
                                )
                                .await?;
                                return Ok(());
                            }
                            if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                                self.get_out_with_ana_in_cart(cx, player, cart_driver, -1).await?;
                                return Ok(());
                            }
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ANA_IN_A_BARREL.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    cart_driver,
                                    &[
                                        "What're you doing carrying that big barrel around?",
                                        "Put it in the back of the cart like all the others!",
                                    ],
                                )
                                .await?;
                                return Ok(());
                            }
                            player.message(cx, Some("The cart driver is busy loading the cart up ..."))?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl RemoveObjTrigger for Tourist_Trap_Mechanism {
    fn block_remove_obj(&self, cx: &Cx, player: Player, inv_index: i32, request: UnequipRequest) -> Result<bool> {
        return Ok((((nn(&request.item(cx)?)?.get_catalog_id(cx)? == ItemId::SLAVES_ROBE_BOTTOM.id())
            || (nn(&request.item(cx)?)?.get_catalog_id(cx)? == ItemId::SLAVES_ROBE_TOP.id()))
            && (nn(&nn(&request.player(cx)?)?.get_location(cx)?)?.in_tourist_trap_cave(cx)?))
            && (nn(&request.player(cx)?)?
                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)?
                != (-1)));
    }
    fn on_remove_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        request: UnequipRequest,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let item: Option<Item> = request.item(cx)?;
            let request_player: Option<Player> = request.player(cx)?;
            if (((nn(&item)?.get_catalog_id(cx)? == ItemId::SLAVES_ROBE_BOTTOM.id())
                || (nn(&item)?.get_catalog_id(cx)? == ItemId::SLAVES_ROBE_TOP.id()))
                && (nn(&nn(&request_player)?.get_location(cx)?)?.in_tourist_trap_cave(cx)?))
                && (nn(&request_player)?
                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)?
                    != (-1))
            {
                if !nn(&request_player)?.get_carried_items(cx)?.get_equipment(cx)?.unequip_item_unequip_request(
                    cx,
                    UnequipRequest::new(cx, request_player, item, RequestType::CHECK_IF_EQUIPMENT_TAB, true)?,
                )? {
                    return Ok(());
                }
                let n: Option<Npc> = ifnearvisnpc(cx, request_player, NpcId::MERCENARY.id(), 5)?;
                if n.is_some() {
                    nn(&n)?.teleport(cx, nn(&request_player)?.get_x(cx)?, nn(&request_player)?.get_y(cx)?)?;
                    nn(&request_player)?.teleport(
                        cx,
                        nn(&request_player)?.get_x(cx)?,
                        nn(&request_player)?.get_y(cx)?,
                    )?;
                    delay_none(cx).await?;
                    npcsay(cx, request_player, n, &["Oi! What are you doing down here?", "You're no slave!"]).await?;
                    nn(&n)?.start_combat(cx, request_player.map(Into::into))?;
                } else {
                    nn(&request_player)?.teleport(
                        cx,
                        nn(&request_player)?.get_x(cx)?,
                        nn(&request_player)?.get_y(cx)?,
                    )?;
                    let new_npc: Option<Npc> = addnpc(
                        cx,
                        nn(&request_player)?.get_world(cx)?,
                        NpcId::MERCENARY.id(),
                        nn(&request_player)?.get_x(cx)?,
                        nn(&request_player)?.get_y(cx)?,
                        30000,
                    )?;
                    delay_none(cx).await?;
                    npcsay(cx, request_player, new_npc, &["Oi! What are you doing down here?", "You're no slave!"])
                        .await?;
                    nn(&new_npc)?.start_combat(cx, request_player.map(Into::into))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for Tourist_Trap_Mechanism {
    fn block_take_obj(&self, cx: &Cx, player: Player, item: GroundItem) -> Result<bool> {
        return Ok(item.get_id(cx)? == ItemId::ANA_IN_A_BARREL.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_id(cx)? == ItemId::ANA_IN_A_BARREL.id() {
                //non-kosher, unsure if item despawned when killed or gave dialogue on this condition
                player.message(cx, Some("@gre@Ana: Don't think for one minute ..."))?;
                player.message(cx, Some("@gre@Ana: You can just come back and pick me up"))?;
                player.message(cx, Some("Ana goes out running away"))?;
                player.get_world(cx)?.unregister_item(cx, Some(item))?;
                return Ok(());
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Tourist_Trap_Mechanism {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MINING_CART_DRIVER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MINING_CART_DRIVER.id() {
                if n.get_id(cx)? == NpcId::MINING_CART_DRIVER.id() {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == (-1) {
                        npcsay(cx, Some(player), Some(n), &["Don't trouble me, can't you see I'm busy?"]).await?;
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("rescue"))? {
                        npcsay(cx, Some(player), Some(n), &["Hurry up, get in the cart or I'll go without you!"])
                            .await?;
                        return Ok(());
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                        self.get_out_with_ana_in_cart(cx, player, Some(n), -1).await?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "What're you doing carrying that big barrel around?",
                                "Put it in the back of the cart like all the others!",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    player.message(cx, Some("The cart driver is busy loading the cart up ..."))?;
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for Tourist_Trap_Mechanism {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, ItemId::FEATHER.id(), ItemId::PROTOTYPE_DART_TIP.id())?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if compare_items_ids(cx, item1, item2, ItemId::FEATHER.id(), ItemId::PROTOTYPE_DART_TIP.id())? {
                self.attach_feathers_to_prototype(cx, player, item1, item2).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for Tourist_Trap_Mechanism {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((((obj.get_id(cx)? == 1006) && (item.get_catalog_id(cx)? == ItemId::BRONZE_BAR.id()))
            || ((obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CART)
                && (item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id())))
            || ((obj.get_id(cx)? == Tourist_Trap_Mechanism::LIFT_PLATFORM)
                && (item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id())))
            || ((obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CART_ABOVE)
                && (item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 1006) && (item.get_catalog_id(cx)? == ItemId::BRONZE_BAR.id()) {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PROTOTYPE_DART_TIP.id(), Some(false))? {
                    player.message(cx, Some("You have already made the prototype dart tip."))?;
                    player.message(cx, Some("You don't need to make another one."))?;
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::PROTOTYPE_THROWING_DART.id(),
                    Some(false),
                )? {
                    player.message(cx, Some("You have already made the prototype dart."))?;
                    player.message(cx, Some("You don't need to make another one."))?;
                } else {
                    self.make_dart_tip(cx, player, obj).await?;
                }
            } else if (obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CART)
                && (item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id())
            {
                mes(cx, &["You carefully place Ana in the barrel into the mine cart."])?;
                delay(cx, 3).await?;
                mes(cx, &["Soon the cart moves out of sight and then it returns."])?;
                delay(cx, 3).await?;
                // Ana in the barrel may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("ana_cart"))? {
                    player.get_cache(cx)?.store(cx, Some("ana_cart"), true)?;
                }
            } else if (obj.get_id(cx)? == Tourist_Trap_Mechanism::LIFT_PLATFORM)
                && (item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id())
            {
                let n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY_LIFTPLATFORM.id(), 5)?;
                if n.is_some() {
                    self.ana_to_lift(cx, player, n).await?;
                }
            } else if (obj.get_id(cx)? == Tourist_Trap_Mechanism::MINING_CART_ABOVE)
                && (item.get_catalog_id(cx)? == ItemId::ANA_IN_A_BARREL.id())
            {
                mes(cx, &["You place Ana (In the barrel) carefully on the cart."])?;
                delay(cx, 3).await?;
                mes(cx, &["This was the last barrel to go on the cart,"])?;
                delay(cx, 3).await?;
                mes(cx, &["but the cart driver doesn't seem to be in any rush to get going."])?;
                delay(cx, 3).await?;
                mes(cx, &["And the desert heat will soon get to Ana."])?;
                delay(cx, 3).await?;
                // Ana in the barrel may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))? {
                    player.get_cache(cx)?.store(cx, Some("ana_in_cart"), true)?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for Tourist_Trap_Mechanism {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(((((item.get_catalog_id(cx)? == ItemId::TECHNICAL_PLANS.id())
            && (npc.get_id(cx)? == NpcId::BEDABIN_NOMAD_GUARD.id()))
            || ((item.get_catalog_id(cx)? == ItemId::TECHNICAL_PLANS.id())
                && (npc.get_id(cx)? == NpcId::AL_SHABIM.id())))
            || (self.is_pineapple_based(cx, item)? && (npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id())))
            || ((item.get_catalog_id(cx)? == ItemId::MINING_BARREL.id()) && (npc.get_id(cx)? == NpcId::ANA.id())));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::TECHNICAL_PLANS.id())
                && (npc.get_id(cx)? == NpcId::BEDABIN_NOMAD_GUARD.id())
            {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? > 7)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == (-1))
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Sorry, but you can't use the tent without permission.",
                            "But thanks for all your help with the Bedabin people.",
                            "And we'll take those plans off your hands as well!",
                        ],
                    )
                    .await?;
                } else if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 6)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 7)
                {
                    npcsay(cx, Some(player), Some(npc), &["Ok, you can go in, Al Shabim has told me about you."])
                        .await?;
                    player.teleport(cx, 171, 792)?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? >= 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Hmm, those plans look interesting.",
                            "Go and show them to Al Shabim...",
                            "I'm sure he'll be pleased to see them.",
                        ],
                    )
                    .await?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::TECHNICAL_PLANS.id())
                && (npc.get_id(cx)? == NpcId::AL_SHABIM.id())
            {
                TouristTrap::indirect_talkto_al_shabim(cx, player, npc).await?;
            } else if ((!item.get_noted(cx)?) && self.is_pineapple_based(cx, item)?)
                && (npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id())
            {
                if item.get_catalog_id(cx)? == ItemId::TENTI_PINEAPPLE.id() {
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TENTI_PINEAPPLE.id())?))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Great! Just what I've been looking for!",
                            "Mmmmmmm, delicious!!",
                            "Oh, this is soo nice!",
                            "Mmmmm, *SLURP*",
                            "Yummmm....Oh yes, this is great.",
                        ],
                    )
                    .await?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 8 {
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP, 9)?;
                    }
                } else {
                    npcsay(cx, Some(player), Some(npc), &["Oh great!"]).await?;
                    mes(cx, &["The guard rolls his eyes in glee."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["and takes a bite of the pineapple."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["His face turns from pleasure to pain as he spits the mouthful of pineapple out."])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Yeuch!",
                            "That's awful! That's not Tenti pineapple,",
                            "Get me some Tenti pineapple if you know what's good for you.",
                        ],
                    )
                    .await?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::MINING_BARREL.id()) && (npc.get_id(cx)? == NpcId::ANA.id()) {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == (-1) {
                    player.message(cx, Some("You have already completed this quest."))?;
                    npcsay(cx, Some(player), Some(npc), &["I think you might have me confused with someone else."])
                        .await?;
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                    let is_first_time: bool = !player.get_cache(cx)?.has_key(cx, Some("tried_ana_barrel"))?;
                    if (player.get_cache(cx)?.has_key(cx, Some("ana_lift"))?
                        || player.get_cache(cx)?.has_key(cx, Some("ana_cart"))?)
                        || player.get_cache(cx)?.has_key(cx, Some("ana_in_cart"))?
                    {
                        mes(cx, &["Oh, here's Ana, the guards must have discovered her."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And sent her back to the mines..."])?;
                        delay(cx, 3).await?;
                    }
                    if is_first_time {
                        npcsay(cx, Some(player), Some(npc), &["Hey, what do you think you're doing?", "Harumph!"])
                            .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Hey, what do you think you're doing?",
                                "Leave me alone and let me get on with my work.",
                                "Else we'll both be in trouble.",
                                "Oh no, NOT AGAIN!",
                                "Harumph!",
                            ],
                        )
                        .await?;
                    }
                    say(cx, Some(player), Some(npc), &["Shush...It's for your own good!"]).await?;
                    mes(cx, &["You manage to squeeze Ana into the barrel,"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["despite her many complaints."])?;
                    delay(cx, 3).await?;
                    // The mining barrel may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MINING_BARREL.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
                    if true {
                        npc.remove(cx)?;
                    }
                    if is_first_time {
                        player.get_cache(cx)?.store(cx, Some("tried_ana_barrel"), true)?;
                    }
                } else {
                    player.message(cx, Some("You already have Ana in a barrel, you can't get two in there!"))?;
                }
            }
            Ok(())
        })
    }
}
// Note: there is only very limited information on these success rates in replays.
// The rates implemented here are the ones that existed in OSRS in 2021, which we are using mostly blindly,
// but with the very little data we do have, it seems possible these could have been the RSC rates as well.
// Note: there is only very limited information on these success rates in replays.
// The rates implemented here are the ones that existed in OSRS in 2021, which we are using mostly blindly,
// but with the very little data we do have, it seems possible these could have been the RSC rates as well.
pub struct RepeatLift {
    me: Weak<RepeatLift>,
}
impl RepeatLift {
    pub const USETHIS: i32 = 0;
    pub const THING: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<RepeatLift>> {
        Ok(Rc::new_cyclic(|me| RepeatLift { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RepeatLift> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct CartDriver {
    me: Weak<CartDriver>,
}
impl CartDriver {
    pub const PSSST: i32 = 0;
    pub const PSSST2: i32 = 1;
    pub const PSSST3: i32 = 2;
    pub const PSSSTFINAL: i32 = 3;
    pub const OKSORRY: i32 = 4;
    pub const NICECART: i32 = 5;
    pub const WAGON: i32 = 6;
    pub const HELPYOU: i32 = 7;
    pub const WONDERIF: i32 = 8;
    pub const HECKOUT: i32 = 9;
    pub fn new(cx: &Cx) -> Result<Rc<CartDriver>> {
        Ok(Rc::new_cyclic(|me| CartDriver { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CartDriver> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
