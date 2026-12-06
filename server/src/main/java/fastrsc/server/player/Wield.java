package fastrsc.server.player;

import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntFunction;

/**
 * The rules of putting an item on, read off what a character holds rather than off a player in play: who may wear it
 * ({@code Equipment.ableToEquip}), what it takes off ({@code Item.wieldingAffectsItem}), and the form-fitting chainmail
 * swap. A player's own equip reads them through {@link Items}; a staff equip of a stored character
 * ({@link fastrsc.server.staff.StoredEdits}) reads the same.
 */
public final class Wield {

    /** What the rules read of the character. */
    public interface Wearer {
        int maxLevel(int skill);

        int questStage(int quest);

        boolean male();

        int ironMan();

        /** {@code Equipment.hasEquipped}: the item worn, in the equipment tab or wielded in the inventory. */
        boolean wearing(int id);
    }

    /** {@code Equipment.chainBodyIds} and {@code chainTopIds}, pair by pair (Equipment.java:23-42). */
    private static final int[] CHAIN_BODY = {113, 7, 114, 431, 115, 116, 400, 1368};
    private static final int[] CHAIN_TOP = {1530, 1531, 1532, 1533, 1534, 1535, 1536, 1537};

    private final Definitions defs;
    private final ServerConfig config;
    private final IntFunction<String> skillName;

    /** @param skillName a skill's short name, as the refusal names it */
    public Wield(Definitions defs, ServerConfig config, IntFunction<String> skillName) {
        this.defs = defs;
        this.config = config;
        this.skillName = skillName;
    }

    public ItemDef def(int id) {
        return defs.item(id);
    }

    /** Whether the realm has the equipment tab. */
    public boolean tab() {
        return config.custom().wantEquipmentTab();
    }

    /** Whether the realm's items of members only may be worn: {@code ItemEquip.process} (ItemEquip.java:66-69). */
    public boolean membersRefused(ItemDef d) {
        return !config.game().memberWorld() && d.isMembersOnly();
    }

    /** The refusal of an item no container of the realm may hold, live or stored. */
    public static final String UNKNOWN_ITEM = "no such item on this realm";

    /**
     * The level half of the login's check of what is worn ({@code Player.checkEquipment}, {@code checkEquipment2},
     * Player.java:1047-1171): the item's own requirement on the max levels, and the spear, throwing knife, Staff of Iban and
     * battlestaff one, which the equipment-tab check reads on agility and the inventory one on attack (Player.java:1064-1078,
     * :1141-1153); a poisoned dart, knife or spear passes unless the strict checks say not. Where it fails, the login takes
     * the item off.
     */
    public static boolean meetsLoginLevels(ServerConfig config, ItemDef d, int id, java.util.function.IntUnaryOperator maxLevel) {
        int requiredLevel = d.requiredLevel();
        String lower = d.name().toLowerCase();
        ServerConfig.Checks c = config.checks();
        boolean bypass = !c.strictCheckAll() && lower.startsWith("poisoned")
                && ((lower.endsWith("throwing dart") && !c.strictPdartCheck())
                        || (lower.endsWith("throwing knife") && !c.strictPknifeCheck())
                        || (lower.endsWith("spear") && !c.strictPspearCheck()));
        if (bypass) {
            return true;
        }
        Integer optionalLevel = null;
        if (lower.endsWith("spear") || lower.endsWith("throwing knife")) {
            optionalLevel = requiredLevel <= 10 ? requiredLevel : requiredLevel + 5;
        }
        if (id == 1000 || lower.contains("battlestaff")) {
            optionalLevel = requiredLevel;
        }
        int optionalSkill = config.custom().wantEquipmentTab() ? 16 : 0;
        if (maxLevel.applyAsInt(d.requiredSkillIndex()) < requiredLevel) {
            return false;
        }
        return optionalLevel == null || maxLevel.applyAsInt(optionalSkill) >= optionalLevel;
    }

    /**
     * Why the login's check would take the item off again ({@link #meetsLoginLevels}); null when it keeps it, or when the
     * realm wields without level requirements and makes no such check.
     */
    String takenOffAtLogin(Wearer w, int id) {
        if (config.retro().noLevelRequirementWield() || meetsLoginLevels(config, def(id), id, w::maxLevel)) {
            return null;
        }
        return "the login's level check would take it off again"
                + (tab() ? ": a spear, throwing knife or staff also needs its level in " + skillName.apply(16) : "");
    }

    /** {@code ItemEquip}'s refusal of an item of members only on a free world. */
    public static final String MEMBERS = "You need to be a member to use this object";

    boolean formFitting() {
        return config.custom().wantCustomSprites() && config.custom().formFittingChainmail();
    }

    /** A chain top taken off becomes its body, with form-fitting chainmail; any other id stays. */
    public int chainBodyOf(int id) {
        if (formFitting()) {
            for (int i = 0; i < CHAIN_TOP.length; i++) {
                if (CHAIN_TOP[i] == id) {
                    return CHAIN_BODY[i];
                }
            }
        }
        return id;
    }

    /**
     * The id {@code equipItem} swaps {@code id} for before it is put on, with form-fitting chainmail (Equipment.java:300-322):
     * a man's chain top its body, a woman's body its top; -1 for no swap.
     */
    public int formFitSwap(int id, boolean male) {
        if (!formFitting()) {
            return -1;
        }
        int swapped = -1;
        int[] mine = male ? CHAIN_TOP : CHAIN_BODY;
        int[] theirs = male ? CHAIN_BODY : CHAIN_TOP;
        for (int i = 0; i < mine.length; i++) {
            if (mine[i] == id) {
                swapped = theirs[i];
            }
        }
        return swapped;
    }

    /** {@code Item.wieldingAffectsItem} (Item.java:243-253): whether wearing {@code wearing} takes {@code other} off. */
    public boolean affects(int wearing, int other) {
        ItemDef w = def(wearing);
        ItemDef o = def(other);
        if (!o.isWearable() || !w.isWearable()) {
            return false;
        }
        List<Integer> affected = defs.itemAffectedTypes().get(w.wearableId());
        return affected != null && affected.contains(o.wearableId());
    }

    /**
     * {@code gatherConflictingItems} (Equipment.java:527-541): the equipment tab's slots, in order, whose items putting on
     * {@code id} takes off; a stack of the same id is no conflict. {@code worn} holds each slot's item id, -1 for none.
     */
    public List<Integer> conflicting(int[] worn, int id) {
        ItemDef d = def(id);
        List<Integer> out = new ArrayList<>();
        for (int slot = 0; slot < worn.length; slot++) {
            if (worn[slot] >= 0 && affects(id, worn[slot])) {
                if (d.isStackable() && id == worn[slot]) {
                    continue;
                }
                out.add(slot);
            }
        }
        return out;
    }

    /** {@code equipItemFromInventory}'s refusal of an inventory without room for what comes off (Equipment.java:392-395). */
    public static final String NO_INVENTORY_ROOM = "You need more inventory space to equip that.";

    /** Whether an inventory of {@code size} has room for {@code conflicts} items coming off, the one put on leaving it. */
    public static boolean roomFor(int size, int conflicts) {
        return fastrsc.server.model.player.Player.INVENTORY_SIZE - size + 1 >= conflicts;
    }

    /**
     * {@code Equipment.ableToEquip} (Equipment.java:614-771): the lines refusing the item, in the order upstream sends them;
     * none when it may be worn. {@code skipQuests} passes the quest requirements, as {@code equip_quest_items_without_quests}
     * passes all but the Legends Quest's.
     */
    public List<String> refusal(Wearer w, int id, boolean skipQuests) {
        List<String> out = new ArrayList<>();
        ItemDef d = def(id);
        boolean hasRequirement = !config.retro().noLevelRequirementWield();
        int requiredLevel = hasRequirement ? d.requiredLevel() : 1;
        int requiredSkill = d.requiredSkillIndex();
        String lower = d.name().toLowerCase();
        Integer optionalLevel = null;
        Integer optionalSkill = null;
        ServerConfig.Checks c = config.checks();
        boolean bypass = !c.strictCheckAll() && lower.startsWith("poisoned")
                && ((lower.endsWith("throwing dart") && !c.strictPdartCheck())
                        || (lower.endsWith("throwing knife") && !c.strictPknifeCheck())
                        || (lower.endsWith("spear") && !c.strictPspearCheck()));
        if (lower.endsWith("spear") || lower.endsWith("throwing knife")) {
            optionalLevel = requiredLevel <= 10 ? requiredLevel : requiredLevel + 5;
            optionalSkill = 0;
        }
        if (id == 1000 || lower.contains("battlestaff")) {
            optionalLevel = requiredLevel;
            optionalSkill = 0;
        }
        if (optionalLevel != null && !hasRequirement) {
            optionalLevel = 1;
        }
        if (w.maxLevel(requiredSkill) < requiredLevel && !bypass) {
            out.add("You are not a high enough level to use this item");
            out.add("You need to have a " + skillName.apply(requiredSkill) + " level of " + requiredLevel);
        }
        if (optionalSkill != null && w.maxLevel(optionalSkill) < optionalLevel && !bypass) {
            out.add("You are not a high enough level to use this item");
            out.add("You need to have a " + skillName.apply(optionalSkill) + " level of " + optionalLevel);
        }
        if (d.isFemaleOnly() && w.male()) {
            out.add("It doesn't fit!");
            out.add("Perhaps I should get someone to adjust it for me");
        }
        boolean questFree = skipQuests || config.custom().equipQuestItemsWithoutQuests();
        if (!questFree && (id == 401 || id == 407) && w.questStage(16) != -1) {
            earned(out, "you need to complete the dragon slayer quest");
        } else if (!questFree && id == 593 && w.questStage(18) != -1) {
            earned(out, "you need to complete the Lost city of zanaris quest");
        } else if (!questFree && id == 594 && w.questStage(19) != -1) {
            earned(out, "you need to complete the Hero's guild entry quest");
        } else if (!questFree && id == 1278 && w.questStage(49) != -1) {
            earned(out, "you need to complete the legend's guild quest");
        } else if (id == 1217 && (w.wearing(1213) || w.wearing(1214))
                || id == 1218 && (w.wearing(1213) || w.wearing(1215))
                || id == 1216 && (w.wearing(1214) || w.wearing(1215))) {
            out.add("you may not wield this staff while wearing a cape of another god");
        } else if (id == 1215 && (w.wearing(1216) || w.wearing(1218))
                || id == 1214 && (w.wearing(1216) || w.wearing(1217))
                || id == 1213 && (w.wearing(1217) || w.wearing(1218))) {
            out.add("you may not wear this cape while wielding staffs of the other gods");
        } else if ((id == 1290 || id == 1291 || id == 1554 || id == 1292 || id == 1557) && w.ironMan() != 1) {
            out.add("You need to be an Ironman to wear this");
        } else if ((id == 1293 || id == 1294 || id == 1555 || id == 1295 || id == 1558) && w.ironMan() != 2) {
            out.add("You need to be an Ultimate Ironman to wear this");
        } else if ((id == 1296 || id == 1297 || id == 1556 || id == 1298 || id == 1559) && w.ironMan() != 3) {
            out.add("You need to be a Hardcore Ironman to wear this");
        } else if (!skipQuests && id == 2254 && w.questStage(49) != -1) {
            earned(out, "you need to complete the Legends Quest");
        }
        return out;
    }

    /** An inventory slot as the rules read it. */
    public record Held(int id, int amount, boolean noted, boolean wielded) {}

    /**
     * The id put on for the inventory's item {@code id}: its form-fitting swap on a realm with the equipment tab, else
     * itself.
     */
    public int putOn(int id, boolean male) {
        int swapped = tab() ? formFitSwap(id, male) : -1;
        return swapped < 0 ? id : swapped;
    }

    /**
     * Why a staff equip of the inventory's item at {@code index} is refused, live or stored alike; null when the game's
     * own wield puts it on whole. The item and what the player's equip packet checks ({@code ItemEquip.process},
     * ItemEquip.java:61-69); {@code ableToEquip}'s lines, joined, its quest requirements passed when {@code force}; then
     * the room for what comes off. What the game would let fall to the ground is refused too: an item coming off that
     * {@code clientKnows} not, and a worn stack that cannot take the stack put on.
     *
     * @param worn the equipment tab's ids by slot, -1 for none
     * @param wornAmount the equipment tab's amounts by slot
     */
    public String staffRefusal(Wearer w, List<Held> inventory, int[] worn, int[] wornAmount, int index, boolean force,
            java.util.function.IntPredicate clientKnows) {
        Held it = inventory.get(index);
        ItemDef d = def(it.id());
        if (d == null || inventory.stream().anyMatch(h -> def(h.id()) == null)
                || java.util.Arrays.stream(worn).anyMatch(id -> id >= 0 && def(id) == null)) {
            return UNKNOWN_ITEM;
        }
        if (it.noted()) {
            return "a note is not worn";
        }
        if (!d.isWearable()) {
            return "the item is not worn";
        }
        if (it.wielded()) {
            return "the item is already worn";
        }
        if (!d.isStackable() && it.amount() != 1) {
            return MISCOUNTED;
        }
        if (membersRefused(d)) {
            return MEMBERS;
        }
        int id = putOn(it.id(), w.male());
        if (def(id) == null) {
            return UNKNOWN_ITEM;
        }
        List<String> no = refusal(w, id, force);
        if (!no.isEmpty()) {
            return String.join(" ", no);
        }
        String login = takenOffAtLogin(w, id);
        if (login != null) {
            return login;
        }
        if (!tab()) {
            return null;
        }
        if (!clientKnows.test(id)) {
            return "the player's client does not know the item it is worn as";
        }
        List<Integer> off = conflicting(worn, id);
        if (!roomFor(inventory.size(), off.size())) {
            return NO_INVENTORY_ROOM;
        }
        for (int slot : off) {
            if (!clientKnows.test(chainBodyOf(worn[slot]))) {
                return "the player's client does not know an item that would come off";
            }
            if (!def(worn[slot]).isStackable() && wornAmount[slot] != 1) {
                return MISCOUNTED;
            }
        }
        if (!slotTakes(worn, off, id)) {
            return SLOT_FILLED;
        }
        int slot = def(id).wornItemIndex();
        if (worn[slot] == id && (long) wornAmount[slot] + lastAmount(inventory, id) > Integer.MAX_VALUE) {
            return "the worn stack has no room for it";
        }
        return null;
    }

    /** The refusal of an item that does not stack held more than one to a slot: a row no game path writes. */
    public static final String MISCOUNTED = "a slot holds more than one of an item that does not stack";

    /** The refusal of an equip whose slot would still hold an item it does not take off. */
    public static final String SLOT_FILLED = "the slot it is worn in holds an item it does not take off";

    /**
     * Whether {@code equipmentAdd} puts {@code id} into its slot once the slots {@code off} are emptied: the slot then
     * empty, or holding a stack of the same stackable item.
     */
    public boolean slotTakes(int[] worn, List<Integer> off, int id) {
        ItemDef d = def(id);
        int slot = d.wornItemIndex();
        if (slot < 0 || slot >= worn.length) {
            return false;
        }
        return worn[slot] < 0 || off.contains(slot) || d.isStackable() && worn[slot] == id;
    }

    /** {@code unequipItem}'s refusal of a full inventory (Equipment.java:210-212). */
    public static final String NO_UNEQUIP_ROOM = "You need more inventory space to unequip that.";

    /** {@code ItemId.SLAVES_ROBE_BOTTOM}, {@code SLAVES_ROBE_TOP}; {@code Quests.TOURIST_TRAP}. */
    private static final int SLAVES_ROBE_BOTTOM = 1022;
    private static final int SLAVES_ROBE_TOP = 1023;
    private static final int TOURIST_TRAP = 43;

    /**
     * Whether Tourist Trap's {@code RemoveObjTrigger} takes the item's removal at {@code (x, y)} (Tourist_Trap_Mechanism.java:39-41):
     * a slave robe in the mining cave before the quest is complete, whose removal there is a scene of the quest's.
     */
    public static boolean touristTrapHolds(int id, int x, int y, Wearer w) {
        return (id == SLAVES_ROBE_BOTTOM || id == SLAVES_ROBE_TOP) && x >= 49 && x <= 95 && y >= 3600 && y <= 3647
                && w.questStage(TOURIST_TRAP) != -1;
    }

    /**
     * Why a staff unequip of a worn item is refused, live or stored alike; null when the game's own unwield takes it off
     * whole ({@code Equipment.unequipItem}, Equipment.java:161-290). {@code fromTab}: the equipment tab's item, which goes
     * into the inventory, a chain top as its body; else an inventory item wielded in place. What the player's remove
     * packet would hand to Tourist Trap's scene rather than the unwield is refused, as is what the add would let fall.
     * {@code x} and {@code y} are the character's tile.
     */
    public String staffUnequipRefusal(Wearer w, boolean fromTab, Held it, int inventorySize, java.util.function.IntPredicate clientKnows,
            int x, int y) {
        if (fromTab && !tab()) {
            return "this realm has no equipment tab";
        }
        if (!fromTab && tab()) {
            return "with the equipment tab a worn item is in its slot";
        }
        if (def(it.id()) == null) {
            return UNKNOWN_ITEM;
        }
        if (!fromTab && !it.wielded() || !def(it.id()).isWearable()) {
            return "the item is not worn";
        }
        if (!def(it.id()).isStackable() && it.amount() != 1) {
            return MISCOUNTED;
        }
        if (touristTrapHolds(it.id(), x, y, w)) {
            return "a slave robe comes off in Tourist Trap's mining cave only by the player's own hand";
        }
        if (fromTab && inventorySize >= fastrsc.server.model.player.Player.INVENTORY_SIZE) {
            return NO_UNEQUIP_ROOM;
        }
        if (fromTab && !clientKnows.test(chainBodyOf(it.id()))) {
            return "the player's client does not know the item it comes off as";
        }
        return null;
    }

    /**
     * The items an equip of the inventory's item at {@code index} moves, each by the id it starts as with the ids it may
     * end as: the item and the id it is worn as; each item it takes off and the id it comes off as.
     */
    public java.util.Map<Integer, java.util.Set<Integer>> equipMoves(boolean male, List<Held> inventory, int[] worn, int index) {
        java.util.Map<Integer, java.util.Set<Integer>> out = new java.util.LinkedHashMap<>();
        int id = inventory.get(index).id();
        int on = putOn(id, male);
        moves(out, id, on);
        if (tab()) {
            for (int slot : conflicting(worn, on)) {
                moves(out, worn[slot], chainBodyOf(worn[slot]));
            }
        } else {
            for (Held h : inventory) {
                if (h.wielded() && affects(on, h.id())) {
                    moves(out, h.id(), h.id());
                }
            }
        }
        return out;
    }

    /** The item an unequip of {@code id} moves, with the id it comes off as. */
    public java.util.Map<Integer, java.util.Set<Integer>> unequipMoves(int id) {
        java.util.Map<Integer, java.util.Set<Integer>> out = new java.util.LinkedHashMap<>();
        moves(out, id, chainBodyOf(id));
        return out;
    }

    private static void moves(java.util.Map<Integer, java.util.Set<Integer>> out, int from, int to) {
        java.util.Set<Integer> ids = out.computeIfAbsent(from, k -> new java.util.LinkedHashSet<>());
        ids.add(from);
        ids.add(to);
    }

    /** The amount of the last unnoted inventory stack of {@code id}, the one {@code equipItemFromInventory} puts on. */
    private static int lastAmount(List<Held> inventory, int id) {
        for (int i = inventory.size() - 1; i >= 0; i--) {
            if (inventory.get(i).id() == id && !inventory.get(i).noted()) {
                return inventory.get(i).amount();
            }
        }
        return 1;
    }

    private static void earned(List<String> out, String second) {
        out.add("you have not earned the right to wear this yet");
        out.add(second);
    }
}
