package fastrsc.content.api.net.rsc;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.server.protocol.Outbound;
import java.util.ArrayList;
import java.util.List;
import fastrsc.content.api.model.Shop;

/**
 * Upstream's {@code ActionSender} (net/rsc/ActionSender.java), for the custom client: each packet goes
 * to the player's outbox when upstream queues it. The encodings are the engine's {@link Outbound}
 * records, or built here where the engine has none yet.
 */
public final class ActionSender {

    private ActionSender() {}

    /** ActionSender.java:141-144: 252 SEND_OPTIONS_MENU_CLOSE. */
    public static void hideMenu(Player player) {
        player.send(new Outbound.Built(252, new byte[0]));
    }

    /**
     * ActionSender.java:1203-1222: 245 SEND_OPTIONS_MENU_OPEN, the count and each option as
     * {@code PacketBuilder.writeString} writes it (PayloadCustomGenerator.java:184-191). A client that shows fewer is told
     * of the options past those as quest messages first.
     */
    public static void sendMenu(Player player, String[] options) {
        int shown = player.engine().profile.maxMenuOptions();
        if (options.length > shown) {
            sendMessage(player, MessageType.QUEST, "@red@There is a bug in the server which prevented you from seeing all options.");
            sendMessage(player, MessageType.QUEST, "@ran@Please report this! @whi@You are missing these options:");
            for (int i = shown; i < options.length; i++) {
                sendMessage(player, MessageType.QUEST, "@ora@" + (i + 1) + ") @whi@" + options[i]);
            }
        }
        player.send(new Outbound.Menu(List.of(options)));
    }

    /** ActionSender.java:1233-1235: a game message. */
    public static void sendMessage(Player player, String message) {
        sendMessage(player, MessageType.GAME, message);
    }

    /** ActionSender.java:1237-1239. */
    public static void sendPlayerServerMessage(Player player, MessageType type, String message) {
        sendMessage(player, type, message);
    }

    /** ActionSender.java:1241-1263 with no sender, icon or colour; a custom client gets no "@que@". */
    private static void sendMessage(Player player, MessageType type, String message) {
        player.send(new Outbound.ServerMessage(0, type.getRsID(), message));
    }

    /** ActionSender.java:1343-1352: no sounds on a free world. */
    public static void sendSound(Player player, String soundName) {
        if (!player.getConfig().MEMBER_WORLD) {
            return;
        }
        player.send(new Outbound.PlaySound(soundName));
    }

    /** ActionSender.java:1357-1364. */
    public static void sendStat(Player player, int stat) {
        var s = player.getSkills();
        player.send(new Outbound.Stat(stat, s.getLevel(stat), s.getMaxStat(stat), player.engine().xp[stat]));
    }

    /** ActionSender.java:1382-1450: every stat and the quest points, as the engine sends them ({@code WorldEntry.stats}). */
    public static void sendStats(Player player) {
        player.send(player.getWorld().handlers().entry().stats(player.engine()));
    }

    /** ActionSender.java:1183-1198: the one quest's stage, and once it is complete the whole list. */
    public static void sendQuestInfo(Player player, int questID, int stage) {
        player.getWorld().handlers().entry().sendQuestInfo(player.engine(), questID, stage);
    }

    /** ActionSender.java:1329-1338: the whole inventory to a client with no slot updates. */
    public static void sendRemoveItem(Player player, int slot) {
        if (!player.engine().profile.inventorySlotUpdates()) {
            sendInventory(player);
            return;
        }
        player.send(new Outbound.InventoryRemoveItem(slot));
    }

    /**
     * ActionSender.java:1825-1847: the amount only for a stack or a note. Every item id fits the custom
     * client, so {@code getSafeItemId} is the catalog id; an authentic client's is the engine's
     * ({@code WorldEntry.safeItemId}). A client with no slot updates is sent the whole inventory.
     */
    public static void sendInventoryUpdateItem(Player player, int slot) {
        if (!player.engine().profile.inventorySlotUpdates()) {
            sendInventory(player);
            return;
        }
        Item item = player.getCarriedItems().getInventory().get(slot);
        if (item == null) {
            player.send(new Outbound.InventoryUpdateItem(slot, new Outbound.Shown(0, 0, false, false)));
            return;
        }
        boolean stack = item.getDef(player.getWorld()).isStackable() || item.getNoted();
        int id = fastrsc.server.login.WorldEntry.safeItemId(player.getWorld().engine(), player.engine(), item.getCatalogId(), item.getNoted());
        player.send(new Outbound.InventoryUpdateItem(slot,
                new Outbound.Shown(id, stack ? item.getAmount() : 0, item.getNoted(), item.isWielded())));
    }

    public static void sendEquipmentStats(Player player) {
        sendEquipmentStats(player, -1);
    }

    /**
     * ActionSender.java:435-453, as the engine sends it: the stats, then on a tab world the whole equipment,
     * or with a slot that slot alone ({@code updateEquipmentSlot}, ActionSender.java:1088-1105).
     */
    public static void sendEquipmentStats(Player player, int slot) {
        if (slot == -1) {
            player.getWorld().handlers().entry().sendEquipmentStats(player.engine());
            return;
        }
        player.send(player.getWorld().handlers().entry().equipmentStats(player.engine()));
        player.getWorld().handlers().items().sendEquipmentSlot(player.engine(), slot);
    }

    /** ActionSender.java:1659-1664: 36 SEND_BUBBLE, where the bubble is, from the receiver. */
    public static void sendTeleBubble(Player player, int x, int y, boolean grab) {
        fastrsc.server.feed.FeedRecorder feed = player.getWorld().engine().feed;
        if (feed != null) {
            feed.bubble(player.engine(), x, y, grab);
        }
        player.send(new Outbound.Built(36, new byte[] {(byte) (grab ? 1 : 0), (byte) (x - player.getX()), (byte) (y - player.getY())}));
    }

    /** ActionSender.java:1871-1879. */
    public static void sendWorldInfo(Player player) {
        player.send(new Outbound.WorldInfo(player.getIndex(), 2304, 1776, player.getLocation().height(), 944));
    }

    /** ActionSender.java:157-162: 222 SEND_BOX for a big box, else 89 SEND_BOX2, the message as a string (PayloadCustomGenerator.java:177-182). */
    public static void sendBox(Player player, String message, boolean big) {
        player.engine().send(new Outbound.Box(big, message));
    }

    /** ActionSender.java:169-174, the engine's ({@code WorldEntry.sendAppearanceScreen}). */
    public static void sendAppearanceScreen(Player player) {
        player.getWorld().handlers().entry().sendAppearanceScreen(player.engine());
    }

    /** ActionSender.java:180-183: the Yoptin screen, which only a 69 client is sent. */
    public static void sendYoptinScreen(Player player) {
        player.engine().send(new Outbound.Yoptin());
    }

    /** ActionSender.java:210-214: 115, whether the player stands on the black hole. */
    public static void sendPlayerOnBlackHole(Player player) {
        player.send(new Outbound.OnBlackHole(player.getLocation().onBlackHole()));
    }

    /** ActionSender.java:422-427: the sleep screen with its word, the engine's ({@code Sleep.enterSleep}). */
    public static void sendEnterSleep(Player player) {
        player.getWorld().engine().sleep.enterSleep(player.engine());
    }

    /**
     * ActionSender.java:1241-1263 (PayloadCustomGenerator.java:732-746): the icon, the type, the sender's
     * name twice when there is one, then a colour string that is neither null nor empty. A client of 204 or older is sent
     * "@que@" before a quest line (ActionSender.java:1255-1259), which is its generator's.
     */
    public static void sendMessage(Player player, Player sender, MessageType type, String message, int iconSprite, String colorString) {
        String text = message;
        if (colorString != null && !colorString.equals("")) {
            player.send(new Outbound.ServerMessageColoured(iconSprite, type.getRsID(), text, sender == null ? null : sender.getUsername(), colorString));
        } else if (sender != null) {
            player.send(new Outbound.ServerMessageFrom(iconSprite, type.getRsID(), text, sender.getUsername()));
        } else {
            player.send(new Outbound.ServerMessage(iconSprite, type.getRsID(), text));
        }
    }

    /** ActionSender.java:1884-1911, as the engine sends it ({@code Items.showBank}). */
    public static void showBank(Player player) {
        player.getWorld().handlers().items().showBank(player.engine());
    }

    /** ActionSender.java:1913-1941: the bank screen over another's items, as the engine sends its own ({@code Items.showBank}). */
    public static void showBankOther(Player player, List<Item> bank) {
        List<fastrsc.server.model.player.Item> items = new ArrayList<>(bank.size());
        for (Item i : bank) {
            items.add(i.engine());
        }
        player.getWorld().handlers().items().showBank(player.engine(), items);
    }

    /**
     * ActionSender.java:2184-2257: an authentic client's box, or its quest lines on a client without one (at most 20
     * names unless all are asked for, about 70 characters a line); a custom client's frame 136
     * (PayloadCustomGenerator.java:79, :781-789): the count online, then each player's name, icon and location.
     */
    public static void sendOnlineList(Player player, ArrayList<Player> players, ArrayList<String> locations, int online, boolean retroClientListsAll) {
        if (!player.isUsingCustomClient()) {
            if (player.getClientLimitations().supportsMessageBox) {
                StringBuilder onlinePlayers = new StringBuilder(String.format("@lre@Players online @gre@(%d) %%", online));
                for (int i = 0; i < players.size(); i++) {
                    onlinePlayers.append("@whi@");
                    onlinePlayers.append(players.get(i).getUsername());
                    if (locations.get(i).length() > 0) {
                        onlinePlayers.append(" @yel@(");
                        onlinePlayers.append(locations.get(i));
                        onlinePlayers.append(")");
                    }
                    if (i + 1 != players.size()) {
                        onlinePlayers.append(" @mag@; ");
                    }
                }
                sendBox(player, onlinePlayers.toString(), true);
            } else {
                player.playerServerMessage(MessageType.QUEST, "@lre@Players online @gre@(" + online + ")");
                int playerLimit = 20;
                if (!retroClientListsAll && players.size() > playerLimit) {
                    player.playerServerMessage(MessageType.QUEST, "@red@Warning: @whi@Player list has been truncated due to too many players online.");
                    player.playerServerMessage(MessageType.QUEST, "Visit the onlinelist of your server on the web to see the full list,");
                    player.playerServerMessage(MessageType.QUEST, "or use the command @mag@::onlinelist all");
                }
                int playersToList = Math.min(players.size(), retroClientListsAll ? fastrsc.content.api.util.EntityList.DEFAULT_CAPACITY : playerLimit);
                int messagesSent = 0;
                StringBuilder onlinePlayers = new StringBuilder();
                int colorLength = 0;
                for (int i = 0; i < playersToList; i++) {
                    onlinePlayers.append("@whi@");
                    colorLength += 5;
                    onlinePlayers.append(players.get(i).getUsername());
                    if (i + 1 != players.size()) {
                        onlinePlayers.append(" @mag@; ");
                        colorLength += 5;
                    }
                    if (onlinePlayers.length() - colorLength > 70) {
                        player.playerServerMessage(MessageType.QUEST, onlinePlayers.toString());
                        colorLength = 0;
                        onlinePlayers = new StringBuilder();
                        messagesSent++;
                    }
                }
                if (onlinePlayers.length() > 0) {
                    player.playerServerMessage(MessageType.QUEST, onlinePlayers.toString());
                    messagesSent++;
                }
                if (messagesSent > 4) {
                    player.playerServerMessage(MessageType.QUEST, "@lre@Listed all @gre@(" + online + ")@lre@ players online.");
                }
            }
            return;
        }
        java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream();
        b.write(online >> 8);
        b.write(online);
        for (int i = 0; i < players.size(); i++) {
            b.writeBytes(players.get(i).getUsername().getBytes(java.nio.charset.StandardCharsets.UTF_8));
            b.write(10);
            int icon = players.get(i).getIcon();
            b.write(icon >>> 24);
            b.write(icon >>> 16);
            b.write(icon >>> 8);
            b.write(icon);
            b.writeBytes(locations.get(i).getBytes(java.nio.charset.StandardCharsets.UTF_8));
            b.write(10);
        }
        player.send(new Outbound.Built(136, b.toByteArray()));
    }

    /** ActionSender.java:2295-2297: a task the market runs between ticks. */
    public static void sendOpenAuctionHouse(Player player) {
        // A world without the auction house opens nothing, a deliberate deviation (design §2, U80): upstream's null market
        // throws, for ::quickauction and for an auctioneer spawned there (Admins.java:1199, Auctioneers.java:58, :106, :123).
        var market = player.getWorld().getMarket();
        if (market == null) {
            return;
        }
        market.addRequestOpenAuctionHouseTask(player);
    }

    /** ActionSender.java:2322-2361, the engine's ({@code Parties.sendParty}). */
    public static void sendParty(Player player) {
        fastrsc.server.player.Parties.sendParty(player.getWorld().engine(), player.engine());
    }

    /** ActionSender.java:2043-2047: 135 SEND_BANK_PIN_INTERFACE open, the custom client's alone (PayloadCustomGenerator.java:78, :621-624). */
    public static void sendBankPinInterface(Player player) {
        player.send(new Outbound.Built(135, new byte[] {1}));
    }

    /** ActionSender.java:2049-2053: the keypad closed. */
    public static void sendCloseBankPinInterface(Player player) {
        player.send(new Outbound.Built(135, new byte[] {0}));
    }

    /** ActionSender.java:203-208: on tutorial island with the skip option shown. */
    public static void sendPlayerOnTutorial(Player player) {
        player.send(new Outbound.OnTutorial(player.getLocation().onTutorialIsland()
                && player.getWorld().getServer().getConfig().SHOW_TUTORIAL_SKIP_OPTION));
    }

    /** ActionSender.java:468-471: the points-for-coins screen, a packet only the custom client has. */
    public static void showPointsToGp(Player player) {
        player.send(new Outbound.OpenPkPointsToGpRatio());
    }

    /** ActionSender.java:1943-1970: the engine's 101, for the custom client fastrsc serves. */
    public static void showShop(Player player, Shop shop) {
        player.getWorld().handlers().shops().show(player.engine(), shop.engine());
    }

    /** ActionSender.java:2013-2017: the progress bar hidden, interface 2. */
    public static void sendRemoveProgressBar(Player player) {
        player.engine().send(new Outbound.ProgressBar(2, 0, 0));
    }

    /** ActionSender.java:2259-2264: 133, the custom client's alone (PayloadCustomGenerator.java:76, :719-730). */
    public static void showFishingTrawlerInterface(Player player) {
        player.send(new Outbound.Built(133, new byte[] {6, 0}));
    }

    /** ActionSender.java:2266-2271. */
    public static void hideFishingTrawlerInterface(Player player) {
        player.send(new Outbound.Built(133, new byte[] {6, 2}));
    }

    /** ActionSender.java:2273-2283: the water and the fish as shorts, the minutes and the net as bytes. */
    public static void updateFishingTrawler(Player player, int waterLevel, int minutesLeft, int fishCaught, boolean netBroken) {
        player.send(new Outbound.Built(133, new byte[] {6, 1, (byte) (waterLevel >> 8), (byte) waterLevel, (byte) (fishCaught >> 8),
            (byte) fishCaught, (byte) minutesLeft, (byte) (netBroken ? 1 : 0)}));
    }

    /** ActionSender.java:2473-2480: interface 2, action 0, the mode and its restriction. */
    public static void sendIronManMode(Player player) {
        player.send(new Outbound.IronMan(2, 0, player.getIronMan(), player.getIronManRestriction()));
    }

    /** ActionSender.java:2482-2487: interface 2, action 1, which opens the iron man screen. */
    public static void sendIronManInterface(Player player) {
        player.send(new Outbound.IronMan(2, 1, 0, 0));
    }

    /**
     * ActionSender.java:967-998, the engine's ({@code WorldEntry.sendInventory}). A 69 client's inventory size first
     * (:970-974) is for a family fastrsc does not serve.
     */
    public static void sendInventory(Player player) {
        if (player == null) {
            return;
        }
        player.getWorld().handlers().entry().sendInventory(player.engine());
    }
}
