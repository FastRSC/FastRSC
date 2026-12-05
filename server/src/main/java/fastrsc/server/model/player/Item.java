package fastrsc.server.model.player;

/**
 * An item a player carries, wears or banks: catalog id, amount, noted, wielded. Its fields are read in place and written
 * only through the setters, which count the change in the {@link ItemList} that holds it.
 */
public final class Item {

    /** Changed in place only by an admin's {@code ::swapitem} ({@code ItemStatus.setCatalogId}, ItemStatus.java:22-24). */
    public int id;
    public int amount;
    public boolean noted;
    public boolean wielded;
    /** The inventory or bank that holds it, its last taker while more than one does; null while none does. */
    ItemList list;
    /** The slots of lists that hold it. */
    int held;

    public Item(int id, int amount, boolean noted, boolean wielded) {
        this.id = id;
        this.amount = amount;
        this.noted = noted;
        this.wielded = wielded;
    }

    public void setId(int id) {
        this.id = id;
        wrote();
    }

    public void setAmount(int amount) {
        this.amount = amount;
        wrote();
    }

    public void setNoted(boolean noted) {
        this.noted = noted;
        wrote();
    }

    public void setWielded(boolean wielded) {
        this.wielded = wielded;
        wrote();
    }

    private void wrote() {
        if (list != null) {
            list.wrote();
        }
    }
}
