package fastrsc.server.player;

import fastrsc.server.CheckResult;
import fastrsc.server.action.Actions;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.model.player.Trade;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntFunction;
import java.util.function.Predicate;

/**
 * {@code PlayerTradeHandler} (handlers/PlayerTradeHandler.java): the custom client's 142 (trade
 * request), 55 (first screen accepted), 230 (declined), 46 (offer) and 104 (second screen accepted),
 * and the item transfer that ends a trade. Both clients of a custom world can confirm, so the second
 * screen always comes before the transfer.
 */
final class Trades {

    /** {@code PlayerSettings.PRIVACY_BLOCK_TRADE_REQUESTS}. */
    private static final int BLOCK_TRADE = 2;

    private final GameWorld world;
    private final Actions actions;
    private final Items items;
    private final IntFunction<Player> byIndex;
    private final Predicate<Player> online;
    private final boolean notes;

    Trades(GameWorld world, Actions actions, Items items, IntFunction<Player> byIndex, Predicate<Player> online) {
        this.world = world;
        this.actions = actions;
        this.items = items;
        this.byIndex = byIndex;
        this.online = online;
        this.notes = world.config.bank().wantBankNotes();
        if (world.config.retro().noConfirmTrades()) {
            throw new UnsupportedOperationException("no_confirm_trades is not modelled");
        }
    }

    /** {@code PlayerTradeHandler.busy} (PlayerTradeHandler.java:25-27). */
    private static boolean busy(Player p) {
        return p.busy || p.ranging() || p.accessingBank || p.duel.active || p.inCombat();
    }

    void handle(Player p, fastrsc.server.protocol.Inbound.PlayerTrade b) {
        if (busy(p)) {
            p.trade.resetAll();
            return;
        }
        // Any trade packet past the busy test interrupts the player's plugins (PlayerTradeHandler.java:47).
        actions.interruptPlugins.accept(p);
        switch (b.op()) {
            case PLAYER_INIT_TRADE_REQUEST -> request(p, b.targetPlayerID());
            case PLAYER_ACCEPTED_INIT_TRADE_REQUEST -> acceptFirst(p, b.tradeAccepted());
            case PLAYER_ADDED_ITEMS_TO_TRADE_OFFER -> offer(p, b);
            case PLAYER_DECLINED_TRADE -> decline(p);
            case PLAYER_ACCEPTED_TRADE -> acceptSecond(p);
            default -> throw new IllegalArgumentException("not a trade packet: " + b.op());
        }
    }

    /** {@code PlayerTradeHandler.process}, PLAYER_INIT_TRADE_REQUEST (PlayerTradeHandler.java:55-182). */
    private void request(Player p, int targetIndex) {
        // World.getPlayer: an index past the list throws (PlayerTradeHandler.java:57, World.java:263-265).
        Player other = byIndex.apply(targetIndex);
        if (other == null) {
            return;
        }
        if (isIron(p)) {
            Items.message(p, "You are an Ironman. You stand alone.");
            p.trade.resetAll();
            return;
        }
        if (isIron(other)) {
            Items.message(p, other.username + " is an Ironman. They stand alone.");
            p.trade.resetAll();
            return;
        }
        if (other.trade.active) {
            Items.message(p, "That person is already trading");
            return;
        }
        if (other.duel.active || p.trade.active) {
            p.trade.resetAll();
            return;
        }
        if (p == other) {
            p.trade.resetAll();
            return;
        }
        int setting = other.privacySetting(BLOCK_TRADE);
        boolean blockAll = setting == 2;
        boolean blockNonFriends = setting == 1;
        if ((blockAll || (blockNonFriends && !other.friends.containsKey(p.usernameHash)) || other.ignores.contains(p.usernameHash))
                && !p.isMod()) {
            return;
        }
        if (!other.withinRange(p, 4)) {
            Items.message(p, "I'm not near enough");
            p.trade.resetAll();
            return;
        }
        if (!actions.movement.reach.path(p.x, p.y, other.x, other.y)) {
            Items.message(p, "There is an obstacle in the way");
            p.trade.resetAll();
            actions.resetPath(p);
            return;
        }
        p.trade.recipient = other;
        if (!p.trade.active && other.trade.recipient == p && !other.trade.active) {
            p.trade.active = true;
            actions.resetPath(p);
            actions.resetAllExceptTrading(p);
            other.trade.active = true;
            actions.resetPath(other);
            actions.resetAllExceptTrading(other);
            p.send(new Outbound.TradeWindow(other.index));
            other.send(new Outbound.TradeWindow(p.index));
            remindOfConfirm(p, other);
        } else {
            p.send(new Outbound.ServerMessage(0, 7, other.trade.active ? other.username + " is already in a trade" : "Sending trade request"));
            other.send(new Outbound.TradeRequest(icon(p), p.username));
        }
    }

    /**
     * The reminders at a trade window's opening on a world that confirms trades, when one client has no confirm screen
     * (PlayerTradeHandler.java:125-170).
     */
    private void remindOfConfirm(Player p, Player other) {
        boolean pCannot = !p.profile.tradeConfirmScreen();
        boolean otherCannot = !other.profile.tradeConfirmScreen();
        if (pCannot == otherCannot) {
            return;
        }
        Player cannot = pCannot ? p : other;
        Player can = pCannot ? other : p;
        Items.message(cannot, "Reminder: This world requires confirm trades");
        Items.message(cannot, "Other player may only finish trade if they use ::oldtrade");
        if (!noTradeConfirm(can, 1)) {
            Items.message(can, "The other player will not be able to complete trade");
            Items.message(can, "To overcome this use ::oldtrade to temporary disable confirm trade");
        } else {
            int timeSince = (int) ((world.wallTime() - noTradeConfirmTime(can)) / 60000);
            Items.message(can, "The other player cannot confirm trades");
            Items.message(can, "You still have " + Math.max(1, 5 - timeSince) + " minutes for no confirm trade");
            Items.message(can, "You can renew the time with ::oldtrade");
        }
    }

    /** {@code Player.hasNoTradeConfirm} (Player.java:1575-1581): {@code ::oldtrade} was said within 5 minutes less these. */
    private boolean noTradeConfirm(Player p, int atLeastMinutes) {
        return world.wallTime() - noTradeConfirmTime(p) < Math.max(0L, 5L - atLeastMinutes) * 60000;
    }

    /** {@code Player.getNoTradeConfirmTime} (Player.java:1583-1588), the cache's {@code last_noconfirm}. */
    private static long noTradeConfirmTime(Player p) {
        return p.cache.get("last_noconfirm") instanceof Long t ? t : 0;
    }

    /**
     * {@code PLAYER_ACCEPTED_INIT_TRADE_REQUEST} (PlayerTradeHandler.java:183-219): a client with no confirm screen
     * accepts by its flag, and the trade is done at once when neither player confirms.
     */
    private void acceptFirst(Player p, int flag) {
        Player other = p.trade.recipient;
        if (other == null || busy(other) || !p.trade.active || !other.trade.active) {
            p.trade.resetAll();
            return;
        }
        p.trade.accepted = p.profile.tradeConfirmScreen() || flag == 1;
        other.send(new Outbound.TradeAccept(true, p.trade.accepted));
        boolean pNoConfirm = !p.profile.tradeConfirmScreen() || noTradeConfirm(p, 0);
        boolean otherNoConfirm = !other.profile.tradeConfirmScreen() || noTradeConfirm(other, 0);
        if (!other.trade.accepted) {
            return;
        }
        if (p.profile.tradeConfirmScreen() && other.profile.tradeConfirmScreen()) {
            sendSecondScreen(p);
            sendSecondScreen(other);
        } else if (pNoConfirm && otherNoConfirm) {
            performTrade(p, other);
        } else {
            p.trade.resetAll();
            other.trade.resetAll();
            Items.message(p, "Trade could not complete");
            Items.message(other, "Trade could not complete");
        }
    }

    /** {@code PLAYER_ADDED_ITEMS_TO_TRADE_OFFER} (PlayerTradeHandler.java:220-309). */
    private void offer(Player p, fastrsc.server.protocol.Inbound.PlayerTrade b) {
        Player other = p.trade.recipient;
        Trade t = p.trade;
        if (other == null || busy(other) || !t.active || !other.trade.active || (t.accepted && other.trade.accepted) || t.confirmAccepted
                || other.trade.confirmAccepted) {
            t.resetAll();
            return;
        }
        if (t.accepted) {
            t.accepted = false;
            p.send(new Outbound.TradeAccept(false, false));
        }
        if (other.trade.accepted) {
            other.trade.accepted = false;
            other.send(new Outbound.TradeAccept(false, false));
        }
        t.confirmAccepted = false;
        other.trade.confirmAccepted = false;
        t.offer.clear();
        int count = b.tradeCount();
        int[] ids = b.tradeCatalogIDs();
        int[] amounts = b.tradeAmounts();
        boolean[] noted = b.tradeNoted();
        int itemCount = Math.min(count, 12);
        for (int i = 0; i < itemCount; i++) {
            int id = ids[i];
            int amount = amounts[i];
            ItemDef def = items.def(id);
            if (amount < 1) {
                p.requiresOfferUpdate = true;
                continue;
            }
            if (noted[i] && !notes) {
                Items.message(p, "Notes can no longer be traded with other players.");
                Items.message(p, "You may either deposit it in the bank or sell to a shop instead.");
                p.requiresOfferUpdate = true;
                continue;
            }
            if (def.isUntradable() && !world.config.retro().canOfferUntradeables()) {
                Items.message(p, "This object cannot be traded with other players");
                p.requiresOfferUpdate = true;
                continue;
            }
            if (id > other.profile.maxItemId()) {
                Items.message(p, "The other player is unable to receive the offered object");
                p.requiresOfferUpdate = true;
                continue;
            }
            if (id > p.profile.maxItemId()) {
                Items.message(p, "You don't even know what that is...!");
                Items.message(p, "Definitely update your client before trying to trade that item.");
                continue;
            }
            if (def.isMembersOnly() && !world.config.game().memberWorld()) {
                p.requiresOfferUpdate = true;
                continue;
            }
            // The offerer reads both lines; the other side reads neither (PlayerTradeHandler.java:284-293).
            boolean optedOut = p.cache.containsKey("cert_optout");
            boolean otherOptedOut = other.cache.containsKey("cert_optout");
            if (Items.isCert(id) && (optedOut || otherOptedOut)) {
                if (optedOut) {
                    Items.message(p, "You have opted out of trading certs with other players");
                }
                if (otherOptedOut) {
                    Items.message(p, "The other player has opted out of trading certs with players");
                }
                p.requiresOfferUpdate = true;
                continue;
            }
            int invCount = countId(p, id, noted[i]);
            int tradeCount = t.countOffered(id);
            if (amount > invCount - tradeCount) {
                t.resetAll();
                return;
            }
            offerAdd(t, new Item(id, amount, noted[i], false));
        }
        other.requiresOfferUpdate = true;
        p.requiresOfferUpdate = true;
    }

    /** {@code ItemContainer.add} for an offer (ItemContainer.java:24-46): stacks merge, a single takes amount 1. */
    private void offerAdd(Trade t, Item item) {
        if (item.amount <= 0 || t.offer.size() >= Trade.OFFER_SLOTS) {
            return;
        }
        ItemDef d = items.def(item.id);
        if (d.isStackable() || item.noted) {
            for (Item existing : t.offer) {
                if (existing.id == item.id && existing.noted == item.noted && existing.amount < Integer.MAX_VALUE) {
                    existing.setAmount(existing.amount + item.amount);
                    return;
                }
            }
        } else if (item.amount > 1) {
            item.setAmount(1);
        }
        t.offer.add(item);
    }

    /** {@code PLAYER_DECLINED_TRADE} (PlayerTradeHandler.java:310-321). */
    private void decline(Player p) {
        Player other = p.trade.recipient;
        if (other == null || busy(other) || !p.trade.active || !other.trade.active) {
            p.trade.resetAll();
            return;
        }
        Items.message(other, "Other player has declined trade");
        p.trade.resetAll();
    }

    /** {@code PLAYER_ACCEPTED_TRADE} (PlayerTradeHandler.java:322-336). */
    private void acceptSecond(Player p) {
        Player other = p.trade.recipient;
        if (other == null || busy(other) || !p.trade.active || !other.trade.active || !p.trade.accepted || !other.trade.accepted) {
            p.trade.resetAll();
            return;
        }
        p.trade.confirmAccepted = true;
        if (other.trade.confirmAccepted) {
            performTrade(p, other);
        }
    }

    /**
     * {@code ActionSender.sendSecondTradeScreen} (ActionSender.java:1666-1733): an authentic client is told of each noted
     * item the other offers, as it cannot show a note, and gets no noted flags of theirs.
     */
    private void sendSecondScreen(Player p) {
        Player with = p.trade.recipient;
        if (with == null) {
            return;
        }
        if (!p.profile.notedItems()) {
            for (Item i : with.trade.offer) {
                if (i.noted) {
                    Items.questMessage(p, String.format("@ran@Please Confirm: @whi@Other player is offering @gre@%d @yel@%s", i.amount,
                            items.def(i.id).name()));
                }
            }
        }
        for (Item i : p.trade.offer) {
            if (i.id > p.profile.maxItemId() || i.id > with.profile.maxItemId()) {
                throw new IllegalStateException("an offer holds item " + i.id + ", which one side's client cannot show: the offer handler refuses it (PlayerTradeHandler.java:270-279)");
            }
        }
        p.send(new Outbound.TradeConfirm(with.username, shown(with.trade.offer), notes, shown(p.trade.offer), notes));
    }

    /**
     * {@code GameStateUpdater.processMessageQueue}'s tail (GameStateUpdater.java:1370-1373): the offers
     * sent at the end of the player's tick when either side changed.
     */
    void sendOfferUpdate(Player p) {
        if (!p.requiresOfferUpdate) {
            return;
        }
        Player with = p.trade.recipient;
        if (with != null) {
            p.send(new Outbound.TradeItems(offered(p, with.trade.offer), shown(p.trade.offer), notes));
        }
        p.requiresOfferUpdate = false;
    }

    /**
     * {@code sendTradeItems}' other side (ActionSender.java:1766-1782): each id as {@code getSafeItemId} shows it to
     * {@code p}, an authentic client told of each noted item as it goes.
     */
    private List<Outbound.Offered> offered(Player p, List<Item> offer) {
        List<Outbound.Offered> out = new ArrayList<>(offer.size());
        for (Item i : offer) {
            if (i.noted && !p.profile.notedItems()) {
                Items.questMessage(p, String.format("@whi@Other player offered @gre@%d @yel@%s", i.amount, items.def(i.id).name()));
            }
            out.add(new Outbound.Offered(fastrsc.server.login.WorldEntry.safeItemId(world, p, i.id, i.noted), i.amount, i.noted));
        }
        return out;
    }

    private static List<Outbound.Offered> shown(List<Item> offer) {
        List<Outbound.Offered> out = new ArrayList<>(offer.size());
        for (Item i : offer) {
            out.add(new Outbound.Offered(i.id, i.amount, i.noted));
        }
        return out;
    }

    /** {@code PlayerTradeHandler.performTrade} (PlayerTradeHandler.java:342-472). */
    private void performTrade(Player p, Player other) {
        List<Item> mine = p.trade.offer;
        List<Item> theirs = other.trade.offer;
        int myRequired = requiredSlots(p, theirs);
        int myAvailable = (Player.INVENTORY_SIZE - p.inventory.size()) + freedSlots(p, mine);
        int theirRequired = requiredSlots(other, mine);
        int theirAvailable = (Player.INVENTORY_SIZE - other.inventory.size()) + freedSlots(other, theirs);
        if (theirRequired > theirAvailable) {
            Items.message(p, "Other player doesn't have enough inventory space to receive the objects");
            Items.message(other, "You don't have enough inventory space to receive the objects");
            p.trade.resetAll();
            return;
        }
        if (myRequired > myAvailable) {
            Items.message(p, "You don't have enough inventory space to receive the objects");
            Items.message(other, "Other player doesn't have enough inventory space to receive the objects");
            p.trade.resetAll();
            return;
        }
        if (!online.test(p) || !online.test(other)) {
            return;
        }
        boolean[] myWorn = {false};
        boolean[] theirWorn = {false};
        if (!takeOffer(p, mine, p, myWorn) || !takeOffer(other, theirs, p, theirWorn)) {
            return;
        }
        // A worn item traded away flags its owner's appearance again a tick on (PlayerTradeHandler.java:421-443).
        if (myWorn[0]) {
            world.events.add(new UpdateAppearance(p));
        }
        if (theirWorn[0]) {
            world.events.add(new UpdateAppearance(other));
        }
        long pair = world.audit.number();
        for (Item i : mine) {
            if (!online.test(other)) {
                break;
            }
            // The room for both offers was counted above.
            var _ = items.inventoryAdd(other, i.id, i.amount, i.noted, true);
            world.passed(p, other, i.id, i.noted, i.amount, fastrsc.server.audit.AuditLog.TRADE, pair);
        }
        for (Item i : theirs) {
            if (!online.test(p)) {
                break;
            }
            var _ = items.inventoryAdd(p, i.id, i.amount, i.noted, true);
            world.passed(other, p, i.id, i.noted, i.amount, fastrsc.server.audit.AuditLog.TRADE, pair);
        }
        // TradeLog.java:21-51: each offer as "id:amount," per item.
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.TRADE_LOGS, p, other, p.username, other.username, offer(mine), offer(theirs), p.loginIp,
                other.loginIp);
        world.saveTogether.accept(p, other);
        Items.message(p, "Trade completed successfully");
        Items.message(other, "Trade completed successfully");
        p.trade.resetAll();
        other.trade.resetAll();
    }

    /** The trade's "Update Appearance" {@code DelayedEvent} of one tick (PlayerTradeHandler.java:424-431). */
    private static final class UpdateAppearance extends fastrsc.server.event.GameEvent {
        UpdateAppearance(Player p) {
            super(p, Dedup.ALLOW_MULTIPLE, 1);
        }

        @Override
        protected void run() {
            player().appearanceChanged = true;
            stop();
        }
    }

    /**
     * The first half of the transfer, one side's offer out of its inventory: each item looked up as
     * {@code Inventory.get(item)} finds it, a worn one taken off first with no click ({@code CHECK_IF_EQUIPMENT_TAB},
     * PlayerTradeHandler.java:382-385, :406-409; Equipment.java:262-268), then removed, a stack or note from the last
     * stacks of it, a single item as that very one. A missing item resets the initiator's trade and ends the transfer.
     */
    @CheckResult
    private boolean takeOffer(Player owner, List<Item> offer, Player initiator, boolean[] worn) {
        for (Item item : offer) {
            Item found = get(owner, item);
            if (found == null) {
                initiator.trade.resetAll();
                return false;
            }
            ItemDef def = items.def(found.id);
            if (found.wielded && !world.config.custom().wantEquipmentTab()) {
                // A worn offer comes off and is traded whatever unequip answers (PlayerTradeHandler.java:384, :408).
                var _ = items.unequip(owner, found, Items.Source.INVENTORY, true, false);
                worn[0] = true;
            }
            int amount = Math.min(found.amount, item.amount);
            remove(owner, found, amount, def.isStackable() || found.noted);
        }
        return true;
    }

    /** {@code Inventory.get(item)} (Inventory.java:571-580): the last of the id and notedness holding enough. */
    private static Item get(Player p, Item item) {
        for (int i = p.inventory.size() - 1; i >= 0; i--) {
            Item it = p.inventory.get(i);
            if (it.id == item.id && it.noted == item.noted && it.amount >= item.amount) {
                return it;
            }
        }
        return null;
    }

    /**
     * {@code Inventory.remove(item, true, bypassItemId)} (Inventory.java:234-341): from the end, the very
     * item first unless bypassing, then on through the earlier stacks of the id while any is left.
     */
    private void remove(Player p, Item found, int amount, boolean bypass) {
        boolean continueRemoval = bypass;
        int toRemove = amount;
        for (int index = p.inventory.size() - 1; index >= 0; index--) {
            Item it = p.inventory.get(index);
            if ((it != found && !continueRemoval) || (continueRemoval && (it.id != found.id || it.noted != found.noted))) {
                continue;
            }
            ItemDef def = items.def(it.id);
            if (def.isStackable() || it.noted) {
                if (it.amount < toRemove) {
                    toRemove -= it.amount;
                    world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, it.id, it.noted, -(long) it.amount);
                    p.inventory.remove(index);
                    items.sendRemoveItem(p, index);
                    continueRemoval = true;
                } else if (it.amount == toRemove) {
                    world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, it.id, it.noted, -(long) toRemove);
                    toRemove = 0;
                    p.inventory.remove(index);
                    items.sendRemoveItem(p, index);
                    continueRemoval = false;
                } else {
                    it.setAmount(it.amount - toRemove);
                    world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, it.id, it.noted, -(long) toRemove);
                    toRemove = 0;
                    items.sendInventoryUpdateItem(p, index);
                    continueRemoval = false;
                }
            } else {
                if (it.wielded) {
                    // Inventory.java:315 goes on whatever the unequip answers.
                    var _ = items.unequip(p, it, Items.Source.INVENTORY, true, false);
                }
                toRemove -= it.amount;
                world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, it.id, it.noted, -(long) it.amount);
                p.inventory.remove(index);
                items.sendRemoveItem(p, index);
                continueRemoval = toRemove > 0;
            }
            if (!continueRemoval) {
                return;
            }
        }
    }

    /** {@code Inventory.countId(id, Optional.of(noted))} (Inventory.java:593-606). */
    private static int countId(Player p, int id, boolean noted) {
        long n = 0;
        for (Item i : p.inventory) {
            if (i.id == id && i.noted == noted) {
                n += i.amount;
                if (n > Integer.MAX_VALUE) {
                    return Integer.MAX_VALUE;
                }
            }
        }
        return (int) n;
    }

    /** {@code Inventory.getRequiredSlots(List)} (Inventory.java:716-755). */
    private int requiredSlots(Player p, List<Item> list) {
        int n = 0;
        for (Item item : list) {
            ItemDef d = items.def(item.id);
            if (d == null) {
                n += Integer.MAX_VALUE;
                continue;
            }
            if (!d.isStackable() && !item.noted) {
                n += item.amount;
                continue;
            }
            int need = 1;
            for (Item inv : p.inventory) {
                if (inv.id == item.id && inv.noted == item.noted && inv.amount != Integer.MAX_VALUE) {
                    need = item.amount > Integer.MAX_VALUE - inv.amount ? 1 : 0;
                    break;
                }
            }
            n += need;
        }
        return n;
    }

    /** {@code Inventory.getFreedSlots(List)} (Inventory.java:704-714). */
    private int freedSlots(Player p, List<Item> list) {
        int n = 0;
        for (Item item : list) {
            boolean stack = items.def(item.id).isStackable() || item.noted;
            n += stack && countId(p, item.id, item.noted) > item.amount ? 0 : 1;
        }
        return n;
    }

    /** {@code Player.isIronMan} for the four modes that may not trade. */
    private static boolean isIron(Player p) {
        return p.ironMan >= 1 && p.ironMan <= 4;
    }

    /** {@code Player.getIcon}, as the view sends it. */
    private int icon(Player p) {
        return fastrsc.server.view.ViewUpdater.icon(world, p);
    }

    private static String offer(List<Item> items) {
        StringBuilder sb = new StringBuilder();
        for (Item i : items) {
            sb.append(i.id).append(':').append(i.amount).append(',');
        }
        return sb.toString();
    }
}
