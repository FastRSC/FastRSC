package openrsc.bot.api.container;

/**
 * The empty {@link Inventory}, one keeping worn items on the pack and one taking them off it, and the empty
 * {@link Bank}. They are not constants on those interfaces because
 * building one initializes {@code Frozen}, which first initializes its superinterface: two threads
 * starting from either end would deadlock.
 */
final class EmptyContainers {

    static final Inventory INVENTORY = new MutableInventory().snapshot();
    static final Inventory INVENTORY_WORN_OFF_PACK = new MutableInventory(true).snapshot();
    static final Bank BANK = new MutableBank().snapshot();

    private EmptyContainers() {}
}
