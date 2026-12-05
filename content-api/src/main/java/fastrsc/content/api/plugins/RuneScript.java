package fastrsc.content.api.plugins;

import fastrsc.content.api.model.MenuOptionListener;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.player.ScriptContext;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.runtime.Script;
import fastrsc.content.api.model.Shop;

/**
 * Upstream's {@code RuneScript} (com/openrsc/server/plugins/RuneScript.java), as ported content reaches
 * it: the helpers act on the task's context player and its NPC. A stub throws until it is built.
 */
public class RuneScript {

    /** RuneScript.java:124-130. */
    public static void delay(Script script, int ticks) {
        script.pause(ticks);
    }

    /** RuneScript.java:213-231: the NPC is looked up again before each line. */
    public static void mes(Script script, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        for (String message : messages) {
            if (!message.equalsIgnoreCase("null")) {
                Npc npc = scriptContext.getInteractingNpc();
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

    /** RuneScript.java:239-254. */
    public static void say(Script script, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        Npc npc = scriptContext.getInteractingNpc();
        if (npc != null && !player.inCombat()) {
            NpcInteraction.setInteractions(npc, player, NpcInteraction.NPC_TALK_TO);
        }
        for (String message : messages) {
            if (Functions.deliverMessage(player, npc, message)) return;
            delay(script, Functions.normalizeTicks(Functions.calcDelay(message), player.getConfig().GAME_TICK));
        }
    }

    /** RuneScript.java:263-265. */
    public static int multi(Script script, String... options) {
        return multi(script, true, options);
    }

    /**
     * RuneScript.java:277-333, Functions.multi's loop over the context's NPC. The reference times the
     * menu on the tick clock (reference RuneScript.java:286).
     */
    public static int multi(Script script, boolean sendToClient, String... options) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) return -1;
        Npc npc = scriptContext.getInteractingNpc();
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
                    if (sendToClient)
                        say(script, options[player.getOption()]);
                }
                return player.getOption();
            } else if (Functions.multiMenuNeedsCancel(start, player, npc)) {
                player.resetMenuHandler();
                return -1;
            }
            delay(script, 1);
        }
        player.releaseUnderAttack();
        return -1;
    }

    /** RuneScript.java:13-15. */
    static final int VAR_MAX = 127;
    static final int VAR_MIN = 0;

    /** RuneScript.java:628-639: a variable holds 0 to 127. */
    public static void setvar(Script script, String variable, int value) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;

        if (value < VAR_MIN || value > VAR_MAX) {
            throw new IllegalArgumentException(String.format("Value must be %d-%d", VAR_MIN, VAR_MAX));
        }

        player.getCache().set(variable, value);
    }

    /** RuneScript.java:756-760. */
    public static void setcoord(Script script, Point coordinate) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        scriptContext.setInteractingCoordinate(coordinate);
    }

    /** RuneScript.java:765-773. */
    public static void playercoord(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;

        scriptContext.setInteractingCoordinate(player.getLocation());
    }

    /** RuneScript.java:781-792: the player's, at the active coordinate, for {@code time} ticks. */
    public static void addobject(Script script, int object, int count, int time) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        Point interactingCoordinate = scriptContext.getInteractingCoordinate();
        if (interactingCoordinate == null) return;

        player.getWorld().registerItem(
            new fastrsc.content.api.model.entity.GroundItem(player.getWorld(), object, interactingCoordinate.getX(), interactingCoordinate.getY(), count, player),
            player.getConfig().GAME_TICK * time);
    }

    /**
     * RuneScript.java:871-885: one at a time where the item does not stack; what a full pack cannot take drops at the
     * player's feet (Inventory.java:154-164).
     */
    public static void give(Script script, int object, int count) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) {
            return;
        }
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return;
        }
        Item item = new Item(object, count);
        if (!item.getDef(player.getWorld()).isStackable() && count > 1) {
            for (int i = 0; i < count; i++) {
                var _ = player.getCarriedItems().getInventory().add(new Item(object, 1));
            }
        } else {
            var _ = player.getCarriedItems().getInventory().add(item);
        }
    }

    /**
     * RuneScript.java:893-912: a stack at once, else one at a time. What is not held is not taken, and nothing says so:
     * a caller that must know tests first, as upstream's must.
     */
    public static void remove(Script script, int object, int count) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) {
            return;
        }
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return;
        }
        Item itemToRemove = new Item(object, count);
        if (itemToRemove.getDef(player.getWorld()).isStackable()) {
            var _ = player.getCarriedItems().remove(itemToRemove);
        } else {
            for (int i = 0; i < count; i++) {
                var _ = player.getCarriedItems().remove(new Item(object));
            }
        }
    }

    /** RuneScript.java:919-929. */
    public static boolean ifworn(Script script, int object) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return false;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return false;

        boolean isWorn = player.getCarriedItems().getEquipment().hasCatalogID(object);
        scriptContext.setExecutionFlag(isWorn);
        return isWorn;
    }

    /** RuneScript.java:936-945: at least that many un-noted in the inventory, the answer kept as the script's flag. */
    public static boolean ifheld(Script script, int object, int count) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) {
            return false;
        }
        Player player = scriptContext.getContextPlayer();
        if (player == null) {
            return false;
        }
        boolean isHeld = player.getCarriedItems().getInventory().countId(object) >= count;
        scriptContext.setExecutionFlag(isHeld);
        return isHeld;
    }

    /** RuneScript.java:1234-1256: the first NPC of the id in view that is not busy becomes the interaction. */
    public static boolean ifnearnpc(Script script, int npc) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return false;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return false;

        Iterable<Npc> npcsInView = player.getViewArea().getNpcsInView();
        for (Npc npcInView : npcsInView) {
            boolean isNpc = npcInView.getID() == npc;
            boolean npcIsBusy = npcInView.isBusy();
            if (isNpc && !npcIsBusy) {
                scriptContext.setInteractingNpc(npcInView);
                scriptContext.setExecutionFlag(true);
                return true;
            }
        }

        scriptContext.setExecutionFlag(false);
        return false;
    }

    /**
     * RuneScript.java:1266-1291: as {@link #ifnearnpc}, within 8 tiles and reachable ({@code Mob.canReach},
     * Mob.java:282-291, the engine's).
     */
    public static boolean ifnearvisnpc(Script script, int npc) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return false;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return false;

        Iterable<Npc> npcsInView = player.getViewArea().getNpcsInView();
        for (Npc npcInView : npcsInView) {
            boolean isNpc = npcInView.getID() == npc;
            boolean isInRange = npcInView.withinRange(player, 8);
            boolean isReachable = player.getWorld().handlers().actions().movement.reach.canReach(player.engine(), npcInView.engineMob());
            boolean npcIsBusy = npcInView.isBusy();
            if (isNpc && isInRange && isReachable && !npcIsBusy) {
                scriptContext.setInteractingNpc(npcInView);
                scriptContext.setExecutionFlag(true);
                return true;
            }
        }

        scriptContext.setExecutionFlag(false);
        return false;
    }

    /** RuneScript.java:1299-1323: "null" says nothing but still waits. */
    public static void npcsay(Script script, String... messages) {
        ScriptContext scriptContext = script.getScriptContext();
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        Npc npc = scriptContext.getInteractingNpc();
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
            delay(script, Functions.normalizeTicks(Functions.calcDelay(message), player.getConfig().GAME_TICK));
        }
    }

    /** RuneScript.java:78-82: a flag upstream never reads. */
    public static void nodefault(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        scriptContext.setShouldBlockDefault(true);
    }

    /** RuneScript.java:89-98. */
    public static void openshop(Script script, Shop shop) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;

        player.setAccessingShop(shop);
        ActionSender.showShop(player, shop);
    }

    /** RuneScript.java:373-387: a floor down as {@code Formulae.getNewY} has it (ground to the third), never below 0. */
    public static void changeleveldown(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;

        int newY = fastrsc.content.api.util.rsc.Formulae.getNewY(player.getY(), false);
        if (newY < 0) {
            return;
        }
        player.teleport(player.getX(), newY);
    }

    /** RuneScript.java:514-524: the current level. */
    public static boolean ifstatabove(Script script, int statId, int value) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return false;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return false;

        boolean isStatAbove = player.getSkills().getLevel(statId) > value;
        scriptContext.setExecutionFlag(isStatAbove);
        return isStatAbove;
    }

    /** RuneScript.java:578-588. */
    public static boolean ifvar(Script script, String variable, int value) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return false;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return false;

        boolean isVar = player.getCache().getInt(variable) == value;
        scriptContext.setExecutionFlag(isVar);
        return isVar;
    }

    /**
     * RuneScript.java:798-809: at the active coordinate, in the default box ({@code new Npc(world, id, x, y)},
     * Npc.java:96-98), never to respawn.
     */
    public static void addnpc(Script script, int npc) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        Point interactingCoordinate = scriptContext.getInteractingCoordinate();
        if (interactingCoordinate == null) return;

        Functions.spawnNpc(player.getWorld(), npc, interactingCoordinate.getX(), interactingCoordinate.getY(), 5);
    }

    /** RuneScript.java:847-856: to the active coordinate. */
    public static void teleport(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        Point interactingCoordinate = scriptContext.getInteractingCoordinate();
        if (interactingCoordinate == null) return;

        player.teleport(interactingCoordinate.getX(), interactingCoordinate.getY());
    }

    /** RuneScript.java:1363-1372. */
    public static void npcattack(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Player player = scriptContext.getContextPlayer();
        if (player == null) return;
        Npc npc = scriptContext.getInteractingNpc();
        if (npc == null) return;

        npc.startCombat(player);
    }

    /** RuneScript.java:1479-1487: removed, never to respawn. */
    public static void delnpc(Script script) {
        ScriptContext scriptContext = script.getScriptContext();
        if (scriptContext == null) return;
        Npc npc = scriptContext.getInteractingNpc();
        if (npc == null) return;

        npc.setShouldRespawn(false);
        npc.remove();
    }

    /** RuneScript.java:170-176: one draw of 1 to 255 on the plugin's stream; 0 never, 255 and up always. */
    public static boolean ifrandom(Script script, int probability) {
        ScriptContext scriptContext = script.getScriptContext();

        boolean isRandom = probability >= fastrsc.content.api.util.rsc.DataConversions.random(script, 1, 255);
        scriptContext.setExecutionFlag(isRandom);
        return isRandom;
    }
}
