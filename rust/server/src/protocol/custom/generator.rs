//! `PayloadCustomGenerator.generate` (generators/impl/PayloadCustomGenerator.java): each of the engine's outbound
//! packets as the custom client is sent it, under the opcode each record names.

use crate::fault::{Fault, Kind};
use crate::protocol::chat_cipher;
use crate::protocol::client_profile::Family;
use crate::protocol::generator::EACH;
use crate::protocol::names::xp_custom_wire;
use crate::protocol::outbound::{Inventory, Offered, Outbound};
use crate::protocol::outbox::Outbox;

pub struct Generator;

impl crate::protocol::generator::Generator for Generator {
    fn opcode(&self, p: &Outbound) -> i32 {
        if matches!(p, Outbound::FriendList(_)) { EACH } else { p.opcode() }
    }

    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn write(&self, packet: &Outbound, o: &mut Outbox) -> Result<bool, Fault> {
        match packet {
            Outbound::LogoutConfirm(_) => {}
            Outbound::Quests(p) => {
                o.write_byte(0).write_byte(p.ids.len() as i32);
                for i in 0..p.ids.len() {
                    o.write_int(p.ids[i]).write_int(p.stages[i]).write_string(&p.names[i]);
                }
            }
            Outbound::QuestUpdate(p) => {
                o.write_byte(1).write_int(p.id).write_int(p.stage);
            }
            Outbound::WorldInfo(p) => {
                o.write_short(p.server_index)
                    .write_short(p.plane_width)
                    .write_short(p.plane_height)
                    .write_short(p.plane_floor)
                    .write_short(p.distance_between_floors);
            }
            Outbound::TeleBubble(p) => {
                o.write_byte(i32::from(p.grab)).write_byte(p.dx).write_byte(p.dy);
            }
            Outbound::ProgressBar(p) => {
                o.write_byte(p.interface_id);
                if p.interface_id > 0 && p.interface_id != 2 {
                    if p.interface_id == 1 {
                        o.write_short(p.delay);
                    }
                    o.write_byte(p.times_repeat);
                }
            }
            Outbound::ExperienceToggle(p) => {
                o.write_byte(i32::from(p.frozen));
            }
            Outbound::BankOpen(p) => {
                o.write_short(p.items.len() as i32).write_short(p.max_bank_size);
                for i in &p.items {
                    o.write_short(i[0]).write_int(i[1]);
                }
            }
            Outbound::PrivacySettings(p) => {
                o.write_byte(p.block_chat)
                    .write_byte(p.block_private)
                    .write_byte(p.block_trade)
                    .write_byte(p.block_duel);
            }
            Outbound::Inventory(p) => write_inventory(p, o),
            Outbound::StopSleep(_) => {}
            Outbound::InventoryUpdateItem(p) => {
                let item = &p.item;
                o.write_byte(p.slot);
                if item.id == 0 && item.amount == 0 {
                    o.write_short(0).write_short(0).write_int(0);
                    return Ok(true);
                }
                o.write_short(item.id.wrapping_add(if item.wielded { 32768 } else { 0 }))
                    .write_byte(i32::from(item.noted));
                if item.amount > 0 {
                    o.write_int(item.amount);
                }
            }
            Outbound::IgnoreList(p) => {
                o.write_byte(p.names.len() as i32);
                for i in 0..p.names.len() {
                    o.write_string(&p.names[i])
                        .write_string(&p.names[i])
                        .write_string(&p.former_names[i])
                        .write_string(&p.former_names[i]);
                }
            }
            Outbound::OnTutorial(p) => {
                o.write_byte(i32::from(p.on_tutorial));
            }
            Outbound::IronMan(p) => {
                o.write_byte(p.interface_id).write_byte(p.action);
                if p.action == 0 {
                    o.write_byte(p.r#type).write_byte(p.restriction);
                }
            }
            Outbound::Fatigue(p) => {
                o.write_short(p.server_fatigue / 1500).write_short(p.server_fatigue / 200);
            }
            Outbound::OnBlackHole(p) => {
                o.write_byte(i32::from(p.on_black_hole));
            }
            Outbound::InventoryRemoveItem(p) => {
                o.write_byte(p.slot);
            }
            Outbound::CombatStyle(p) => {
                o.write_byte(p.style);
            }
            Outbound::ServerMessage(p) => {
                o.write_int(p.icon).write_byte(p.r#type).write_byte(0).write_string(&p.message);
            }
            Outbound::ServerMessageFrom(p) => {
                o.write_int(p.icon)
                    .write_byte(p.r#type)
                    .write_byte(1)
                    .write_string(&p.message)
                    .write_string(&p.sender)
                    .write_string(&p.sender);
            }
            Outbound::ServerMessageColoured(p) => {
                let colour = p.colour.as_deref().filter(|c| !c.is_empty());
                o.write_int(p.icon)
                    .write_byte(p.r#type)
                    .write_byte(i32::from(p.sender.is_some()) + if colour.is_some() { 2 } else { 0 })
                    .write_string(&p.message);
                if let Some(sender) = &p.sender {
                    o.write_string(sender).write_string(sender);
                }
                if let Some(colour) = colour {
                    o.write_string(colour);
                }
            }
            Outbound::Box(p) => {
                o.write_string(&p.message);
            }
            Outbound::AuctionClear(_) => {
                o.write_byte(0);
            }
            Outbound::AuctionChunk(p) => {
                o.write_byte(1).write_short(p.listings.len() as i32);
                for l in &p.listings {
                    o.write_int(l.auction_id)
                        .write_int(l.catalog_id)
                        .write_int(l.amount_left)
                        .write_int(l.price)
                        .write_byte(i32::from(l.mine));
                    if !l.mine {
                        let Some(seller) = &l.seller else {
                            return Err(Fault::new(Kind::Runtime, "java.lang.NullPointerException", None));
                        };
                        o.write_string(seller);
                    }
                    o.write_byte(l.hours_left);
                }
            }
            Outbound::TradeWindow(p) => {
                o.write_short(p.server_index);
            }
            Outbound::TradeClose(_) => {}
            Outbound::TradeAccept(p) => {
                o.write_byte(i32::from(p.accepted));
            }
            Outbound::TradeItems(p) => {
                write_offer(o, &p.theirs, p.notes);
                write_offer(o, &p.mine, p.notes);
            }
            Outbound::TradeConfirm(p) => {
                o.write_string(&p.with);
                write_offer(o, &p.theirs, p.their_notes);
                write_offer(o, &p.mine, p.my_notes);
            }
            Outbound::DuelWindow(p) => {
                o.write_short(p.server_index);
            }
            Outbound::DuelClose(_) => {}
            Outbound::DuelSettings(p) => {
                for b in &p.options {
                    o.write_byte(i32::from(*b));
                }
            }
            Outbound::DuelAccept(p) => {
                o.write_byte(i32::from(p.accepted));
            }
            Outbound::DuelOpponentItems(p) => {
                write_offer(o, &p.items, p.notes);
            }
            Outbound::PartyInfo(p) => {
                o.write_byte(0)
                    .write_string(&p.leader)
                    .write_byte(i32::from(p.is_leader))
                    .write_byte(p.rows.len() as i32);
                for r in &p.rows {
                    o.write_string(&r.username)
                        .write_byte(r.rank)
                        .write_byte(i32::from(r.online))
                        .write_byte(r.hits)
                        .write_byte(r.max_hits)
                        .write_byte(r.combat_level)
                        .write_byte(r.skull)
                        .write_byte(r.dead)
                        .write_byte(r.share_loot)
                        .write_byte(r.members)
                        .write_byte(r.in_combat)
                        .write_byte(r.share_exp)
                        .write_long(r.exp_shared);
                }
            }
            Outbound::PartyLeave(_) => {
                o.write_byte(1);
            }
            Outbound::PartyInvitation(p) => {
                o.write_byte(2).write_string(&p.inviter).write_string(&p.party_name);
            }
            Outbound::PartyList(p) => {
                o.write_byte(4).write_short(p.parties.len() as i32);
                for (i, p) in p.parties.iter().enumerate() {
                    o.write_short(p.id)
                        .write_byte(p.size)
                        .write_byte(p.allow_search_join)
                        .write_int(p.points)
                        .write_short(i as i32 + 1);
                }
            }
            Outbound::PartySettings(p) => {
                o.write_byte(3)
                    .write_byte(p.kick)
                    .write_byte(p.invite)
                    .write_byte(p.search_join)
                    .write_byte(i32::from(p.allowed0))
                    .write_byte(i32::from(p.allowed1));
            }
            Outbound::ClanInfo(p) => {
                o.write_byte(0)
                    .write_string(&p.name)
                    .write_string(&p.tag)
                    .write_string(&p.leader)
                    .write_byte(i32::from(p.is_leader))
                    .write_byte(p.rows.len() as i32);
                for r in &p.rows {
                    o.write_string(&r.username).write_byte(r.rank).write_byte(i32::from(r.online));
                }
            }
            Outbound::ClanLeave(_) => {
                o.write_byte(1);
            }
            Outbound::ClanInvitation(p) => {
                o.write_byte(2).write_string(&p.inviter).write_string(&p.clan_name);
            }
            Outbound::ClanList(p) => {
                o.write_byte(4).write_short(p.clans.len() as i32);
                for (i, c) in p.clans.iter().enumerate() {
                    o.write_short(c.id)
                        .write_string(&c.name)
                        .write_string(&c.tag)
                        .write_byte(c.size)
                        .write_byte(c.allow_search_join)
                        .write_int(c.points)
                        .write_short(i as i32 + 1);
                }
            }
            Outbound::ClanSettings(p) => {
                o.write_byte(3)
                    .write_byte(p.kick)
                    .write_byte(p.invite)
                    .write_byte(p.search_join)
                    .write_byte(i32::from(p.allowed0))
                    .write_byte(i32::from(p.allowed1));
            }
            Outbound::ExpShared(p) => {
                o.write_short(p.value);
            }
            Outbound::DuelConfirm(p) => {
                o.write_string(&p.with);
                write_offer(o, &p.theirs, p.notes);
                write_offer(o, &p.mine, p.notes);
                for b in &p.options {
                    o.write_byte(i32::from(*b));
                }
            }
            Outbound::NpcKills(p) => {
                o.write_int(p.total).write_int(p.recent_npc_id).write_int(p.recent_kills);
            }
            Outbound::FriendUpdate(p) => {
                o.write_string(&p.name).write_string(&p.former_name).write_byte(p.online_status);
                if !p.world_name.is_empty() {
                    o.write_string(&p.world_name);
                }
            }
            Outbound::FriendList(_) => panic!("a friend list goes out as its updates"),
            Outbound::IgnoreRenamed(p) => {
                o.write_string(&p.name)
                    .write_string(&p.name)
                    .write_string(&p.former_name)
                    .write_string(&p.former_name)
                    .write_byte(i32::from(p.update_existing));
            }
            Outbound::TradeRequest(p) => {
                o.write_int(p.icon)
                    .write_byte(6)
                    .write_byte(1)
                    .write_string("")
                    .write_string(&p.sender)
                    .write_string(&p.sender);
            }
            Outbound::BankPreset(p) => {
                o.write_short(p.slot);
                for s in &p.inventory {
                    let Some(s) = s else {
                        o.write_byte(-1);
                        continue;
                    };
                    o.write_short(s.id).write_byte(i32::from(s.noted));
                    if s.amount > 0 {
                        o.write_int(s.amount);
                    }
                }
                for s in &p.equipment {
                    let Some(s) = s else {
                        o.write_byte(-1);
                        continue;
                    };
                    o.write_short(s.id);
                    if s.amount > 0 {
                        o.write_int(s.amount);
                    }
                }
            }
            Outbound::EquipmentStats(p) => {
                o.write_byte(p.armour).write_byte(p.aim).write_byte(p.power).write_byte(p.magic).write_byte(p.prayer);
                o.write_int(p.armour).write_int(p.aim).write_int(p.power).write_int(p.magic).write_int(p.prayer);
            }
            // The prayer and the magic are the struct's getters' (PayloadCustomGenerator.java:221-222, :247-248).
            Outbound::Stats(s) => {
                for i in 0..s.current.len() {
                    o.write_byte(s.shown_current(i));
                }
                for i in 0..s.max.len() {
                    o.write_byte(s.shown_max(i));
                }
                for v in &s.xp {
                    o.write_int(xp_custom_wire(*v));
                }
                o.write_byte(s.quest_points);
            }
            Outbound::Experience(p) => {
                o.write_byte(p.skill).write_int(xp_custom_wire(p.xp));
            }
            Outbound::Stat(p) => {
                o.write_byte(p.skill).write_byte(p.current).write_byte(p.max).write_int(xp_custom_wire(p.xp));
            }
            Outbound::PrivateMessage(p) => {
                o.write_string(&p.name).write_string(&p.former_name).write_int(p.icon);
                o.write(&chat_cipher::encode(&p.message)?);
            }
            Outbound::GlobalPrivateMessage(p) => {
                let from = format!("Global${}", p.sender);
                o.write_string(&from).write_string(&from).write_int(p.icon);
                o.write(&chat_cipher::encode(&p.message)?);
            }
            Outbound::PrivateMessageSent(p) => {
                o.write_string(&p.name);
                o.write(&chat_cipher::encode(&p.message)?);
            }
            Outbound::OpenPkPoints(p) => {
                o.write_long(p.amount);
            }
            Outbound::CantLogout(_) => {}
            Outbound::OpenPkPointsToGpRatio(_) => {}
            Outbound::Yoptin(_) => {}
            Outbound::WelcomeInfo(p) => {
                o.write_string(&p.last_ip).write_short(p.days_since_login);
                let recent = p.days_since_recovery_change >= 0 && p.days_since_recovery_change < 14;
                o.write_short(if recent { 14 - p.days_since_recovery_change } else { 0 });
            }
            Outbound::KillAnnouncement(p) => {
                o.write_string(&p.victim).write_string(&p.attacker).write_int(p.kill_type);
            }
            Outbound::ShopOpen(p) => {
                o.write_byte(p.ids.len() as i32)
                    .write_byte(i32::from(p.general))
                    .write_byte(p.sell_modifier)
                    .write_byte(p.buy_modifier)
                    .write_byte(p.stock_sensitivity);
                for i in 0..p.ids.len() {
                    o.write_short(p.ids[i]).write_short(p.amounts[i]).write_short(p.base_amounts[i]);
                }
            }
            Outbound::PlaySound(p) => {
                o.write_string(&p.name);
            }
            Outbound::PrayersActive(p) => {
                for b in &p.active {
                    o.write_byte(i32::from(*b));
                }
            }
            Outbound::TickEnd(_) => {}
            Outbound::BankUpdate(p) => {
                o.write_byte(p.slot).write_short(if p.amount == 0 { 0 } else { p.id }).write_int(p.amount);
            }
            Outbound::InventoryAfterWithdraw(p) => write_inventory(&p.inventory, o),
            Outbound::ExperienceChange(p) => {
                o.write_byte(p.skill).write_byte(p.current).write_byte(p.max).write_int(xp_custom_wire(p.xp));
            }
            Outbound::UnlockedAppearances(p) => {
                o.write_int(0)
                    .write_int(0)
                    .write_int(p.skin_colours.len() as i32)
                    .write_int(0)
                    .write_int(0)
                    .write_int(0);
                o.start_bits();
                for b in &p.skin_colours {
                    o.write_bits(i32::from(*b), 1);
                }
                o.finish_bits();
            }
            Outbound::Equipment(p) => {
                o.write_byte(p.count);
                for w in &p.worn {
                    o.write_byte(w[0]).write_short(w[1]);
                    if w[2] > 0 {
                        o.write_int(w[2]);
                    }
                }
            }
            Outbound::EquipmentUpdate(p) => {
                o.write_byte(p.slot).write_short(p.id);
                if p.id != 0xFFFF && p.amount > 0 {
                    o.write_int(p.amount);
                }
            }
            Outbound::GameSettings(p) => {
                o.write_byte(p.camera).write_byte(p.mouse).write_byte(p.sound).write(&p.custom);
            }
            Outbound::Menu(p) => {
                o.write_byte(p.options.len() as i32);
                for s in &p.options {
                    o.write_string(s);
                }
            }
            Outbound::SleepFatigue(p) => {
                o.write(&p.custom);
            }
            Outbound::SystemUpdate(p) => {
                o.write_short(((f64::from(p.seconds) / 32.0) * 50.0) as i32);
            }
            Outbound::Built(p) => {
                o.write(&p.payload);
            }
        }
        Ok(true)
    }
}

/// SEND_INVENTORY's payload, an [`Outbound::Inventory`]'s and an [`Outbound::InventoryAfterWithdraw`]'s alike.
fn write_inventory(p: &Inventory, o: &mut Outbox) {
    o.write_byte(p.items.len() as i32);
    for s in &p.items {
        o.write_short(s.id).write_byte(i32::from(s.wielded)).write_byte(i32::from(s.noted));
        if s.amount > 0 {
            o.write_int(s.amount);
        }
    }
}

fn write_offer(o: &mut Outbox, items: &[Offered], notes: bool) {
    o.write_byte(items.len() as i32);
    for i in items {
        o.write_short(i.id);
        if notes {
            o.write_byte(i32::from(i.noted));
        }
        o.write_int(i.amount);
    }
}
