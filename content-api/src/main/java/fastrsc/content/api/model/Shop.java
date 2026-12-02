package fastrsc.content.api.model;

import fastrsc.content.api.model.container.Item;

/**
 * Upstream's {@code Shop} (model/Shop.java), as plugins make them when they are loaded: a view over the
 * engine's shop, which holds the stock, the rates and the players looking, and which the engine's trade
 * packets and restock event act on.
 */
public final class Shop {

    private final fastrsc.server.model.Shop shop;
    public String area = "-null-";
    public int[] ownerIDs = null;

    /** Shop.java:25-35: the stock as it stands starts as copies of the base items. */
    public Shop(boolean general, int respawnRate, int buyModifier, int sellModifier, int priceModifier, Item... items) {
        fastrsc.server.model.Shop.Stock[] stock = new fastrsc.server.model.Shop.Stock[items.length];
        for (int i = 0; i < items.length; i++) {
            stock[i] = new fastrsc.server.model.Shop.Stock(items[i].getCatalogId(), items[i].getAmount());
        }
        this.shop = new fastrsc.server.model.Shop(general, respawnRate, buyModifier, sellModifier, priceModifier, stock);
        // A deliberate deviation (design §2, U243): an authentic shop restocks on Jagex's cycle, each item on its period.
        int[] ids = new int[items.length];
        int[] amounts = new int[items.length];
        for (int i = 0; i < items.length; i++) {
            ids[i] = items[i].getCatalogId();
            amounts[i] = items[i].getAmount();
        }
        int[] cycles = ShopCycles.of(general, respawnRate, buyModifier, sellModifier, priceModifier, ids, amounts);
        if (cycles != null) {
            this.shop.onCycle(cycles);
        }
    }

    /** Shop.java:37-50: another area's shop with this one's base stock and rates. */
    public Shop(Shop oldShop, String name, int... ids) {
        this.shop = new fastrsc.server.model.Shop(oldShop.shop, name, ids);
        this.area = name;
        this.ownerIDs = ids;
    }

    /** The engine's shop this views. */
    public fastrsc.server.model.Shop engine() {
        return shop;
    }
}
