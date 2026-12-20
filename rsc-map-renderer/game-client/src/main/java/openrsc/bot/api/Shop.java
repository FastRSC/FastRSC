package openrsc.bot.api;

import java.util.List;
import org.jetbrains.annotations.Nullable;

/**
 * The bot's shop screen: its stock in the order the server lists it, and the header its prices are computed from.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/generators/impl/PayloadCustomGenerator.java#L675-L687">PayloadCustomGenerator, SEND_SHOP_OPEN</a>
 */
public record Shop(
        boolean open,
        List<Slot> slots,
        boolean generalStore,
        int sellModifier,
        int buyModifier,
        int stockSensitivity,
        @Nullable ShopNpc npc,
        boolean npcFromServerChat) {

    public record ShopNpc(int serverIndex, int npcId, int x, int z, long tick) {}

    /** One of the stock's slots: how many it holds now, and how many at rest, which its prices move against. */
    public record Slot(int catalogId, int amount, int baseAmount) {}

    public static final Shop EMPTY = new Shop(false, List.of(), false, 0, 0, 0, null, false);

    public Shop {
        slots = List.copyOf(slots);
    }

    public int amount(int catalogId) {
        Slot s = slot(catalogId);
        return s == null ? 0 : s.amount();
    }

    public int baseAmount(int catalogId) {
        Slot s = slot(catalogId);
        return s == null ? 0 : s.baseAmount();
    }

    public boolean sells(int catalogId) {
        return slot(catalogId) != null;
    }

    /** The items the shop lists, in its order. */
    public List<Integer> catalog() {
        return slots.stream().map(Slot::catalogId).toList();
    }

    private @Nullable Slot slot(int catalogId) {
        for (Slot s : slots) {
            if (s.catalogId() == catalogId) {
                return s;
            }
        }
        return null;
    }
}
