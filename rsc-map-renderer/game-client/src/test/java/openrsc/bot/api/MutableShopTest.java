package openrsc.bot.api;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import java.util.List;
import openrsc.bot.api.Shop.Slot;
import org.junit.jupiter.api.Test;

class MutableShopTest {

    @Test
    void theStockKeepsTheServersOrderAndAChangedSlotItsPlace() {
        MutableShop shop = new MutableShop();
        shop.opened();
        shop.stockSet(135, 2, 3);
        shop.stockSet(1, 0, 1);
        shop.stockSet(50, 7, 5);
        assertEquals(
                List.of(new Slot(135, 2, 3), new Slot(1, 0, 1), new Slot(50, 7, 5)),
                shop.snapshot().slots(),
                "as listed, not by id");
        assertEquals(List.of(135, 1, 50), shop.snapshot().catalog());

        shop.stockSet(1, 4, 1);
        assertEquals(List.of(135, 1, 50), shop.snapshot().catalog(), "a changed stack keeps its place");
        assertEquals(4, shop.snapshot().amount(1));
        assertEquals(1, shop.snapshot().baseAmount(1));

        shop.cleared();
        shop.stockSet(50, 7, 5);
        shop.stockSet(135, 2, 3);
        assertEquals(List.of(50, 135), shop.snapshot().catalog(), "a shop sent again lists as it is sent");
    }

    @Test
    void aClosedShopHoldsNothing() {
        MutableShop shop = new MutableShop();
        shop.opened();
        shop.stockSet(135, 2, 3);
        shop.closed();
        assertEquals(Shop.EMPTY, shop.snapshot());
        assertFalse(shop.snapshot().sells(135));
    }
}
