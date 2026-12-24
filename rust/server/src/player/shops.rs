//! Shops as a player trades in them (`fastrsc.server.player.Shops`): the screen (`ActionSender.showShop`,
//! ActionSender.java:1943-1970), `Player.setAccessingShop` and `resetShop` (Player.java:2795-2800, :2690-2696), and
//! the shop packets of `InterfaceShopHandler` (handlers/InterfaceShopHandler.java): 166 close, 236 buy, 221 sell,
//! with upstream's prices, its stock changes and its receipts, and the audit log's lines of a sale and a purchase.

use super::items::{self, message};
use super::packets::Cx;
use crate::action::actions;
use crate::audit::audit_log::{INVENTORY, SHOP_BUY, SHOP_SALE};
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::player::player::INVENTORY_SIZE;
use crate::model::shop::Pricing;
use crate::model::{GameWorld, Player, PlayerId};
use crate::protocol::inbound::{self, Op};
use crate::protocol::outbound::{ServerMessage, ShopOpen};

/// `ItemId.COINS`.
const COINS: i32 = 10;

/// `Player.setAccessingShop`: the shop kept, the player among its viewers.
pub fn set_accessing_shop(world: &mut GameWorld, p: PlayerId, shop: Option<usize>) {
    world.player_mut(p).shop = shop;
    if let Some(shop) = shop {
        world.shops[shop].add_player(&mut world.players, p);
    }
}

/// `ActionSender.showShop` for a custom client (ActionSender.java:1943-1970): the items up to `restrict_item_id`,
/// each by its id (the placeholder past the client's highest), amount and base amount, after the size, the general
/// flag and the three rates (PayloadCustomGenerator.java:675-688).
pub fn show(world: &mut GameWorld, p: PlayerId, shop: usize) -> Result<(), Fault> {
    let open = shop_open(world, world.player(p), shop)?;
    items::send(world, p, open)
}

/// [`show`]'s packet.
pub fn shop_open(world: &GameWorld, p: &Player, shop: usize) -> Result<ShopOpen, Fault> {
    let shop = &world.shops[shop];
    // The lower of the client's highest item and the world's, unsigned, -1 being none (ActionSender.java:1945-1947).
    let player_max_id = p.profile.shop_max_item_id;
    let world_max_id = world.config.game.restrict_item_id;
    let max_id = if player_max_id as u32 <= world_max_id as u32 { player_max_id } else { world_max_id };
    let size = shop.get_filtered_size(max_id);
    let mut ids = Vec::with_capacity(size);
    let mut amounts = Vec::with_capacity(size);
    let mut base_amounts = Vec::with_capacity(size);
    for i in 0..shop.get_shop_size() {
        let s = shop.get_shop_item(i);
        if max_id > -1 && s.id > max_id {
            continue;
        }
        ids.push(world_entry::safe_item_id(world, p, s.id, false)?);
        amounts.push(s.amount);
        base_amounts.push(shop.get_stock(s.id));
    }
    Ok(ShopOpen {
        general: shop.general,
        sell_modifier: shop.sell_modifier,
        buy_modifier: shop.buy_modifier,
        stock_sensitivity: shop.price_modifier,
        ids,
        amounts,
        base_amounts,
    })
}

/// `InterfaceShopHandler.process` (InterfaceShopHandler.java:22-83).
pub fn handle(world: &mut GameWorld, p: PlayerId, s: &inbound::Shop, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.config.retro.short_max_stacks {
        return Err(Fault::not_built("short_max_stacks is not modelled"));
    }
    if world.player(p).mob.in_combat() {
        return Ok(());
    }
    if world.player(p).mob.busy {
        return actions::reset_shop(world, p);
    }
    let Some(shop) = world.player(p).shop else {
        world.log(&format!("player {} suspicious for shop is null", world.player(p).username));
        return actions::reset_shop(world, p);
    };
    if s.op == Op::ShopClose {
        return actions::reset_shop(world, p);
    }
    let catalog_id = s.catalog_id;
    let mut amount = s.amount;
    if amount <= 0 {
        return Ok(());
    }
    if world.config.game.uses_retro_stock_sensitivity && amount > 1 {
        amount = 1;
    }
    if catalog_id < 0 || catalog_id >= world.image.definitions.items.len() as i32 {
        return Ok(());
    }
    let Some(d) = items::def(world, catalog_id) else { return Ok(()) };
    if d.is_members_only && !world.config.game.member_world {
        return message(world, p, "This feature is only available for members only");
    }
    if world.player(p).mob.removed {
        return Ok(());
    }
    if s.op == Op::ShopBuy {
        buy(world, p, shop, catalog_id, amount, cx)
    } else {
        sell(world, p, shop, catalog_id, amount, cx)
    }
}

/// The price a player pays or gets: the world's way, and what the player's client was shown, which is the other way
/// when the client's price model is not the world's (`Shop.getItemBuyPrice`, Shop.java:177-211). Returns
/// (desired, effective).
fn buy_price(world: &GameWorld, p: PlayerId, shop: usize, pr: Pricing, default_price: i32, total: i32) -> (i32, i32) {
    let world_retro = world.config.game.uses_retro_stock_sensitivity;
    let player_retro = world.player(p).profile.retro_shop_prices;
    let shop = &world.shops[shop];
    let effective = shop.buy_price(pr, default_price, total, world_retro);
    let desired =
        if player_retro != world_retro { shop.buy_price(pr, default_price, total, player_retro) } else { effective };
    (desired, effective)
}

/// `Shop.getItemSellPrice` (Shop.java:226-260), as [`buy_price`].
fn sell_price(world: &GameWorld, p: PlayerId, shop: usize, pr: Pricing, default_price: i32, total: i32) -> (i32, i32) {
    let world_retro = world.config.game.uses_retro_stock_sensitivity;
    let player_retro = world.player(p).profile.retro_shop_prices;
    let shop = &world.shops[shop];
    let effective = shop.sell_price(pr, default_price, total, world_retro);
    let desired =
        if player_retro != world_retro { shop.sell_price(pr, default_price, total, player_retro) } else { effective };
    (desired, effective)
}

/// `buyShopItem` (InterfaceShopHandler.java:85-207).
fn buy(world: &mut GameWorld, p: PlayerId, shop: usize, id: i32, amount: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let d = items::def_of(world, id)?;
    let (stackable, default_price, item_name) = (d.is_stackable, d.default_price, items::name(d).to_string());
    let original_amount = amount;
    let shop_stock = world.shops[shop].get_item_count(id);
    let mut amount = amount.min(shop_stock);
    if amount <= 0 {
        return Ok(());
    }
    let mut total_bought: i32 = 0;
    let mut total_money_spent: i32 = 0;
    let mut expected_money_spent: i32 = 0;
    if stackable {
        // Neither the shop nor the inventory changes until the loop is done: their counts are read once.
        let pr = world.shops[shop].pricing(id);
        let coins = items::count_id(world.player(p), COINS, false);
        let world_retro = world.config.game.uses_retro_stock_sensitivity;
        let player_retro = world.player(p).profile.retro_shop_prices;
        // With no slot free the room test reads each unit's count (invalid_purchase): those go one by one.
        let one_by_one = (INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32) < 1;
        // Upstream's units one at a time, taken a run of one price at once: every unit of a run passes the tests
        // the run's first does but the coins', which cover as many of them as they can
        // (InterfaceShopHandler.java:101-118).
        let mut i = 0;
        while i < amount {
            if invalid_purchase(world, p, shop, id, i, total_money_spent, i, pr, coins)? {
                break;
            }
            let price = buy_price(world, p, shop, pr, default_price, i);
            let left = amount - i;
            let mut run = if one_by_one {
                1
            } else {
                let s = &world.shops[shop];
                s.buy_run(pr, i, world_retro, left).min(s.buy_run(pr, i, player_retro, left))
            };
            run = run.min(pr.count - i + 1);
            if price.1 > 0 {
                run = run.min((coins - total_money_spent) / price.1);
            }
            // int sums, as upstream's one-by-one additions wrap.
            expected_money_spent = expected_money_spent.wrapping_add(run.wrapping_mul(price.0));
            total_money_spent = total_money_spent.wrapping_add(run.wrapping_mul(price.1));
            total_bought += run;
            i += run;
        }
        if total_bought > 0 {
            world.shop_remove_item(shop, id, total_bought)?;
            bought(world, p, shop, id, total_bought, cx)?;
            // The coins were counted for each one bought (invalid_purchase).
            let _ = items::carried_remove(world, p, COINS, total_money_spent, false, true)?;
            // Room was counted for each one bought (invalid_purchase); upstream reads no answer
            // (InterfaceShopHandler.java:124).
            let _ = items::inventory_add(world, p, id, total_bought, false, true)?;
            receipt(world, p, "you spent", expected_money_spent, total_money_spent)?;
        }
    } else {
        amount = amount.min(INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32);
        if amount <= 0 {
            if original_amount > amount {
                message(world, p, "You can't hold the objects you are trying to buy!")?;
            }
            return Ok(());
        }
        for _ in 0..amount {
            let pr = world.shops[shop].pricing(id);
            let coins = items::count_id(world.player(p), COINS, false);
            if invalid_purchase(world, p, shop, id, total_bought, total_money_spent, 1, pr, coins)? {
                break;
            }
            let price = buy_price(world, p, shop, pr, default_price, total_bought);
            expected_money_spent = expected_money_spent.wrapping_add(price.0);
            total_money_spent = total_money_spent.wrapping_add(price.1);
            total_bought += 1;
            let _ = items::inventory_add(world, p, id, 1, false, true)?;
        }
        if total_bought > 0 {
            world.shop_remove_item(shop, id, total_bought)?;
            bought(world, p, shop, id, total_bought, cx)?;
        }
        if total_money_spent > 0 {
            let _ = items::carried_remove(world, p, COINS, total_money_spent, false, true)?;
            receipt(world, p, "you spent", expected_money_spent, total_money_spent)?;
        }
    }
    if total_bought <= 0 && total_money_spent <= 0 {
        return Ok(());
    }
    if original_amount > total_bought && total_bought < shop_stock {
        message(world, p, "You can't hold the objects you are trying to buy!")?;
    }
    items::play_sound(world, p, "coins")?;
    let me = world.player(p);
    let line = format!(
        "{} bought {item_name} x{total_bought} for {total_money_spent}gp at ({}, {})",
        me.username, me.mob.x, me.mob.y
    );
    cx.seams.generic_logged(world, p, &line)
}

/// `p` bought `amount` of the item: saved with whoever sold it and is not saved since, and each part of it that
/// came of a player's sale a hand-over from that player.
fn bought(world: &mut GameWorld, p: PlayerId, shop: usize, id: i32, amount: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let mut links = Vec::new();
    let mut parts = Vec::new();
    world.shops[shop].bought(
        &mut world.players,
        p,
        id,
        amount,
        |seller| links.push(seller),
        |seller, number, part| parts.push((seller, number, part)),
    );
    // The links, then the parts: they act on different things, so their order between them decides nothing.
    for seller in links {
        cx.seams.link(world, p, seller)?;
    }
    let buyer = world.player(p).database_id();
    for (seller, number, part) in parts {
        world.audit_side(p, INVENTORY, id, false, i64::from(part), SHOP_BUY, number);
        if seller != buyer {
            world.handed_over(seller, p, id, false, i64::from(part), SHOP_BUY, number);
        }
    }
    Ok(())
}

/// `checkPurchaseValidity` (InterfaceShopHandler.java:209-235): true, with its line, to stop buying.
#[allow(clippy::too_many_arguments)]
fn invalid_purchase(
    world: &mut GameWorld,
    p: PlayerId,
    shop: usize,
    id: i32,
    total_bought: i32,
    total_money_spent: i32,
    buying_now: i32,
    pr: Pricing,
    coins: i32,
) -> Result<bool, Fault> {
    let player = world.player(p);
    if (1..=4).contains(&player.iron_man) && pr.count > pr.stock {
        message(world, p, "Iron Men may not buy items that are over-stocked in a shop.")?;
        return Ok(true);
    }
    if pr.count - total_bought < 0 {
        message(world, p, "The shop has ran out of stock")?;
        return Ok(true);
    }
    let d = items::def_of(world, id)?;
    let stackable = d.is_stackable;
    let world_retro = world.config.game.uses_retro_stock_sensitivity;
    let price = world.shops[shop].buy_price(pr, d.default_price, total_bought, world_retro);
    if coins.wrapping_sub(total_money_spent) < price {
        let shown_other = player.profile.retro_shop_prices != world_retro;
        message(world, p, "You don't have enough coins")?;
        // The price model the client was shown, against the world's (InterfaceShopHandler.java:208-213).
        if shown_other {
            message(world, p, &format!("The actual cost is {price} coins"))?;
        }
        return Ok(true);
    }
    // A stackable's room is a slot or none (items::required_inventory_slots): only a full inventory needs
    // asking.
    let free = INVENTORY_SIZE as i32 - player.inventory.len() as i32;
    if (!stackable || free < 1) && free < items::required_inventory_slots(world, p, id, buying_now, false) {
        message(world, p, "You can't hold the objects you are trying to buy!")?;
        return Ok(true);
    }
    Ok(false)
}

/// `sellShopItem` (InterfaceShopHandler.java:237-349).
fn sell(world: &mut GameWorld, p: PlayerId, shop: usize, id: i32, amount: i32, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let d = items::def_of(world, id)?;
    let (stackable, default_price, item_name) = (d.is_stackable, d.default_price, items::name(d).to_string());
    if d.is_untradable && !world.config.retro.can_offer_untradeables
        || !world.shops[shop].should_stock(id)
        || world.config.custom.want_openpk_points
    {
        return message(world, p, "This object can't be sold in shops");
    }
    if !world.shops[shop].can_hold_item(id) {
        return message(world, p, "The shop is currently full!");
    }
    let original_amount = amount;
    let mut total_money: i32 = 0;
    let mut total_sold: i32 = 0;
    let me = world.player(p);
    let carried = items::count_id(me, id, false).wrapping_add(items::count_id(me, id, true));
    let mut amount = original_amount
        .min(carried)
        .min((i32::from(i16::MAX) - i32::from(i16::MIN)) - world.shops[shop].get_item_count(id));
    if amount <= 0 {
        return message(world, p, "You don't have that many items");
    }
    let mut sell_amount: i32 = 0;
    let mut expected_sell: i32 = 0;
    let noted = items::count_id(me, id, true) > 0;
    if stackable || noted {
        let Some(index) = usize::try_from(items::last_index_by_id(me, id, noted)).ok() else {
            return message(world, p, "You don't have that many items");
        };
        let to_sell = me.inventory.get(index)?.clone();
        amount = amount.min(to_sell.amount());
        let pr = world.shops[shop].pricing(id);
        let world_retro = world.config.game.uses_retro_stock_sensitivity;
        let player_retro = me.profile.retro_shop_prices;
        // Upstream's units one at a time (InterfaceShopHandler.java:268-280), a run of one price at once.
        let mut i = 1;
        while i <= amount {
            let price = sell_price(world, p, shop, pr, default_price, i);
            let left = amount - i + 1;
            let s = &world.shops[shop];
            let run = s.sell_run(pr, i, world_retro, left).min(s.sell_run(pr, i, player_retro, left));
            expected_sell = expected_sell.wrapping_add(run.wrapping_mul(price.0));
            sell_amount = sell_amount.wrapping_add(run.wrapping_mul(price.1));
            i += run;
        }
        total_money = total_money.wrapping_add(sell_amount);
        total_sold += amount;
        world.shop_add_item(shop, id, amount)?;
        let (pass, numbers) = (world.save_pass, &mut world.audit_numbers);
        let number = world.shops[shop].sold(&mut world.players, p, id, amount, pass, || {
            *numbers += 1;
            *numbers
        });
        world.audit_side(p, INVENTORY, id, noted, -i64::from(amount), SHOP_SALE, number);
        items::remove_inventory_item(world, p, &to_sell, amount)?;
        if sell_amount > 0 {
            // The coins go onto a stack or into the slot freed; a full inventory drops them, as upstream
            // (InterfaceShopHandler.java:285).
            let _ = items::inventory_add(world, p, COINS, sell_amount, false, true)?;
        }
        if total_money > 0 {
            receipt(world, p, "you got", expected_sell, total_money)?;
        }
    } else {
        for _ in 0..amount {
            let Some(index) = usize::try_from(items::last_index_by_id(world.player(p), id, false)).ok() else {
                return message(world, p, "You don't have that many items");
            };
            let item = world.player(p).inventory.get(index)?.clone();
            items::remove_inventory_item(world, p, &item, 1)?;
            let pr = world.shops[shop].pricing(id);
            let price = sell_price(world, p, shop, pr, default_price, 1);
            expected_sell = expected_sell.wrapping_add(price.0);
            sell_amount = price.1;
            total_money = total_money.wrapping_add(sell_amount);
            total_sold += 1;
            if sell_amount > 0 {
                let _ = items::inventory_add(world, p, COINS, sell_amount, false, true)?;
            }
            world.shop_add_item(shop, id, 1)?;
            let (pass, numbers) = (world.save_pass, &mut world.audit_numbers);
            let number = world.shops[shop].sold(&mut world.players, p, id, 1, pass, || {
                *numbers += 1;
                *numbers
            });
            world.audit_side(p, INVENTORY, id, false, -1, SHOP_SALE, number);
        }
        if total_money > 0 {
            receipt(world, p, "you got", expected_sell, total_money)?;
        }
    }
    if original_amount > total_sold {
        message(world, p, "You don't have that many items")?;
    }
    items::play_sound(world, p, "coins")?;
    let me = world.player(p);
    let line =
        format!("{} sold {item_name} x{total_sold} for {total_money}gp at ({}, {})", me.username, me.mob.x, me.mob.y);
    cx.seams.generic_logged(world, p, &line)
}

/// The receipt line, with the `show_receipts` cache flag (Player.java:594-596).
fn receipt(world: &mut GameWorld, p: PlayerId, verb: &str, expected: i32, total: i32) -> Result<(), Fault> {
    let line = if expected != total {
        let retro = world.config.game.uses_retro_stock_sensitivity;
        format!("Due to {} prices {verb} {total} coins", if retro { "retro" } else { "modern" })
    } else {
        format!("Y{} {total} coins", &verb[1..])
    };
    if world.player(p).cache.bool("show_receipts", false) {
        items::send(world, p, ServerMessage { icon: 0, r#type: 3, message: line })?;
    }
    Ok(())
}
