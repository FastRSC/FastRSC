package fastrsc.content.api.model.container;

/**
 * Upstream's {@code ItemStatus} (model/container/ItemStatus.java), over the engine's item: the catalog id,
 * amount, note and wield state are the engine's; durability, which no world here uses, is kept here.
 */
public final class ItemStatus {

    private final fastrsc.server.model.player.Item item;
    private int durability = 100;

    ItemStatus(fastrsc.server.model.player.Item item) {
        this.item = item;
    }

    public int getCatalogId() {
        return item.id;
    }

    /** ItemStatus.java:22-24: the engine's item becomes the other item where it lies. */
    public void setCatalogId(int catalogId) {
        item.setId(catalogId);
    }

    public int getAmount() {
        return item.amount;
    }

    public void setAmount(int amount) {
        item.setAmount(amount);
    }

    public boolean getNoted() {
        return item.noted;
    }

    public void setNoted(boolean noted) {
        item.setNoted(noted);
    }

    public boolean isWielded() {
        return item.wielded;
    }

    public void setWielded(boolean wielded) {
        item.setWielded(wielded);
    }

    public void setDurability(int durability) {
        this.durability = durability;
    }

    public int getDurability() {
        return durability;
    }
}
