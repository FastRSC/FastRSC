package fastrsc.content.api.plugins;

import fastrsc.content.api.constants.Skill;

import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.model.MenuOptionListener;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.server.CheckResult;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.player.ScriptContext;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.runtime.Script;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.external.GameObjectLoc;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.Mob;

/**
 * Upstream's {@code Functions} (plugins/Functions.java), the helpers ported content calls, each with the
 * body upstream has. A helper that waits or reads the plugin's context takes the script first: that is
 * the one change the codemod makes to a call. Where upstream reads the context through the plugin
 * thread ({@code PluginTask.getContextPluginTask()}), these read the script's.
 */
public final class Functions {

    private static final int DEFAULT_TICK = 640;

    private Functions() {}

    /** Functions.java:127-135: as many ticks as last as long at the authentic 640 ms, rounded up. */
    static int normalizeTicks(int ticks, int tickDuration) {
        if (tickDuration == DEFAULT_TICK) {
            return ticks;
        }
        double tickRatio = (double) DEFAULT_TICK / tickDuration;
        return (int) Math.ceil(tickRatio * ticks);
    }

    /** Enciphered lines of 39 bytes and more, as the 235 client is sent them. */
    private static final int LONG_LINE_BITS = 38 * 8 + 1;

    /**
     * The ticks a line said waits: 4 for a line whose 235 chat-cipher encoding is 39 bytes or more, else 3, whichever
     * client the world serves, a deliberate deviation (design §2, U215). Upstream waits 4 for a line of 65 characters or
     * more (Functions.java:1148-1150).
     */
    public static int calcDelay(String message) {
        return fastrsc.server.protocol.ChatCipher.bitLength(message) >= LONG_LINE_BITS ? 4 : 3;
    }

    public static void delay(Script script) {
        delay(script, 1);
    }

    /** Functions.java:159-165: at once with no task, as off a plugin's (Detached.NO_SCRIPT). */
    public static void delay(Script script, int ticks) {
        if (script == null) {
            return;
        }
        script.pause(ticks);
    }

    /** Functions.java:196-206: quest-type messages, the literal "null" skipped. */
    public static void mes(Script script, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return;
        }
        for (String message : messages) {
            if (!message.equalsIgnoreCase("null")) {
                player.playerServerMessage(MessageType.QUEST, message);
            }
        }
    }

    /** Functions.java:1878-1884: the context player's config, or null without one. */
    public static ServerConfiguration config(Script script) {
        Player player = script.getScriptContext().getContextPlayer();
        if (player == null) {
            return null;
        }
        return player.getConfig();
    }

    /** Functions.java:142-154: the player faces the NPC it deals with, and shows the item over its head. */
    public static void thinkbubble(Script script, Item item) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) {
            return;
        }
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return;
        }
        Npc npc = scriptContext.getInteractingNpc();
        if (npc != null) {
            player.face(npc);
        }
        player.engine().actionBubble = item.getCatalogId();
    }

    /**
     * Functions.java:256-269: each line said to the NPC (the script's when none is named), then as many
     * ticks as its length asks; an NPC that is gone ends it.
     */
    public static void say(Script script, Player player, Npc npc, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        npc = npc != null ? npc : scriptContext.getInteractingNpc();
        if (npc != null && !player.inCombat()) {
            NpcInteraction.setInteractions(npc, player, NpcInteraction.NPC_TALK_TO);
        }
        for (String message : messages) {
            if (deliverMessage(player, npc, message)) {
                return;
            }
            delay(script, normalizeTicks(calcDelay(message), player.getConfig().GAME_TICK));
        }
    }

    /** Functions.java:278-290: as {@code say}, with no wait. */
    public static void qsay(Script script, Player player, Npc npc, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        npc = npc != null ? npc : scriptContext.getInteractingNpc();
        if (npc != null && !player.inCombat()) {
            NpcInteraction.setInteractions(npc, player, NpcInteraction.NPC_TALK_TO);
        }
        for (String message : messages) {
            if (deliverMessage(player, npc, message)) {
                return;
            }
        }
    }

    /**
     * Functions.java:292-312: the player's line, said to the NPC or to itself, which makes it quest chat
     * (GameStateUpdater.java:733-747). An NPC that is gone frees the player and ends the lines. "null" is
     * no line.
     */
    static boolean deliverMessage(Player player, Npc npc, String message) {
        if (!message.equalsIgnoreCase("null")) {
            if (npc != null) {
                if (npc.isRemoved()) {
                    player.setBusy(false);
                    return true;
                }
            }
            player.getUpdateFlags().setChatMessage(new ChatMessage(player, message, npc == null ? player : npc));
            player.getUpdateFlags().setPluginChatMessage(true);
        }
        return false;
    }

    /** Functions.java:314-317: no plugin flag, unlike the other {@code say}. */
    public static void say(Script script, Player player, String message) {
        player.getUpdateFlags().setChatMessage(new ChatMessage(player, message, player));
        delay(script, normalizeTicks(calcDelay(message), player.getConfig().GAME_TICK));
    }

    /**
     * Functions.java:657-678: each line the NPC says to the player, then the wait; the literal "null"
     * says nothing but still waits. An NPC that is gone ends it.
     */
    public static void npcsay(Script script, Player player, Npc npc, String... messages) {
        if (npc != null && !player.inCombat()) {
            NpcInteraction.setInteractions(npc, player, NpcInteraction.NPC_TALK_TO);
        }
        for (String message : messages) {
            if (!message.equalsIgnoreCase("null")) {
                if (npc != null) {
                    if (npc.isRemoved()) {
                        return;
                    }
                    npc.getUpdateFlags().setChatMessage(new ChatMessage(npc, message, player));
                }
            }
            delay(script, normalizeTicks(calcDelay(message), player.getConfig().GAME_TICK));
        }
    }

    /** Functions.java:173-189: game messages; an NPC that is gone frees the player and ends them. */
    public static void mes(Script script, Npc npc, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return;
        }
        for (String message : messages) {
            if (!message.equalsIgnoreCase("null")) {
                if (npc != null) {
                    if (npc.isRemoved()) {
                        player.setBusy(false);
                        return;
                    }
                }
                player.message(message);
            }
        }
    }

    public static int multi(Script script, Player player, String... options) {
        return multi(script, player, null, true, options);
    }

    public static int multi(Script script, Player player, Npc npc, String... options) {
        return multi(script, player, npc, true, options);
    }

    /**
     * Functions.java:327-373: the menu, then a poll once a tick, in the plugin's own slot of the tick,
     * until a reply, an attack, or a cancel. A reply handled in the player's packets earlier in the same
     * tick is seen at once. With an NPC: one that is gone cancels at once; it holds the menu's start, and
     * another player who talks to it since takes it (its timeout moved). The reference times the menu on
     * the tick clock (reference Functions.java:330).
     */
    public static int multi(Script script, Player player, Npc npc, boolean sendToClient, String... options) {
        long start = player.getWorld().gameTime();
        if (npc != null) {
            if (npc.isRemoved()) {
                player.resetMenuHandler();
                return -1;
            } else {
                if (!player.inCombat()) {
                    NpcInteraction.setInteractions(npc, player, NpcInteraction.NPC_TALK_TO);
                }
                npc.setMultiTimeout(start);
                // Cleared on each new menu: another player has to talk to the NPC again to take it.
                npc.setPlayerWantsNpc(false);
            }
        }
        player.setMenuHandler(new MenuOptionListener(options));
        ActionSender.sendMenu(player, options);
        while (!player.checkUnderAttack()) {
            if (npc != null && (npc.getMultiTimeout() == -1 || npc.getMultiTimeout() > start)) {
                player.resetMenuHandler();
                return -1;
            }
            if (player.getOption() != -1) {
                if (npc != null && options[player.getOption()] != null) {
                    if (sendToClient) {
                        say(script, player, npc, options[player.getOption()]);
                    }
                }
                return player.getOption();
            } else if (multiMenuNeedsCancel(start, player, npc)) {
                player.resetMenuHandler();
                return -1;
            }
            delay(script);
        }
        player.releaseUnderAttack();
        return -1;
    }

    /**
     * Functions.java:375-383 as the reference has it, on the tick clock (reference Functions.java:375-383):
     * five minutes, an NPC another player wants for 20 s, or the menu gone.
     */
    static boolean multiMenuNeedsCancel(long start, Player player, Npc npc) {
        long currentTime = player.getWorld().gameTime();
        int tick = player.getConfig().GAME_TICK;
        boolean hasBeenFiveMinutes = currentTime - start > normalizeTicks(500, tick) * (long) tick;
        return hasBeenFiveMinutes
                || (npc != null && npc.getPlayerWantsNpc() && player.getWorld().gameTime() - start >= player.getConfig().scaledGameMs(20000L))
                || player.getMenuHandler() == null;
    }

    /** Functions.java:1096-1110: the engine's batch, set on the player and the script. */
    public static void startbatch(Script script, int totalBatch) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) {
            return;
        }
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return;
        }
        fastrsc.server.player.Batch batch = new fastrsc.server.player.Batch(player.getWorld().engine(), player.engine());
        batch.initialize(totalBatch);
        batch.start();
        player.engine().batch = batch;
        scriptContext.setBatch(batch);
    }

    /** Functions.java:1112-1119: the script's batch; none when the script has no player. */
    private static fastrsc.server.player.Batch sniffBatchFromCurrentThread(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return null;
        }
        return (fastrsc.server.player.Batch) scriptContext.getBatch();
    }

    /** Functions.java:1130-1132. */
    public static void updatebatch(Script script) {
        fastrsc.server.player.Batch batch = sniffBatchFromCurrentThread(script);
        if (batch != null) {
            batch.update();
        }
    }

    /** Functions.java:1082-1090: the walk's interruption counts only with batch progression. */
    public static boolean ifinterrupted(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) {
            return true;
        }
        if (!scriptContext.getWorld().getServer().getConfig().BATCH_PROGRESSION) {
            return false;
        }
        return scriptContext.getInterrupted();
    }

    /** Functions.java:1134-1137: no batch counts as complete. */
    public static boolean isbatchcomplete(Script script) {
        fastrsc.server.player.Batch batch = sniffBatchFromCurrentThread(script);
        return batch == null || batch.isComplete();
    }

    /** Functions.java:1866-1868. */
    public static void resetGnomeCooking(Player player) {
        player.getCache().remove("gnome_recipe");
    }

    /** Functions.java:1260-1263. */
    public static boolean startsWithVowel(String testString) {
        String vowels = "aeiou";
        return vowels.indexOf(Character.toLowerCase(testString.charAt(0))) != -1;
    }


    /** Functions.java:498-503; {@code new Npc(world, id, x, y)} roams 5 about the tile (Npc.java:96-98). */
    public static Npc addnpc(World world, int id, int x, int y) {
        return spawnNpc(world, id, x, y, 5);
    }

    /** Functions.java:517-527. */
    public static Npc addnpc(World world, int id, int x, int y, int time) {
        Npc npc = spawnNpc(world, id, x, y, 5);
        removeNpcAfter(world, npc, time, "Spawn NPC Timed");
        return npc;
    }

    /**
     * {@code new Npc(world, NPCLoc)}, {@code setShouldRespawn(false)} and {@code World.registerNpc}
     * (Npc.java:108-138, World.java:660-670), the engine's.
     */
    static Npc spawnNpc(World world, int id, int x, int y, int radius) {
        fastrsc.server.model.Npc n = world.engine().registerNpc(
                new fastrsc.world.spawn.NpcLoc(id, x, y, x - radius, x + radius, y - radius, y + radius));
        n.shouldRespawn = false;
        return world.npc(n);
    }

    /** A {@code SingleEvent} of {@code time} ms that removes the NPC, whole ticks rounded up (DelayedEvent.java:15-17). */
    private static void removeNpcAfter(World world, Npc npc, int time, String descriptor) {
        long ticks = (long) Math.ceil((double) time / world.engine().gameTick);
        world.engine().events.add(new fastrsc.server.event.WorldEvent(descriptor, ticks, npc::remove));
    }

    /**
     * Functions.java:544-553: a non-stacking item one slot at a time. What a full pack cannot take drops at the player's
     * feet (Inventory.java:154-164), and the answers are dropped, as upstream's are.
     */
    public static void give(Player player, int item, int amt) {
        Item items = new Item(item, amt);
        if (!items.getDef(player.getWorld()).isStackable() && amt > 1) {
            for (int i = 0; i < amt; i++) {
                var _ = player.getCarriedItems().getInventory().add(new Item(item, 1));
            }
        } else {
            var _ = player.getCarriedItems().getInventory().add(items);
        }
    }

    /** Functions.java:562-566. */
    public static boolean ifheld(Player player, int item) {
        return player.getCarriedItems().hasCatalogID(item);
    }

    /** Functions.java:576-585: un-noted in the inventory, and the equipment tab's slot where the world has one. */
    public static boolean ifheld(Player player, int id, int amt) {
        int amount = player.getCarriedItems().getInventory().countId(id, java.util.Optional.of(false));
        int equipslot = -1;
        if (player.getConfig().WANT_EQUIPMENT_TAB) {
            if ((equipslot = player.getCarriedItems().getEquipment().searchEquipmentForItem(id)) != -1) {
                amount += player.getCarriedItems().getEquipment().get(equipslot).getAmount();
            }
        }
        return amount >= amt;
    }

    /** Functions.java:591-596: the replacement put in place, the original back after the delay. */
    public static void changeloc(GameObject obj, int delay, int replaceID) {
        GameObject replaceObj = new GameObject(obj.getWorld(), obj.getLocation(), replaceID, obj.getID(), obj.getDirection(), obj.getType());
        addloc(replaceObj);
        addloc(obj.getWorld(), obj.getLoc(), delay);
    }

    /**
     * Functions.java:609-627: an NPC of the id in view, not busy, within each radius below {@code radius}
     * in turn; the last match in the last pass wins, and becomes the script's interaction.
     */
    public static Npc ifnearvisnpc(Script script, Player player, int npcId, int radius) {
        ScriptContext scriptContext = script.getScriptContext();
        Iterable<Npc> npcsInView = player.getViewArea().getNpcsInView();
        Npc closestNpc = null;
        for (int next = 0; next < radius; next++) {
            for (Npc n : npcsInView) {
                if (n.getID() == npcId && n.withinRange(player.getLocation(), next) && !n.isBusy()) {
                    closestNpc = n;
                }
            }
        }
        if (closestNpc != null) {
            scriptContext.setInteractingNpc(closestNpc);
        }
        return closestNpc;
    }

    /**
     * Jagex's pick at the sites where the recordings show it, in place of {@link #ifnearvisnpc(Script, Player, int, int)}:
     * of the NPCs of the id in view, not busy, within {@code reach} tiles, the one of the lowest index, which becomes the
     * script's interaction. a deliberate deviation (design §2, U189)
     * Upstream's takes the last in view order within {@code radius - 1} (Functions.java:609-627).
     */
    public static Npc lowestnearvisnpc(Script script, Player player, int npcId, int reach) {
        ScriptContext scriptContext = script.getScriptContext();
        Npc lowest = null;
        for (Npc n : player.getViewArea().getNpcsInView()) {
            if (n.getID() == npcId && n.withinRange(player.getLocation(), reach) && !n.isBusy()
                    && (lowest == null || n.getIndex() < lowest.getIndex())) {
                lowest = n;
            }
        }
        if (lowest != null) {
            scriptContext.setInteractingNpc(lowest);
        }
        return lowest;
    }

    /**
     * Jagex's pick at the Heroes' Quest pirate guards, where the recordings show it, in place of
     * {@link #ifnearvisnpc(Script, Player, int, int)}: of the NPCs of the id in view, not busy, within {@code reach}
     * tiles, the one of the lowest index in the player's own 8×8 zone, else the one of the lowest index outside it, which
     * becomes the script's interaction. a deliberate deviation (design §2, U227)
     * Upstream's takes the last in view order within {@code radius - 1} (Functions.java:609-627).
     */
    public static Npc zonefirstnearvisnpc(Script script, Player player, int npcId, int reach) {
        ScriptContext scriptContext = script.getScriptContext();
        int zoneX = player.getX() >> 3;
        int zoneY = player.getY() >> 3;
        Npc best = null;
        boolean bestInZone = false;
        for (Npc n : player.getViewArea().getNpcsInView()) {
            if (n.getID() != npcId || !n.withinRange(player.getLocation(), reach) || n.isBusy()) {
                continue;
            }
            boolean inZone = n.getX() >> 3 == zoneX && n.getY() >> 3 == zoneY;
            if (best == null || inZone && !bestInZone || inZone == bestInZone && n.getIndex() < best.getIndex()) {
                best = n;
                bestInZone = inZone;
            }
        }
        if (best != null) {
            scriptContext.setInteractingNpc(best);
        }
        return best;
    }


    /** Functions.java:684-686. */
    public static void npcattack(Npc npc, Npc npc2) {
        npc.setChasing(npc2);
    }

    /**
     * Functions.java:701-710: the new NPC registered on the old one's tile with the default box, then the
     * old one removed, which respawns unless only shifted.
     */
    public static Npc changenpc(Npc n, int newID, boolean onlyShift) {
        Npc newNpc = spawnNpc(n.getWorld(), newID, n.getX(), n.getY(), 5);
        if (onlyShift) {
            n.setShouldRespawn(false);
        }
        n.remove();
        return newNpc;
    }

    /**
     * Functions.java:958-985: open with no PIN on the world or none set, or once entered this session; else the PIN entered
     * and checked on the login executor, a tick at a time until it is processed, which sets {@code bankpin} when it matches.
     */
    public static boolean validatebankpin(Script script, Player player, Npc n) {
        if (!player.getConfig().WANT_BANK_PINS && !player.getConfig().TOLERATE_BANK_PINS) {
            return true;
        }
        if (!player.getCache().hasKey("bank_pin")) {
            player.setAttribute("bankpin", true);
            return true;
        }
        if (player.getAttribute("bankpin", false)) {
            return true;
        }
        String pin = showbankpin(script, player, n);
        if (pin == null) {
            return false;
        }
        fastrsc.server.login.GenericRequest request = player.getWorld().engine().bankPins.verifyBankPin(player.engine(), pin);
        while (!request.processed()) {
            delay(script);
        }
        return player.getAttribute("bankpin", false);
    }

    /** Functions.java:1121-1124: off the player, then stopped. */
    public static void stopbatch(Script script) {
        fastrsc.server.player.Batch batch = sniffBatchFromCurrentThread(script);
        if (batch != null) {
            batch.player().batch = null;
        }
        batch = sniffBatchFromCurrentThread(script);
        if (batch != null) {
            batch.stop();
        }
    }

    /** Functions.java:1183-1192. */
    public static boolean inArray(Object[] os, Object... oArray) {
        boolean found = false;
        for (Object o : os) {
            if (inArray(o, oArray)) {
                found = true;
                break;
            }
        }
        return found;
    }

    /** Functions.java:1242-1249. */
    public static boolean inArray(Object o, Object... oArray) {
        for (Object object : oArray) {
            if (o == object || o.equals(object)) {
                return true;
            }
        }
        return false;
    }

    /** Functions.java:1251-1258. */
    public static boolean inArray(int o, int[] oArray) {
        for (int object : oArray) {
            if (o == object) {
                return true;
            }
        }
        return false;
    }

    /** Functions.java:1273-1275: the two ids, either way round. */
    public static boolean compareItemsIds(Item item1, Item item2, int idA, int idB) {
        return item1.getCatalogId() == idA && item2.getCatalogId() == idB || item1.getCatalogId() == idB && item2.getCatalogId() == idA;
    }

    /** Functions.java:1277-1279. */
    public static void incStat(Player player, Integer skillId, Integer baseXP, Integer varXP) {
        incStat(player, skillId, baseXP, varXP, false);
    }

    /** Functions.java:1288-1295. */
    public static void incQP(Player player, Integer questPoints, boolean showMessage) {
        if (showMessage) {
            player.message("@gre@You haved gained " + questPoints + " quest point" + (questPoints > 1 ? "s" : "") + "!");
        }
        if (questPoints > 0) {
            player.incQuestPoints(questPoints);
        }
    }

    /** Functions.java:1356-1358. */
    public static int getCurrentLevel(Player player, int i) {
        return player.getSkills().getLevel(i);
    }

    /** Functions.java:1360-1362. */
    public static int getMaxLevel(Player player, int i) {
        return player.getSkills().getMaxStat(i);
    }

    /** Functions.java:1372-1377, the engine's. */
    public static void displayTeleportBubble(Player player, int x, int y, boolean teleGrab) {
        new fastrsc.server.player.Walking(player.getWorld().engine()).teleportBubble(player.engine(), x, y, teleGrab);
    }

    /** Functions.java:1471-1473. */
    public static int random(Script script, int low, int high) {
        return DataConversions.random(script, low, high);
    }

    /** Functions.java:1539-1542. */
    public static void closeCupboard(GameObject obj, Player player, int cupboardID) {
        changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), cupboardID, obj.getDirection(), obj.getType()));
        player.message("You close the cupboard");
    }

    /** Functions.java:1544-1547. */
    public static void openCupboard(GameObject obj, Player player, int cupboardID) {
        changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), cupboardID, obj.getDirection(), obj.getType()));
        player.message("You open the cupboard");
    }

    /** Functions.java:1549-1554. */
    public static void closeGenericObject(GameObject obj, Player player, int objectID, String... messages) {
        changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), objectID, obj.getDirection(), obj.getType()));
        for (String message : messages) {
            player.message(message);
        }
    }

    /** Functions.java:1556-1561: the object swapped for its open one, then the lines. */
    public static void openGenericObject(GameObject obj, Player player, int objectID, String... messages) {
        changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), objectID, obj.getDirection(), obj.getType()));
        for (String message : messages) {
            player.message(message);
        }
    }

    /**
     * Functions.java:1563-1615: through a tent's door by its direction, from either side; a diagonal door
     * from its front or back tiles. Any other tile goes nowhere.
     */
    public static void doTentDoor(GameObject object, Player player) {
        if (object.getDirection() == 0) {
            if (object.getLocation().equals(player.getLocation())) {
                teleport(player, object.getX(), object.getY() - 1);
            } else {
                teleport(player, object.getX(), object.getY());
            }
        }
        if (object.getDirection() == 1) {
            if (object.getLocation().equals(player.getLocation())) {
                teleport(player, object.getX() - 1, object.getY());
            } else {
                teleport(player, object.getX(), object.getY());
            }
        }
        if (object.getDirection() == 2) {
            if (object.getX() == player.getX() && object.getY() == player.getY() + 1) {
                teleport(player, object.getX(), object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() - 1, object.getY());
            } else if (object.getX() == player.getX() && object.getY() == player.getY() - 1) {
                teleport(player, object.getX(), object.getY() - 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() + 1, object.getY());
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY() + 1) {
                teleport(player, object.getX() + 1, object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY() - 1) {
                teleport(player, object.getX() - 1, object.getY() - 1);
            }
        }
        if (object.getDirection() == 3) {
            if (object.getX() == player.getX() && object.getY() == player.getY() - 1) {
                teleport(player, object.getX(), object.getY() - 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() + 1, object.getY());
            } else if (object.getX() == player.getX() && object.getY() == player.getY() + 1) {
                teleport(player, object.getX(), object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() - 1, object.getY());
            }
        }
    }

    /** Functions.java:1691-1693. */
    public static void doDoor(GameObject object, Player player) {
        doDoor(object, player, 11);
    }

    /**
     * Functions.java:1695-1764: the door replaced (or removed for -1), its own put back 3 s later, and the
     * player through it by the door's direction.
     */
    public static void doDoor(GameObject object, Player player, int replaceID) {
        GameObject newObject = new GameObject(object.getWorld(), object.getLocation(), replaceID, object.getDirection(), object.getType());
        if (object.getID() == replaceID) {
            player.message("Nothing interesting happens");
            return;
        }
        if (replaceID == -1) {
            delloc(object);
        } else {
            player.playSound("opendoor");
            changeloc(object, newObject);
        }
        addloc(object.getWorld(), object.getLoc(), 3000);

        if (object.getDirection() == 0) {
            if (object.getLocation().equals(player.getLocation())) {
                teleport(player, object.getX(), object.getY() - 1);
            } else {
                teleport(player, object.getX(), object.getY());
            }
        }
        if (object.getDirection() == 1) {
            if (object.getLocation().equals(player.getLocation())) {
                teleport(player, object.getX() - 1, object.getY());
            } else {
                teleport(player, object.getX(), object.getY());
            }
        }
        if (object.getDirection() == 2) {
            if (object.getX() == player.getX() && object.getY() == player.getY() + 1) {
                teleport(player, object.getX(), object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() - 1, object.getY());
            } else if (object.getX() == player.getX() && object.getY() == player.getY() - 1) {
                teleport(player, object.getX(), object.getY() - 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() + 1, object.getY());
            }
        }
        if (object.getDirection() == 3) {
            if (object.getX() == player.getX() && object.getY() == player.getY() - 1) {
                teleport(player, object.getX(), object.getY() - 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() + 1, object.getY());
            } else if (object.getX() == player.getX() && object.getY() == player.getY() + 1) {
                teleport(player, object.getX(), object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() - 1, object.getY());
            }
        }
    }

    /** Functions.java:1793-1795: the open gate is 181. */
    public static void doGate(Script script, Player player, GameObject object) {
        doGate(script, player, object, 181);
    }

    /** Functions.java:1797-1799. */
    public static void doGate(Script script, Player player, GameObject object, int replaceID) {
        doGate(script, player, object, replaceID, null);
    }

    /**
     * Functions.java:1801-1849: the gate swapped for its open one, the player stepped through by the gate's
     * direction (or to a destination within five tiles), the sprite kept, and after two ticks the gate put
     * back as it was.
     */
    public static void doGate(Script script, Player player, GameObject object, int replaceID, Point destination) {
        player.playSound("opendoor");
        delloc(object);
        addloc(new GameObject(object.getWorld(), object.getLocation(), replaceID, object.getDirection(), object.getType()));
        int dir = object.getDirection();
        int pdir = player.getSprite();
        if (destination != null && Math.abs(player.getX() - destination.getX()) <= 5 && Math.abs(player.getY() - destination.getY()) <= 5) {
            boundaryTeleport(player, Point.location(destination.getX(), destination.getY()));
        } else if (dir == 0) {
            if (player.getX() >= object.getX()) {
                boundaryTeleport(player, Point.location(object.getX() - 1, object.getY()));
            } else {
                boundaryTeleport(player, Point.location(object.getX(), object.getY()));
            }
        } else if (dir == 2) {
            if (player.getY() <= object.getY()) {
                boundaryTeleport(player, Point.location(object.getX(), object.getY() + 1));
            } else {
                boundaryTeleport(player, Point.location(object.getX(), object.getY()));
            }
        } else if (dir == 4) {
            if (player.getX() > object.getX()) {
                boundaryTeleport(player, Point.location(object.getX(), object.getY()));
            } else {
                boundaryTeleport(player, Point.location(object.getX() + 1, object.getY()));
            }
        } else if (dir == 6) {
            if (player.getY() >= object.getY()) {
                boundaryTeleport(player, Point.location(object.getX(), object.getY() - 1));
            } else {
                boundaryTeleport(player, Point.location(object.getX(), object.getY()));
            }
        } else {
            player.message("Failure - Contact an administrator");
        }
        player.setSprite(pdir);
        delay(script, 2);
        addloc(new GameObject(object.getWorld(), object.getLoc()));
    }

    /** Functions.java:1858-1864: each line set on the NPC by an event of its own, not waited on. */
    public static void npcYell(Player player, Npc npc, String... messages) {
        for (String message : messages) {
            if (!message.equalsIgnoreCase("null")) {
                player.getWorld().getServer().getGameEventHandler().submit(
                        () -> npc.getUpdateFlags().setChatMessage(new ChatMessage(npc, message, player)), "NPC Yell");
            }
        }
    }

    /** Functions.java:485-496: the NPC's {@code spawnedFor} attribute names the player. */
    public static Npc addnpc(int id, int x, int y, int time, Player spawnedFor) {
        Npc npc = spawnNpc(spawnedFor.getWorld(), id, x, y, 5);
        npc.setAttribute("spawnedFor", spawnedFor);
        removeNpcAfter(spawnedFor.getWorld(), npc, time, "Spawn Pet NPC Timed");
        return npc;
    }

    /** Functions.java:505-515. */
    public static Npc addnpc(Player player, int id, int x, int y, int radius, int time) {
        Npc npc = spawnNpc(player.getWorld(), id, x, y, radius);
        removeNpcAfter(player.getWorld(), npc, time, "Spawn Radius NPC Timed");
        return npc;
    }

    /**
     * Functions.java:214-247: each key's line in the player's language, no wait. A line starts with its
     * message type's digit, then ";" for plain text or "@" for text ending in a five-character colour code,
     * which goes out as the message's colour string. A bad type is logged and taken as a game message.
     */
    public static void mez(Script script, String... messageKeys) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        for (String messageKey : messageKeys) {
            if (!messageKey.equalsIgnoreCase("null")) {
                String message = player.getMez(messageKey);
                String infoContained = message.substring(1, 2);
                String messageContent = "Cabbage";
                String colorString = null;
                switch (infoContained) {
                    case ";":
                        messageContent = message.substring(2);
                        break;
                    case "@":
                        messageContent = message.substring(2, message.length() - 5);
                        colorString = message.substring(message.length() - 5);
                        break;
                }
                MessageType messageType = MessageType.GAME;
                try {
                    messageType = MessageType.lookup(Integer.parseInt(message.substring(0, 1)));
                } catch (NumberFormatException ex) {
                    player.getWorld().log("Bad message type in mez: \"" + message + "\";; player language locale: "
                            + player.getPreferredLanguage().getLocaleName());
                }
                if (null == messageType) {
                    messageType = MessageType.GAME;
                }
                ActionSender.sendMessage(player, null, messageType, messageContent, 0, colorString);
            }
        }
    }

    /** Functions.java:469-471. */
    public static void addobject(int id, int amount, int x, int y, Player player) {
        player.getWorld().registerItem(new GroundItem(player.getWorld(), id, x, y, amount, player));
    }

    /** Functions.java:481-483. */
    public static void addobject(World world, int id, int amount, int x, int y) {
        world.registerItem(new GroundItem(world, id, x, y, amount, (Player) null));
    }

    /** Functions.java:529-531. */
    public static void addloc(GameObject o) {
        o.getWorld().registerGameObject(o);
    }

    /** Functions.java:533-535: the delayed spawn is itself queued, as an immediate event. */
    public static void addloc(World world, GameObjectLoc loc, int time) {
        world.getServer().getGameEventHandler().submit(() -> world.delayedSpawnObject(loc, time), "Delayed Add Game Object");
    }

    /** Functions.java:537-539. */
    public static void teleport(Player player, int x, int y) {
        player.teleport(x, y);
    }

    /** Functions.java:587-589. */
    public static void changeloc(GameObject o, GameObject newObject) {
        o.getWorld().replaceGameObject(o, newObject);
    }

    /** Functions.java:598-600. */
    public static void delloc(GameObject o) {
        o.getWorld().unregisterGameObject(o);
    }

    /** Functions.java:629-649: as the other, for any of the ids. */
    public static Npc ifnearvisnpc(Script script, Player player, int radius, int... npcId) {
        ScriptContext scriptContext = script.getScriptContext();
        Iterable<Npc> npcsInView = player.getViewArea().getNpcsInView();
        Npc closestNpc = null;
        for (int next = 0; next < radius; next++) {
            for (Npc n : npcsInView) {
                for (int na : npcId) {
                    if (n.getID() == na && n.withinRange(player.getLocation(), next) && !n.isBusy()) {
                        closestNpc = n;
                    }
                }
            }
        }
        if (closestNpc != null) {
            scriptContext.setInteractingNpc(closestNpc);
        }
        return closestNpc;
    }

    /** Functions.java:688-691. */
    public static void delnpc(Npc n, boolean shouldRespawn) {
        n.setShouldRespawn(shouldRespawn);
        n.remove();
    }

    /** Functions.java:727-729. */
    public static boolean ifbank(Player player, int item) {
        return player.getBank().hasItemId(item);
    }

    /** Functions.java:731-733. */
    public static boolean ifbankorheld(Player player, int id) {
        return ifbank(player, id) || ifheld(player, id);
    }

    /**
     * Functions.java:739-866: the PIN entered. A custom client gets the keypad and the poll waits a tick at a time for the
     * entry the interface packet leaves in {@code bank_pin_entered} ("cancel" closes the keypad, null); any other client
     * picks each digit from five-option menus, with the banker's lines when there is a banker. Null when cancelled.
     */
    private static String showbankpin(Script script, Player player, Npc n) {
        String enteredPin = null;
        if (player.isUsingCustomClient()) {
            ActionSender.sendBankPinInterface(player);
            player.setAttribute("bank_pin_entered", "");
            while (true) {
                enteredPin = player.getAttribute("bank_pin_entered", "");
                // A reference comparison, as upstream's: the literal set above is the one string that waits.
                if (enteredPin != "") {
                    break;
                }
                delay(script);
            }
            if (enteredPin.equals("cancel")) {
                ActionSender.sendCloseBankPinInterface(player);
                return null;
            }
        } else {
            if (n != null) {
                npcsay(script, player, n, "whisper in my ear the bank pin, ok?");
            } else {
                player.playerServerMessage(MessageType.QUEST, "Please enter your Bank PIN");
            }
            enteredPin = "";
            int pinNum = 0;
            boolean bankerIsAnnoyed = false;
            for (int i = 0; i < 4; i++) {
                boolean playerSatisfied = false;
                while (!playerSatisfied) {
                    if (n != null) {
                        if (!bankerIsAnnoyed) {
                            switch (enteredPin.length()) {
                                case 0 -> npcsay(script, player, n, "first number?");
                                case 1 -> npcsay(script, player, n, "ok, second number?");
                                case 2 -> npcsay(script, player, n, "third number?");
                                case 3 -> npcsay(script, player, n, "aaand final number?");
                                default -> {
                                    npcsay(script, player, n, "all mathematical reason has failed.");
                                    npcsay(script, player, n, "goodbye.");
                                    return null;
                                }
                            }
                        } else {
                            switch (enteredPin.length()) {
                                case 0 -> npcsay(script, player, n, "what's the first number, then?");
                                case 1 -> npcsay(script, player, n, "what was the second number?");
                                case 2 -> npcsay(script, player, n, "third number?");
                                case 3 -> npcsay(script, player, n, "final number.");
                                default -> {
                                    npcsay(script, player, n, "all mathematical reason has failed.");
                                    npcsay(script, player, n, "goodbye.");
                                    return null;
                                }
                            }
                            bankerIsAnnoyed = false;
                        }
                    }
                    pinNum = multi(script, player, "1 (one)", "2 (two)", "3 (three)", "4 (four)", "-- more --");
                    if (pinNum == -1) {
                        return null;
                    }
                    if (pinNum == 4) {
                        pinNum = multi(script, player, "5 (five)", "6 (six)", "7 (seven)", "8 (eight)", "-- more --");
                        if (pinNum == -1) {
                            return null;
                        }
                        if (pinNum == 4) {
                            pinNum = multi(script, player, "9 (nine)", "0 (zero)", "cycle back to 1", "please cancel", "i love you");
                            if (pinNum == -1) {
                                return null;
                            }
                            switch (pinNum) {
                                case 0 -> {
                                    pinNum = 9;
                                    playerSatisfied = true;
                                }
                                case 1 -> {
                                    pinNum = 0;
                                    playerSatisfied = true;
                                }
                                case 2 -> {
                                    if (n != null) {
                                        npcsay(script, player, n, "ok no big deal, all good");
                                        bankerIsAnnoyed = true;
                                    }
                                    continue;
                                }
                                case 3 -> {
                                    player.resetMenuHandler();
                                    return null;
                                }
                                case 4 -> {
                                    if (n != null) {
                                        npcsay(script, player, n, "@red@*blushes*");
                                    } else {
                                        player.playerServerMessage(MessageType.QUEST, "You call out your love to the void, but no one answers.");
                                    }
                                    return null;
                                }
                                default -> {}
                            }
                        } else {
                            pinNum += 5;
                            playerSatisfied = true;
                        }
                    } else {
                        pinNum += 1;
                        playerSatisfied = true;
                    }
                }
                if (pinNum < 0 || pinNum > 9) {
                    return null;
                }
                enteredPin += String.format("%d", pinNum);
            }
        }
        return enteredPin;
    }

    /** {@code new BankPinChangeRequest(...)} on the login executor, then a tick at a time until it is processed (Functions.java:884-889). */
    private static void changeBankPin(Script script, Player player, String oldPin, String newPin) {
        fastrsc.server.login.GenericRequest request = player.getWorld().engine().bankPins.changeBankPin(player.engine(), oldPin, newPin);
        while (!request.processed()) {
            delay(script);
        }
    }

    /** Functions.java:868-892. */
    @CheckResult
    public static boolean removebankpin(Script script, Player player, Npc n) {
        if (!player.getCache().hasKey("bank_pin")) {
            player.playerServerMessage(MessageType.QUEST, "You do not have a bank pin to remove");
            return false;
        }
        String oldPin = showbankpin(script, player, n);
        if (oldPin == null) {
            player.playerServerMessage(MessageType.QUEST, "You have cancelled removing your bank pin");
            return false;
        }
        changeBankPin(script, player, oldPin, null);
        return true;
    }

    /** Functions.java:894-918. */
    @CheckResult
    public static boolean setbankpin(Script script, Player player, Npc n) {
        if (player.getCache().hasKey("bank_pin")) {
            player.playerServerMessage(MessageType.QUEST, "You already have a bank pin");
            return false;
        }
        String newPin = showbankpin(script, player, n);
        if (newPin == null) {
            player.playerServerMessage(MessageType.QUEST, "You have cancelled creating your bank pin");
            return false;
        }
        changeBankPin(script, player, null, newPin);
        return true;
    }

    /** Functions.java:920-956. */
    @CheckResult
    public static boolean changebankpin(Script script, Player player, Npc n) {
        if (!player.getCache().hasKey("bank_pin")) {
            player.playerServerMessage(MessageType.QUEST, "You do not have a bank pin to change");
            return false;
        }
        String oldPin = showbankpin(script, player, n);
        if (oldPin == null) {
            player.playerServerMessage(MessageType.QUEST, "You have cancelled changing your bankpin");
            return false;
        }
        if (!player.isUsingCustomClient()) {
            npcsay(script, player, n, "ok now the new one.");
        }
        String newPin = showbankpin(script, player, n);
        if (newPin == null) {
            player.playerServerMessage(MessageType.QUEST, "You have cancelled changing your bankpin");
            return false;
        }
        changeBankPin(script, player, oldPin, newPin);
        return true;
    }

    /**
     * Functions.java:988-1080: a player with no bank PIN asks never to hear of one; a banker not concerned agrees at once
     * (792 stored), one concerned asks why first and stores the answer's index. The opt-out's result is the key's
     * presence.
     */
    @CheckResult
    public static boolean bankpinoptout(Script script, Player player, Npc n, boolean concerned) {
        say(script, player, n, "Can you please never mention bank pins to me again?");
        if (!player.getCache().hasKey("bank_pin")) {
            if (!concerned) {
                npcsay(script, player, n, "Gladly.");
                player.getCache().store("bankpin_optout", 792);
                if (player.getBankPinOptOut()) {
                    npcsay(script, player, n, "I won't even mention that bank pins are a concept I know about.",
                        "If some of your items go missing,",
                        "please note that we do not insure your items against loss.",
                        "If you change your mind about bank pins in the future, use a key on me.");
                    say(script, player, n, "Any key in particular?");
                    npcsay(script, player, n, "No, just any key will work.",
                        "And I'll set you back up with the latest in inauthentic bank security.");
                } else {
                    npcsay(script, player, n, "yo it failed try again...");
                }
                return player.getBankPinOptOut();
            }
            npcsay(script, player, n, "Err, are you sure?");
            if (player.isUsingCustomClient()) {
                npcsay(script, player, n, "With that inauthentic custom client you're using, they're not even that annoying!");
                if (player.getClientLimitations().isAndroidClient) {
                    say(script, player, n, "yea, but I don't really have a choice to use a more authentic client right now on Android...");
                    npcsay(script, player, n, "Fair enough. Maybe in the future that'll change.");
                } else {
                    say(script, player, n, "this is just the client I like please don't make fun of me");
                    npcsay(script, player, n, "okay, it's just, have you seen the new launcher?");
                    npcsay(script, player, n, "there are so many better options now!");
                    npcsay(script, player, n, "WinRune, RSC+, web client...");
                    npcsay(script, player, n, "If a more authentic experience is what you're going for,");
                    npcsay(script, player, n, "you should really consider using one of those instead.");
                    delay(script, 3);
                    say(script, player, n, "okay maybe. but, the bank pin?");
                    npcsay(script, player, n, "Right");
                }
                npcsay(script, player, n, "So you're sure you want me to stop even mentioning that enhanced security option?");
            } else {
                npcsay(script, player, n, "You want me to stop even mentioning that enhanced security option?");
            }
            int reallyOptOut = multi(script, player, n, "Yes, it's inauthentic.",
                "Yes, I don't think there's really any risk of being hacked.",
                "Yes, I already have a really secure password.",
                "No, actually, I shouldn't disable it...");
            switch (reallyOptOut) {
                case 0:
                case 1:
                case 2:
                    npcsay(script, player, n, "Understandable.");
                    player.getCache().store("bankpin_optout", reallyOptOut);
                    if (player.getBankPinOptOut()) {
                        if (reallyOptOut == 1) {
                            npcsay(script, player, n, "but, it could happen you know");
                            npcsay(script, player, n, "Even in a tight-knit small community like this one.",
                                "Regardless,");
                        } else if (reallyOptOut == 2) {
                            npcsay(script, player, n, "I mean, maybe you do",
                                "but even with a long password,",
                                "you could still be keylogged or hacked some other way.",
                                "Regardless,");
                        }
                        npcsay(script, player, n, "I won't even mention that bank pins are a concept I know about then.",
                            "If some of your items go missing,",
                            "please note that we do not insure your items against loss.",
                            "If you change your mind about bank pins in the future, use a key on me.");
                        say(script, player, n, "Any key in particular?");
                        npcsay(script, player, n, "No, just any key will work.",
                            "And I'll set you back up with the latest in inauthentic bank security.");
                        return player.getBankPinOptOut();
                    } else {
                        npcsay(script, player, n, "Yep, really and totally completely understandable.",
                            "However, uhm, please try again ok?",
                            "I've err,... dropped my hearing aide or something...");
                    }
                    return player.getBankPinOptOut();
                case 3:
                    npcsay(script, player, n, "I knew you had good common sense!");
                    npcsay(script, player, n, "We're very glad at the Bank of Runescape to offer this enhanced security feature to you.");
                    return player.getBankPinOptOut();
                default:
                    return player.getBankPinOptOut();
            }
        } else {
            npcsay(script, player, n, "Err, maybe, but you'll need to remove your existing bank pin first.");
            return player.getBankPinOptOut();
        }
    }

    /** Functions.java:1281-1286: the quest's experience scales with the stat's level. */
    public static void incStat(Player player, Integer skillId, Integer baseXP, Integer varXP, Boolean useFatigue) {
        if (!skillId.equals(Skill.NONE.id()) && baseXP > 0 && varXP >= 0) {
            player.incQuestExp(skillId, player.getSkills().getMaxStat(skillId) * varXP + baseXP, useFatigue);
        }
    }

    /** Functions.java:1305-1313: any of the stages, every one tested. */
    public static boolean atQuestStages(Player player, QuestInterface quest, int... stage) {
        boolean flag = false;
        for (int s : stage) {
            if (atQuestStage(player, quest, s)) {
                flag = true;
            }
        }
        return flag;
    }

    /** Functions.java:1323-1331. */
    public static boolean atQuestStages(Player player, int qID, int... stage) {
        boolean flag = false;
        for (int s : stage) {
            if (atQuestStage(player, qID, s)) {
                flag = true;
            }
        }
        return flag;
    }

    /** Functions.java:1341-1343. */
    public static boolean atQuestStage(Player player, int qID, int stage) {
        return getQuestStage(player, qID) == stage;
    }

    /** Functions.java:1348-1350. */
    public static boolean atQuestStage(Player player, QuestInterface quest, int stage) {
        return getQuestStage(player, quest) == stage;
    }

    /** Functions.java:1368-1370. */
    public static void setCurrentLevel(Player player, int skill, int level) {
        player.getSkills().setLevel(skill, level, true, false);
    }

    /**
     * Functions.java:1461-1465: an NPC on the player's tile steps off it ({@code Npc.moveToAdjacentTile},
     * Npc.java:920-942, the engine's through {@code GameWorld.npcMoveToAdjacentTile}).
     */
    public static void npcWalkFromPlayer(Player player, Npc n) {
        if (player.getLocation().equals(n.getLocation())) {
            n.getWorld().engine().npcMoveToAdjacentTile.accept(n.engine());
        }
    }

    /** Functions.java:1467-1469: through the quest's reward, which may wait. */
    public static void completeQuest(Script script, Player player, QuestInterface quest) {
        player.sendQuestComplete(script, quest.getQuestId());
    }

    /** Functions.java:1475-1483: a drop, never a world spawn, unregistered by a {@code SingleEvent} after {@code time} ms. */
    public static void createGroundItemDelayedRemove(GroundItem i, int time) {
        if (i.getLoc() == null) {
            long ticks = (long) Math.ceil((double) time / i.getWorld().engine().gameTick);
            i.getWorld().engine().events.add(new fastrsc.server.event.WorldEvent("Spawn Ground Item Timed", ticks,
                    () -> i.getWorld().unregisterItem(i)));
        }
    }

    /** Functions.java:1492-1494. */
    public static boolean isObject(GameObject obj, int i) {
        return obj.getID() == i;
    }

    /** Functions.java:1503-1505. */
    public static int getQuestStage(Player player, QuestInterface quest) {
        return player.getQuestStage(quest);
    }

    /** Functions.java:1521-1523. */
    public static void setQuestStage(Player player, QuestInterface quest, int stage) {
        player.updateQuestStage(quest, stage);
    }

    /** Functions.java:1525-1529: the open chest now, the closed one back after the delay in milliseconds. */
    public static void openChest(GameObject obj, int delay, int chestID) {
        GameObject chest = new GameObject(obj.getWorld(), obj.getLocation(), chestID, obj.getDirection(), obj.getType());
        changeloc(obj, chest);
        addloc(obj.getWorld(), obj.getLoc(), delay);
    }

    /** Functions.java:1531-1537: chest 339, back after three ticks. */
    public static void openChest(GameObject obj) {
        openChest(obj, obj.getConfig().GAME_TICK * 3, 339);
    }

    /**
     * Functions.java:1617-1685: the odd-looking walls. With {@code removeObject}, the wall goes (or becomes
     * {@code replaceID}) and comes back after {@code delay}, unless it is that id already; then through it by
     * its direction, as {@link #doTentDoor} but for a diagonal wall's further two tiles.
     */
    public static void doWallMovePlayer(GameObject object, Player player, int replaceID, int delay, boolean removeObject) {
        if (removeObject) {
            GameObject newObject = new GameObject(object.getWorld(), object.getLocation(), replaceID, object.getDirection(), object.getType());
            if (object.getID() == replaceID) {
                player.message("Nothing interesting happens");
                return;
            }
            if (replaceID == -1) {
                delloc(object);
            } else {
                changeloc(object, newObject);
            }
            addloc(object.getWorld(), object.getLoc(), delay);
        }
        if (object.getDirection() == 0) {
            if (object.getLocation().equals(player.getLocation())) {
                teleport(player, object.getX(), object.getY() - 1);
            } else {
                teleport(player, object.getX(), object.getY());
            }
        }
        if (object.getDirection() == 1) {
            if (object.getLocation().equals(player.getLocation())) {
                teleport(player, object.getX() - 1, object.getY());
            } else {
                teleport(player, object.getX(), object.getY());
            }
        }
        if (object.getDirection() == 2) {
            if (object.getX() == player.getX() && object.getY() == player.getY() + 1) {
                teleport(player, object.getX(), object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() - 1, object.getY());
            } else if (object.getX() == player.getX() && object.getY() == player.getY() - 1) {
                teleport(player, object.getX(), object.getY() - 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() + 1, object.getY());
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY() + 1) {
                teleport(player, object.getX() + 1, object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY() - 1) {
                teleport(player, object.getX() - 1, object.getY() - 1);
            }
        }
        if (object.getDirection() == 3) {
            if (object.getX() == player.getX() && object.getY() == player.getY() - 1) {
                teleport(player, object.getX(), object.getY() - 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() + 1, object.getY());
            } else if (object.getX() == player.getX() && object.getY() == player.getY() + 1) {
                teleport(player, object.getX(), object.getY() + 1);
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY()) {
                teleport(player, object.getX() - 1, object.getY());
            } else if (object.getX() == player.getX() - 1 && object.getY() == player.getY() + 1) {
                teleport(player, object.getX() - 1, object.getY() + 1);
            } else if (object.getX() == player.getX() + 1 && object.getY() == player.getY() - 1) {
                teleport(player, object.getX() + 1, object.getY() - 1);
            }
        }
    }

    /** Functions.java:1870-1872. */
    public static void resetGnomeBartending(Player player) {
        player.getCache().remove("cocktail_recipe");
    }

    /** Functions.java:1874-1876: a step through, not a teleport. */
    public static void boundaryTeleport(Player player, Point location) {
        player.setLocation(location);
    }

    /**
     * Functions.java:396-404: the current level up by the constant and a percent of itself, capped at the
     * same boost of the maximum; the percents truncate.
     */
    public static void addstat(Player player, int statId, int constant, int percent) {
        int maxStat = player.getSkills().getMaxStat(statId);
        int currentLevel = player.getSkills().getLevel(statId);
        int maxBoost = maxStat + constant + (int) ((maxStat * percent) / 100.0);
        int newLevel = currentLevel + constant + (int) ((currentLevel * percent) / 100.0);
        if (newLevel > maxBoost) {
            newLevel = maxBoost;
        }
        player.getSkills().setLevel(statId, newLevel, true, false);
    }

    /** Functions.java:412-425: hits taken as damage, with its splat; any other stat set down, floored at 0. */
    public static void substat(Player player, int statId, int constant, int percent) {
        int currentLevel = player.getSkills().getLevel(statId);
        int damage = constant + (int) ((currentLevel * percent) / 100.0);
        if (statId == Skill.HITS.id()) {
            player.damage(damage);
            return;
        }
        int newLevel = currentLevel - damage;
        player.getSkills().setLevel(statId, newLevel, true, false);
    }

    /**
     * Functions.java:433-442: up by the constant and a percent of the maximum (of the current level with
     * {@code HEALSTAT_ON_CURRENT_STAT}), never past the maximum; a raised stat is brought down to it.
     */
    public static void healstat(Player player, int statId, int constant, int percent) {
        int currentLevel = player.getSkills().getLevel(statId);
        int levelToScalePotionEffect = player.getConfig().HEALSTAT_ON_CURRENT_STAT ? currentLevel : player.getSkills().getMaxStat(statId);
        int newLevel = currentLevel + constant + (int) ((levelToScalePotionEffect * percent) / 100.0);
        player.getSkills().setLevel(statId, Math.min(newLevel, player.getSkills().getMaxStat(statId)), true, false);
    }

    /** Functions.java:448-450. */
    public static boolean isstatup(Mob mob, int statId) {
        return mob.getSkills().getLevel(statId) > mob.getSkills().getMaxStat(statId);
    }

    /** Functions.java:1126-1128. */
    public static void updatebatchlocation(Script script, Point location) {
        fastrsc.server.player.Batch batch = sniffBatchFromCurrentThread(script);
        if (batch != null) {
            batch.setLocation(location.getX(), location.getY());
        }
    }

    /** Functions.java:1158-1180: two arrays of one component type, end to end. */
    public static <T> T concat(T array1, T array2) {
        if (!array1.getClass().isArray() || !array2.getClass().isArray()) {
            throw new IllegalArgumentException("Only arrays are accepted.");
        }
        Class<?> compType1 = array1.getClass().getComponentType();
        Class<?> compType2 = array2.getClass().getComponentType();
        if (!compType1.equals(compType2)) {
            throw new IllegalArgumentException("Two arrays have different types.");
        }
        int len1 = java.lang.reflect.Array.getLength(array1);
        int len2 = java.lang.reflect.Array.getLength(array2);
        @SuppressWarnings("unchecked")
        T result = (T) java.lang.reflect.Array.newInstance(compType1, len1 + len2);
        System.arraycopy(array1, 0, result, 0, len1);
        System.arraycopy(array2, 0, result, len1, len2);
        return result;
    }

    /** Functions.java:1265-1267: the client knows the item. */
    public static boolean canReceive(Player player, Item item) {
        return player.getClientLimitations().maxItemId >= item.getCatalogId();
    }

    /** Functions.java:1510-1512. */
    public static int getQuestStage(Player player, int questID) {
        return player.getQuestStage(questID);
    }
}
