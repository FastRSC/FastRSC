package fastrsc.content.api.content;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.runtime.Script;
import java.util.ArrayList;
import java.util.Iterator;

/**
 * Upstream's {@code DropTable} (com/openrsc/server/content/DropTable.java): weighted drops of items,
 * nothing, or another table. A roll draws on the plugin's stream.
 */
public class DropTable {

    private final ArrayList<Drop> drops = new ArrayList<>();
    private int totalWeight;
    private final String description;
    private final String dropTableId;
    private final boolean rare;

    /** DropTable.java:35-37. */
    public DropTable() {
        this("", "", false);
    }

    /** DropTable.java:51-59. */
    public DropTable(String description, String dropTableId, boolean rare) {
        this.rare = rare;
        this.description = description;
        this.dropTableId = dropTableId;
    }

    /** DropTable.java:74-88: the same drops under a new description, the rarity kept. */
    public DropTable clone(String description) {
        DropTable cloned = new DropTable(description, "", rare);
        for (Drop drop : drops) {
            if (drop.type == DropType.NOTHING) {
                cloned.addEmptyDrop(drop.weight);
            } else if (drop.type == DropType.ITEM) {
                cloned.addItemDrop(drop.id, drop.amount, drop.weight, drop.noted);
            } else if (drop.type == DropType.TABLE) {
                cloned.addTableDrop(drop.table, drop.weight);
            }
        }
        return cloned;
    }

    public int getTotalWeight() {
        return totalWeight;
    }

    public String getDropTableId() {
        return dropTableId;
    }

    /** DropTable.java:102-109; a negative weight exits the JVM there. */
    public void addEmptyDrop(int weight) {
        if (weight < 0) {
            throw new IllegalStateException("The drop table for \"" + description + "\" doesn't add up as expected!!!");
        }
        drops.add(new Drop(ItemId.NOTHING.id(), 0, weight, false, DropType.NOTHING));
        totalWeight += weight;
    }

    /** DropTable.java:111-113. */
    public void addItemDrop(int itemID, int amount, int weight) {
        addItemDrop(itemID, amount, weight, false);
    }

    /** DropTable.java:115-118. */
    public void addItemDrop(int itemID, int amount, int weight, boolean noted) {
        drops.add(new Drop(itemID, amount, weight, noted, DropType.ITEM));
        totalWeight += weight;
    }

    /** DropTable.java:120-123. */
    public void addTableDrop(DropTable table, int weight) {
        drops.add(new Drop(table, weight));
        totalWeight += weight;
    }

    /**
     * DropTable.java:139-210: one draw of U[0, total weight - 1] over the drops' running sums. Nothing
     * rolls again with a ring of wealth; a members' item on a free world is skipped, the walk going on;
     * a table is cloned, its weightless items taken whole, then rolled once.
     */
    public ArrayList<Item> rollItem(Script script, boolean ringOfWealth, Player owner) {
        DropTable rollTable = this;
        int hit = DataConversions.random(script, 0, rollTable.totalWeight - 1);
        int sum = 0;
        ArrayList<Item> items = new ArrayList<>();
        for (Drop drop : rollTable.drops) {
            sum += drop.weight;
            int threshold = sum;
            // DropTable.java:147-151. The mitigation table holds one item, the King Black Dragon's custom
            // rare table's dragon two-handed sword (NpcDrops.java:1765-1777), filled with custom quests on.
            if (owner.getConfig().WANT_CUSTOM_QUESTS && drop.type == DropType.ITEM && "kbdrdt".equals(getDropTableId())
                    && drop.id == ItemId.DRAGON_2_HANDED_SWORD.id()) {
                throw new fastrsc.server.Unreachable("no table content rolls is the King Black Dragon's rare one (BadLuckMitigation.java:25-42)");
            }
            if (threshold > hit) {
                if (drop.type == DropType.NOTHING) {
                    if (ringOfWealth) {
                        items.addAll(rollItem(script, false, owner));
                    }
                    break;
                } else if (drop.type == DropType.ITEM) {
                    if (drop.weight == 0) {
                        continue;
                    }
                    if (owner.getWorld().getServer().getEntityHandler().getItemDef(drop.id).isMembersOnly()
                            && !owner.getWorld().getServer().getConfig().MEMBER_WORLD) {
                        continue;
                    }
                    if (drop.id == ItemId.UNHOLY_SYMBOL_MOULD.id()) {
                        throw new fastrsc.server.Unreachable("no table content rolls holds the unholy symbol mould (DropTable.java:167-171)");
                    }
                    if (owner.getWorld().getServer().getConfig().VALUABLE_DROP_MESSAGES) {
                        checkValuableDrop(drop.id, drop.amount, drop.weight, rollTable.totalWeight, owner);
                    }
                    items.add(new Item(drop.id, drop.amount, drop.noted));
                    break;
                } else if (drop.type == DropType.TABLE) {
                    DropTable newTable = drop.table.clone("");
                    ArrayList<Item> invariableItemsToAdd = newTable.invariableItems(owner);
                    items.addAll(invariableItemsToAdd);
                    boolean onlyTables = invariableItemsToAdd.isEmpty() && newTable.getTotalWeight() == 0;
                    if (newTable.getTotalWeight() > 0) {
                        ArrayList<Item> itemsToAdd = newTable.rollItem(script, false, owner);
                        if (itemsToAdd.size() > 0 && ringOfWealth && drop.table.rare) {
                            owner.playerServerMessage(MessageType.QUEST, "@ora@Your ring of wealth shines brightly!");
                            owner.playSound("foundgem");
                        }
                        items.addAll(itemsToAdd);
                    } else if (onlyTables) {
                        for (Drop table : newTable.drops) {
                            if (table.type == DropType.TABLE) {
                                items.addAll(table.table.rollItem(script, ringOfWealth, owner));
                            }
                        }
                    }
                    break;
                }
            }
        }
        return items;
    }

    /**
     * DropTable.java:266-292: a drop rarer than the configured ratio, or one named among the extras, told to
     * the owner with its worth, and the live feed's row.
     */
    private void checkValuableDrop(int dropID, int amount, int weight, int weightTotal, Player owner) {
        Item temp = new Item(dropID);
        double currentRatio = (double) weight / (double) weightTotal;
        fastrsc.content.api.ServerConfiguration config = owner.getWorld().getServer().getConfig();
        if (dropID != ItemId.NOTHING.id() && amount > 0 && (currentRatio > config.VALUABLE_DROP_RATIO
                || config.VALUABLE_DROP_EXTRAS && config.valuableDrops.contains(temp.getDef(owner.getWorld()).getName()))) {
            if (amount > 1) {
                owner.message("@red@Valuable drop: " + amount + " x " + temp.getDef(owner.getWorld()).getName() + " ("
                        + (temp.getDef(owner.getWorld()).getDefaultPrice() * amount) + " coins)");
                owner.getWorld().engine().gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, owner.engine(), null,
                        owner.getUsername(), "has obtained " + amount + " x " + temp.getDef(owner.getWorld()).getName() + "!");
            } else {
                owner.message("@red@Valuable drop: " + temp.getDef(owner.getWorld()).getName() + " ("
                        + temp.getDef(owner.getWorld()).getDefaultPrice() + " coins)");
                owner.getWorld().engine().gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, owner.engine(), null,
                        owner.getUsername(), "has obtained a " + temp.getDef(owner.getWorld()).getName() + "!");
            }
        }
    }

    /** DropTable.java:212-239: the weightless items, each taken off the table as it is given. */
    public ArrayList<Item> invariableItems(Player owner) {
        ArrayList<Item> items = new ArrayList<>();
        Iterator<Drop> it = drops.iterator();
        while (it.hasNext()) {
            Drop drop = it.next();
            if (drop.weight == 0 && drop.id != ItemId.NOTHING.id()) {
                throw new fastrsc.server.Unreachable("no table content rolls holds an item always given (DropTable.java:218-236)");
            }
        }
        return items;
    }

    /** {@code DropTable.dropType} (DropTable.java:294-298). */
    private enum DropType { NOTHING, ITEM, TABLE }

    /** DropTable.java:325-358. */
    private static final class Drop {
        DropTable table;
        DropType type;
        int id = -1;
        int amount;
        int weight;
        boolean noted;

        Drop(int itemID, int amount, int weight, boolean noted, DropType type) {
            this.id = itemID;
            this.amount = amount;
            this.weight = weight;
            this.noted = noted;
            this.type = type;
        }

        Drop(DropTable table, int weight) {
            this.type = DropType.TABLE;
            this.weight = weight;
            this.table = table;
        }
    }
}
