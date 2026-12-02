package openrsc.bot.api.container;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

class InventoryWornOffPackTest {

    @Test
    void anEmptyPackKeepsWhetherWornItemsLeaveIt() {
        assertTrue(Inventory.of(List.of(), true).wornOffPack());
        assertFalse(Inventory.of(List.of(), false).wornOffPack());
    }
}
