package fastrsc.server.player;

import fastrsc.server.action.Actions;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;

/**
 * Shops as a player trades in them: the screen ({@code ActionSender.showShop}, ActionSender.java:1943-1970),
 * {@code Player.setAccessingShop} and {@code resetShop} (Player.java:2795-2800, :2690-2696), and the shop
 * packets of {@code InterfaceShopHandler} (handlers/InterfaceShopHandler.java): 166 close, 236 buy, 221 sell,
 * with upstream's prices, its stock changes and its receipts.
 */
public final class Shops {

    /** {@code ItemId.COINS}. */
    private static final int COINS = 10;
    /** {@code IronmanMode}: Ironman, Ultimate, Hardcore, Transfer. */
    private static final int IRONMAN_LOW = 1;
    private static final int IRONMAN_HIGH = 4;

    private final GameWorld world;
    private final Items items;
    private final Actions actions;

    public Shops(GameWorld world, Items items, Actions actions) {
        this.world = world;
        this.items = items;
        this.actions = actions;
    }

    /** Whether the packet is a shop's: 166 with no payload, 236 and 221 of six bytes (PayloadCustomParser.java:365-367). */
    public static boolean handles(int opcode) {
        return opcode == 166 || opcode == 236 || opcode == 221;
    }

    /** {@code Player.setAccessingShop}: the shop kept, the player among its viewers. */
    public void setAccessingShop(Player p, Shop shop) {
        p.shop = shop;
        if (shop != null) {
            if (shop.screen == null) {
                shop.screen = this::show;
            }
            shop.addPlayer(p);
        }
    }

    /**
     * {@code ActionSender.showShop} for a custom client (ActionSender.java:1943-1970): the items up to
     * {@code restrict_item_id}, each by its id (the placeholder past the client's highest), amount and base
     * amount, after the size, the general flag and the three rates (PayloadCustomGenerator.java:675-688).
     */
    public void show(Player p, Shop shop) {
        p.send(shopOpen(world, p, shop));
    }

    /** {@link #show}'s packet. */
    public static Outbound.ShopOpen shopOpen(GameWorld world, Player p, Shop shop) {
        // The lower of the client's highest item and the world's, unsigned, -1 being none (ActionSender.java:1945-1947).
        int playerMaxId = p.profile.shopMaxItemId();
        int worldMaxId = world.config.game().restrictItemId();
        int maxId = Integer.compareUnsigned(playerMaxId, worldMaxId) <= 0 ? playerMaxId : worldMaxId;
        int size = shop.getFilteredSize(maxId);
        int[] ids = new int[size];
        int[] amounts = new int[size];
        int[] base = new int[size];
        int idx = 0;
        for (int i = 0; i < shop.getShopSize(); i++) {
            Shop.Stock s = shop.getShopItem(i);
            if (maxId > -1 && s.id > maxId) {
                continue;
            }
            ids[idx] = fastrsc.server.login.WorldEntry.safeItemId(world, p, s.id, false);
            amounts[idx] = s.amount;
            base[idx] = shop.getStock(s.id);
            idx++;
        }
        return new Outbound.ShopOpen(shop.general, shop.sellModifier, shop.buyModifier, shop.priceModifier, ids, amounts, base);
    }

    /** {@code InterfaceShopHandler.process} (InterfaceShopHandler.java:22-83). */
    public void handle(Player p, fastrsc.server.protocol.Inbound.Shop b) {
        if (p.inCombat()) {
            return;
        }
        if (p.busy) {
            actions.resetShop(p);
            return;
        }
        Shop shop = p.shop;
        if (shop == null) {
            world.log("player " + p.username + " suspicious for shop is null");
            actions.resetShop(p);
            return;
        }
        if (b.op() == fastrsc.server.protocol.Inbound.Op.SHOP_CLOSE) {
            actions.resetShop(p);
            return;
        }
        int catalogId = b.catalogID();
        int amount = b.amount();
        if (amount <= 0) {
            return;
        }
        if (world.config.game().usesRetroStockSensitivity() && amount > 1) {
            amount = 1;
        }
        if (catalogId < 0 || catalogId >= world.image.definitions().items().size()) {
            return;
        }
        ItemDef def = items.def(catalogId);
        if (def == null) {
            return;
        }
        if (def.isMembersOnly() && !world.config.game().memberWorld()) {
            Items.message(p, "This feature is only available for members only");
            return;
        }
        if (p.removed) {
            return;
        }
        if (b.op() == fastrsc.server.protocol.Inbound.Op.SHOP_BUY) {
            buy(p, shop, def, catalogId, amount);
        } else {
            sell(p, shop, def, catalogId, amount);
        }
    }

    /**
     * The price a player pays or gets: the world's way, and what the player's client was shown, which is the other way
     * when the client's price model is not the world's ({@code Shop.getItemBuyPrice}, Shop.java:177-211). Returns
     * {desired, effective}.
     */
    private int[] buyPrice(Player p, Shop shop, Shop.Pricing pr, int defaultPrice, int totalBought) {
        boolean worldRetro = world.config.game().usesRetroStockSensitivity();
        boolean playerRetro = p.profile.retroShopPrices();
        int effective = shop.buyPrice(pr, defaultPrice, totalBought, worldRetro);
        int desired = playerRetro != worldRetro ? shop.buyPrice(pr, defaultPrice, totalBought, playerRetro) : effective;
        return new int[] {desired, effective};
    }

    /** {@code Shop.getItemSellPrice} (Shop.java:226-260), as {@link #buyPrice}. */
    private int[] sellPrice(Player p, Shop shop, Shop.Pricing pr, int defaultPrice, int totalRemoved) {
        boolean worldRetro = world.config.game().usesRetroStockSensitivity();
        boolean playerRetro = p.profile.retroShopPrices();
        int effective = shop.sellPrice(pr, defaultPrice, totalRemoved, worldRetro);
        int desired = playerRetro != worldRetro ? shop.sellPrice(pr, defaultPrice, totalRemoved, playerRetro) : effective;
        return new int[] {desired, effective};
    }

    /** {@code buyShopItem} (InterfaceShopHandler.java:85-207). */
    private void buy(Player p, Shop shop, ItemDef def, int id, int amount) {
        int originalAmount = amount;
        int shopStock = shop.getItemCount(id);
        amount = Math.min(amount, shopStock);
        if (amount <= 0) {
            return;
        }
        int totalBought = 0;
        int totalMoneySpent = 0;
        int expectedMoneySpent = 0;
        if (def.isStackable()) {
            // Neither the shop nor the inventory changes until the loop is done: their counts are read once.
            Shop.Pricing pr = shop.pricing(id);
            int coins = Items.countId(p, COINS, false);
            boolean worldRetro = world.config.game().usesRetroStockSensitivity();
            boolean playerRetro = p.profile.retroShopPrices();
            // With no slot free the room test reads each unit's count (invalidPurchase): those go one by one.
            boolean oneByOne = Player.INVENTORY_SIZE - p.inventory.size() < 1;
            // Upstream's units one at a time, taken a run of one price at once: every unit of a run passes the tests
            // the run's first does but the coins', which cover as many of them as they can (InterfaceShopHandler.java:101-118).
            for (int i = 0; i < amount;) {
                if (invalidPurchase(p, shop, def, id, i, totalMoneySpent, i, pr, coins)) {
                    break;
                }
                int[] price = buyPrice(p, shop, pr, def.defaultPrice(), i);
                int left = amount - i;
                int run = oneByOne ? 1 : Math.min(shop.buyRun(pr, i, worldRetro, left), shop.buyRun(pr, i, playerRetro, left));
                run = Math.min(run, pr.count() - i + 1);
                if (price[1] > 0) {
                    run = Math.min(run, (coins - totalMoneySpent) / price[1]);
                }
                // int sums, as upstream's one-by-one additions wrap.
                expectedMoneySpent += run * price[0];
                totalMoneySpent += run * price[1];
                totalBought += run;
                i += run;
            }
            if (totalBought > 0) {
                shop.removeShopItem(id, totalBought);
                bought(p, shop, id, totalBought);
                // The coins were counted for each one bought (invalidPurchase).
                var _ = items.carriedRemove(p, COINS, totalMoneySpent, false, true);
                // Room was counted for each one bought (invalidPurchase); upstream reads no answer
                // (InterfaceShopHandler.java:124).
                var _ = items.inventoryAdd(p, id, totalBought, false, true);
                receipt(p, "you spent", expectedMoneySpent, totalMoneySpent);
            }
        } else {
            amount = Math.min(amount, Player.INVENTORY_SIZE - p.inventory.size());
            if (amount <= 0) {
                if (originalAmount > amount) {
                    Items.message(p, "You can't hold the objects you are trying to buy!");
                }
                return;
            }
            for (int i = 0; i < amount; i++) {
                Shop.Pricing pr = shop.pricing(id);
                if (invalidPurchase(p, shop, def, id, totalBought, totalMoneySpent, 1, pr, Items.countId(p, COINS, false))) {
                    break;
                }
                int[] price = buyPrice(p, shop, pr, def.defaultPrice(), totalBought);
                expectedMoneySpent += price[0];
                totalMoneySpent += price[1];
                totalBought++;
                var _ = items.inventoryAdd(p, id, 1, false, true);
            }
            if (totalBought > 0) {
                shop.removeShopItem(id, totalBought);
                bought(p, shop, id, totalBought);
            }
            if (totalMoneySpent > 0) {
                var _ = items.carriedRemove(p, COINS, totalMoneySpent, false, true);
                receipt(p, "you spent", expectedMoneySpent, totalMoneySpent);
            }
        }
        if (totalBought <= 0 && totalMoneySpent <= 0) {
            return;
        }
        if (originalAmount > totalBought && totalBought < shopStock) {
            Items.message(p, "You can't hold the objects you are trying to buy!");
        }
        items.playSound(p, "coins");
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, null, p.username + " bought " + def.name() + " x" + totalBought + " for "
                + totalMoneySpent + "gp at (" + p.x + ", " + p.y + ")");
    }

    /**
     * {@code p} bought {@code amount} of the item: saved with whoever sold it and is not saved since, and each part of
     * it that came of a player's sale a hand-over from that player in the audit log.
     */
    private void bought(Player p, Shop shop, int id, int amount) {
        shop.bought(p, id, amount, seller -> world.link.accept(p, seller), (seller, number, part) -> {
            world.audit.side(p, fastrsc.server.audit.AuditLog.INVENTORY, id, false, part, fastrsc.server.audit.AuditLog.SHOP_BUY, number);
            if (seller != p.databaseId) {
                world.handedOver(seller, p, id, false, part, fastrsc.server.audit.AuditLog.SHOP_BUY, number);
            }
        });
    }

    /** {@code checkPurchaseValidity} (InterfaceShopHandler.java:209-235): true, with its line, to stop buying. */
    private boolean invalidPurchase(Player p, Shop shop, ItemDef def, int id, int totalBought, int totalMoneySpent, int buyingNow,
            Shop.Pricing pr, int coins) {
        if (p.ironMan >= IRONMAN_LOW && p.ironMan <= IRONMAN_HIGH && pr.count() > pr.stock()) {
            Items.message(p, "Iron Men may not buy items that are over-stocked in a shop.");
            return true;
        }
        if (pr.count() - totalBought < 0) {
            Items.message(p, "The shop has ran out of stock");
            return true;
        }
        boolean worldRetro = world.config.game().usesRetroStockSensitivity();
        int price = shop.buyPrice(pr, def.defaultPrice(), totalBought, worldRetro);
        if (coins - totalMoneySpent < price) {
            Items.message(p, "You don't have enough coins");
            // The price model the client was shown, against the world's (InterfaceShopHandler.java:208-213).
            if (p.profile.retroShopPrices() != worldRetro) {
                Items.message(p, "The actual cost is " + price + " coins");
            }
            return true;
        }
        // A stackable's room is a slot or none (Items.requiredInventorySlots): only a full inventory needs asking.
        int free = Player.INVENTORY_SIZE - p.inventory.size();
        if ((!def.isStackable() || free < 1) && free < items.requiredInventorySlots(p, id, buyingNow, false)) {
            Items.message(p, "You can't hold the objects you are trying to buy!");
            return true;
        }
        return false;
    }

    /** {@code sellShopItem} (InterfaceShopHandler.java:237-349). */
    private void sell(Player p, Shop shop, ItemDef def, int id, int amount) {
        if (def.isUntradable() && !world.config.retro().canOfferUntradeables() || !shop.shouldStock(id)
                || world.config.custom().wantOpenpkPoints()) {
            Items.message(p, "This object can't be sold in shops");
            return;
        }
        if (!shop.canHoldItem(id)) {
            Items.message(p, "The shop is currently full!");
            return;
        }
        int originalAmount = amount;
        int totalMoney = 0;
        int totalSold = 0;
        amount = Math.min(Math.min(originalAmount, Items.countId(p, id, false) + Items.countId(p, id, true)),
                (Short.MAX_VALUE - Short.MIN_VALUE) - shop.getItemCount(id));
        if (amount <= 0) {
            Items.message(p, "You don't have that many items");
            return;
        }
        int sellAmount = 0;
        int expectedSell = 0;
        boolean noted = Items.countId(p, id, true) > 0;
        if (def.isStackable() || noted) {
            int index = Items.lastIndexById(p, id, noted);
            if (index == -1) {
                Items.message(p, "You don't have that many items");
                return;
            }
            Item toSell = p.inventory.get(index);
            amount = Math.min(amount, toSell.amount);
            Shop.Pricing pr = shop.pricing(id);
            boolean worldRetro = world.config.game().usesRetroStockSensitivity();
            boolean playerRetro = p.profile.retroShopPrices();
            // Upstream's units one at a time (InterfaceShopHandler.java:268-280), a run of one price at once.
            for (int i = 1; i <= amount;) {
                int[] price = sellPrice(p, shop, pr, def.defaultPrice(), i);
                int left = amount - i + 1;
                int run = Math.min(shop.sellRun(pr, i, worldRetro, left), shop.sellRun(pr, i, playerRetro, left));
                expectedSell += run * price[0];
                sellAmount += run * price[1];
                i += run;
            }
            totalMoney += sellAmount;
            totalSold += amount;
            shop.addShopItem(id, amount);
            world.audit.side(p, fastrsc.server.audit.AuditLog.INVENTORY, id, noted, -(long) amount, fastrsc.server.audit.AuditLog.SHOP_SALE,
                    shop.sold(p, id, amount, world.savePass, world.audit::number));
            items.removeInventoryItem(p, toSell, amount);
            if (sellAmount > 0) {
                // The coins go onto a stack or into the slot freed; a full inventory drops them, as upstream
                // (InterfaceShopHandler.java:285).
                var _ = items.inventoryAdd(p, COINS, sellAmount, false, true);
            }
            if (totalMoney > 0) {
                receipt(p, "you got", expectedSell, totalMoney);
            }
        } else {
            for (int i = 0; i < amount; i++) {
                int index = Items.lastIndexById(p, id, false);
                if (index == -1) {
                    Items.message(p, "You don't have that many items");
                    return;
                }
                items.removeInventoryItem(p, p.inventory.get(index), 1);
                int[] price = sellPrice(p, shop, shop.pricing(id), def.defaultPrice(), 1);
                expectedSell += price[0];
                sellAmount = price[1];
                totalMoney += sellAmount;
                totalSold++;
                if (sellAmount > 0) {
                    var _ = items.inventoryAdd(p, COINS, sellAmount, false, true);
                }
                shop.addShopItem(id, 1);
                world.audit.side(p, fastrsc.server.audit.AuditLog.INVENTORY, id, false, -1, fastrsc.server.audit.AuditLog.SHOP_SALE,
                        shop.sold(p, id, 1, world.savePass, world.audit::number));
            }
            if (totalMoney > 0) {
                receipt(p, "you got", expectedSell, totalMoney);
            }
        }
        if (originalAmount > totalSold) {
            Items.message(p, "You don't have that many items");
        }
        items.playSound(p, "coins");
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, null, p.username + " sold " + def.name() + " x" + totalSold + " for "
                + totalMoney + "gp at (" + p.x + ", " + p.y + ")");
    }

    /** The receipt line, with the {@code show_receipts} cache flag (Player.java:594-596). */
    private void receipt(Player p, String verb, int expected, int total) {
        String line;
        if (expected != total) {
            boolean retro = world.config.game().usesRetroStockSensitivity();
            line = "Due to " + (retro ? "retro" : "modern") + " prices " + verb + " " + total + " coins";
        } else {
            line = Character.toUpperCase(verb.charAt(0)) + verb.substring(1) + " " + total + " coins";
        }
        if (p.cacheBool("show_receipts", false)) {
            p.send(new Outbound.ServerMessage(0, 3, line));
        }
    }

    /** The world's shops in their registration order, for content's {@code World.getShops}. */
    public static List<Shop> list(GameWorld world) {
        return new ArrayList<>(world.shops);
    }
}
