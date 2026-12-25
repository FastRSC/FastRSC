//! `ClientState`: what a player's client holds for its panels and screens, as the packets that told it: the login's
//! (`WorldEntry.send`'s order: privacy, game settings, quests, the tutorial and black hole flags as last sent,
//! inventory, stats, equipment stats, the equipment tab's slots, prayers, fatigue, the kill counts as the last kill's
//! packet left them, combat style, the bank presets where the realm has them, friends, ignores, the party where the
//! player is in one), then those of each screen open now: the bank, the shop, the trade and the duel with their offers
//! and accepts, at the confirm screen its packet after them, the option menu, the sleep screen. A session attaching to
//! a character is sent them (docs/hosted-engine.md §11), and a map link's seed carries them
//! (docs/2026-11-24-world-map.md §7.5). It reads the player and changes nothing, nor sends anything.
//! Deliberate deviations (design §2, D-attach, D-map-link).

use crate::fault::Fault;
use crate::login::world_entry::{self, Seams};
use crate::model::player::ItemRef;
use crate::model::player::player::BANK_PRESETS;
use crate::model::{GameWorld, Player, PlayerId};
use crate::protocol::outbound::{
    Built, CombatStyle, DuelAccept, DuelConfirm, DuelOpponentItems, DuelSettings, DuelWindow, Fatigue, Menu, NpcKills,
    Offered, OnBlackHole, OnTutorial, Outbound, PrayersActive, SleepFatigue, TradeAccept, TradeConfirm, TradeItems,
    TradeWindow,
};

/// `SEND_SLEEPSCREEN`'s opcode: the screen, its word's image left out.
pub const SLEEP_SCREEN: i32 = 117;

/// `ClientState.apply`.
pub fn apply(world: &GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<Vec<Outbound>, Fault> {
    let config = &world.config;
    let notes = config.bank.want_bank_notes;
    let player = world.player(p);
    let mut out: Vec<Outbound> = vec![
        world_entry::privacy_settings(player).into(),
        world_entry::game_settings(world, player).into(),
        world_entry::quests(world, player)?.into(),
        OnTutorial { on_tutorial: player.out.told_on_tutorial }.into(),
        OnBlackHole { on_black_hole: player.out.told_on_black_hole }.into(),
        world_entry::inventory(world, player)?.into(),
        world_entry::stats(config, player)?.into(),
        world_entry::equipment_stats(world, player)?.into(),
    ];
    if config.custom.want_equipment_tab {
        out.push(world_entry::equipment(world, player)?.into());
    }
    out.push(PrayersActive { active: player.prayers.clone() }.into());
    out.push(Fatigue { server_fatigue: player.fatigue }.into());
    out.push(
        NpcKills {
            total: player.npc_kills,
            recent_npc_id: player.last_npc_killed_id,
            recent_kills: player.kills().get(&player.last_npc_killed_id).copied().unwrap_or(0),
        }
        .into(),
    );
    out.push(CombatStyle { style: player.combat_style }.into());
    if config.custom.want_bank_presets {
        for i in 0..BANK_PRESETS {
            out.push(world_entry::bank_preset(world, player, i)?.into());
        }
    }
    out.push(world_entry::friend_list(world, p, seams)?.into());
    let player = world.player(p);
    out.push(world_entry::ignore_list(player)?.into());
    if player.party.is_some() {
        out.push(crate::player::parties::party_info(world, player)?.into());
    }
    if player.accessing_bank {
        out.push(crate::player::items::bank_open(world, p, &player.bank.iter().cloned().collect::<Vec<_>>())?.into());
    }
    if let Some(shop) = player.shop {
        out.push(crate::player::shops::shop_open(world, player, shop)?.into());
    }
    if let Some(with) = player.trade.recipient.filter(|_| player.trade.active) {
        let other = world.player(with);
        out.push(TradeWindow { server_index: other.index }.into());
        out.push(
            TradeItems { theirs: offered(world, player, &other.trade.offer)?, mine: shown(&player.trade.offer), notes }
                .into(),
        );
        out.push(TradeAccept { other: false, accepted: player.trade.accepted }.into());
        out.push(TradeAccept { other: true, accepted: other.trade.accepted }.into());
        if player.trade.accepted && other.trade.accepted {
            out.push(
                TradeConfirm {
                    with: other.username.clone(),
                    theirs: shown(&other.trade.offer),
                    their_notes: notes,
                    mine: shown(&player.trade.offer),
                    my_notes: notes,
                }
                .into(),
            );
        }
    }
    if let Some(with) = player.duel.recipient {
        let other = world.player(with);
        if player.duel.active && !player.duel.dueling(Some(&other.duel)) {
            out.push(DuelWindow { server_index: other.index }.into());
            out.push(DuelOpponentItems { items: offered(world, player, &other.duel.offer)?, notes }.into());
            out.push(DuelSettings { options: player.duel.options.to_vec() }.into());
            out.push(DuelAccept { other: false, accepted: player.duel.accepted }.into());
            out.push(DuelAccept { other: true, accepted: other.duel.accepted }.into());
            if player.duel.accepted && other.duel.accepted {
                out.push(
                    DuelConfirm {
                        with: other.username.clone(),
                        theirs: shown(&other.duel.offer),
                        mine: shown(&player.duel.offer),
                        notes,
                        options: player.duel.options.to_vec(),
                    }
                    .into(),
                );
            }
        }
    }
    if let Some(handler) = &player.menu_handler {
        // `List.of` refuses a null option, as a null array.
        let options = handler
            .options()
            .ok_or_else(|| Fault::illegal_state("a menu handler with no options"))?
            .into_iter()
            .map(|o| o.ok_or_else(|| Fault::illegal_state("a menu handler's option is null")))
            .collect::<Result<Vec<_>, _>>()?;
        out.push(Menu { options }.into());
    }
    if player.sleeping {
        out.push(Outbound::Built(Built { opcode: SLEEP_SCREEN, payload: Vec::new() }));
        out.push(
            SleepFatigue {
                server_fatigue: player.sleep_state_fatigue,
                custom: crate::player::sleep::fatigue_bytes(player.sleep_state_fatigue).to_vec(),
            }
            .into(),
        );
    }
    Ok(out)
}

/// The other side's offer as `p` is shown it: each id as `getSafeItemId` has it (ActionSender.java:1766-1782).
fn offered(world: &GameWorld, p: &Player, offer: &[ItemRef]) -> Result<Vec<Offered>, Fault> {
    let mut out = Vec::with_capacity(offer.len());
    for i in offer {
        out.push(Offered {
            id: world_entry::safe_item_id(world, p, i.id(), i.noted())?,
            amount: i.amount(),
            noted: i.noted(),
        });
    }
    Ok(out)
}

fn shown(offer: &[ItemRef]) -> Vec<Offered> {
    crate::player::trades::shown(offer)
}
