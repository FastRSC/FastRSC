package openrsc.bot.api;

import java.util.ArrayList;
import java.util.List;
import openrsc.bot.api.Shop.ShopNpc;
import openrsc.bot.api.Shop.Slot;
import org.jetbrains.annotations.Nullable;

public final class MutableShop {

    private boolean open;
    private final List<Slot> slots = new ArrayList<>();
    private boolean generalStore;
    private int sellModifier;
    private int buyModifier;
    private int stockSensitivity;
    private @Nullable ShopNpc npc;
    private boolean npcFromServerChat;
    private Shop snap = Shop.EMPTY;

    public void opened(@Nullable ShopNpc keeper, boolean fromServerChat) {
        snap = null;
        open = true;
        npc = keeper;
        npcFromServerChat = fromServerChat;
    }

    public void opened() {
        opened(null, false);
    }

    public void header(boolean general, int sell, int buy, int sensitivity) {
        snap = null;
        generalStore = general;
        sellModifier = sell;
        buyModifier = buy;
        stockSensitivity = sensitivity;
    }

    public void closed() {
        open = false;
        slots.clear();
        npc = null;
        npcFromServerChat = false;
        generalStore = false;
        sellModifier = 0;
        buyModifier = 0;
        stockSensitivity = 0;
        snap = Shop.EMPTY;
    }

    /** Sets the item's slot, appended after the others when the shop lists it for the first time. */
    public void stockSet(int catalogId, int amount, int baseAmount) {
        snap = null;
        Slot s = new Slot(catalogId, Math.max(0, amount), baseAmount);
        for (int i = 0; i < slots.size(); i++) {
            if (slots.get(i).catalogId() == catalogId) {
                slots.set(i, s);
                return;
            }
        }
        slots.add(s);
    }

    public void stockSet(int catalogId, int amount) {
        stockSet(catalogId, amount, amount);
    }

    public void cleared() {
        snap = null;
        slots.clear();
    }

    public boolean open() {
        return open;
    }

    public Shop snapshot() {
        Shop cached = snap;
        if (cached == null) {
            cached = new Shop(
                    open, slots, generalStore, sellModifier, buyModifier, stockSensitivity, npc, npcFromServerChat);
            snap = cached;
        }
        return cached;
    }
}
