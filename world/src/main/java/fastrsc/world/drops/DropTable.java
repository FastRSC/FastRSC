package fastrsc.world.drops;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * One of upstream's {@code DropTable}s as {@code NpcDrops.load} leaves it (content/DropTable.java): its
 * entries in the order they were added, the accessors the KBD's rare table rolls against, and the total
 * weight as the table keeps it. Tables refer to tables, and one table may serve several NPCs, as upstream
 * shares them. Read only once loaded.
 */
public final class DropTable {

    /** {@code DropTable.dropType}. */
    public enum Kind {
        NOTHING, ITEM, TABLE
    }

    /**
     * {@code DropTable.Drop}. An empty drop's id is {@code ItemId.NOTHING}, -1, and its amount 0; a table
     * drop's id is -1 and its amount 0 (DropTable.java:107, :325-345).
     */
    public record Drop(Kind kind, int id, int amount, int weight, boolean noted, DropTable table) {}

    /** {@code DropTable.Accessor}: the chance an NPC reaches the table, numerator over denominator. */
    public record Accessor(int npcId, int numerator, int denominator) {}

    private final String description;
    private final String dropTableId;
    private final boolean rare;
    private final int totalWeight;
    private final List<Drop> drops = new ArrayList<>();
    private final List<Accessor> accessors = new ArrayList<>();
    private boolean sealed;

    public DropTable(String description, String dropTableId, boolean rare, int totalWeight) {
        this.description = description;
        this.dropTableId = dropTableId;
        this.rare = rare;
        this.totalWeight = totalWeight;
    }

    void add(Drop d) {
        if (sealed) {
            throw new IllegalStateException("sealed");
        }
        drops.add(d);
    }

    void add(Accessor a) {
        if (sealed) {
            throw new IllegalStateException("sealed");
        }
        accessors.add(a);
    }

    void seal() {
        sealed = true;
    }

    public String description() {
        return description;
    }

    /** The id bad-luck mitigation keys on; empty for most tables, and for every clone (DropTable.java:74-75). */
    public String dropTableId() {
        return dropTableId;
    }

    public boolean rare() {
        return rare;
    }

    /** {@code totalWeight} as the table holds it, the sum of its entries' weights as added. */
    public int totalWeight() {
        return totalWeight;
    }

    public List<Drop> drops() {
        return Collections.unmodifiableList(drops);
    }

    public List<Accessor> accessors() {
        return Collections.unmodifiableList(accessors);
    }

    @Override
    public String toString() {
        return "DropTable{" + description + ", " + drops.size() + " drops, total " + totalWeight + "}";
    }
}
