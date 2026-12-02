package fastrsc.content.api.model;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import org.junit.jupiter.api.Test;

/**
 * The authentic shops' periods on Jagex's shop cycle, in cycles of 10 ticks, a deliberate deviation (design §2, U243):
 * the ones the recordings measured, and the 2001 config's for the rest, where upstream has one rate per shop.
 */
class ShopCyclesTest {

    private static int[] of(boolean general, int rate, int buy, int sell, int price, int... stock) {
        int[] ids = new int[stock.length / 2];
        int[] amounts = new int[stock.length / 2];
        for (int i = 0; i < ids.length; i++) {
            ids[i] = stock[2 * i];
            amounts[i] = stock[2 * i + 1];
        }
        return ShopCycles.of(general, rate, buy, sell, price, ids, amounts);
    }

    /** Aubury's runes, 10 ticks (26 intervals measured), where upstream's 3,000 ms is 5 ticks. */
    @Test
    void auburysRunesComeBackEveryCycle() {
        assertArrayEquals(new int[] {1, 1, 1, 1, 1, 1},
            of(false, 3000, 100, 70, 2, 31, 50, 32, 50, 33, 50, 34, 50, 35, 50, 36, 50));
    }

    /** Lowe's arrows and bolts 10 ticks as measured; his bows at the 2001 config's 100, 200 and 400 raw. */
    @Test
    void lowesArrowsEveryCycleHisBowsSlower() {
        assertArrayEquals(new int[] {1, 1, 2, 4, 8}, of(false, 3000, 100, 55, 1, 11, 200, 190, 150, 189, 4, 188, 2, 60, 2));
    }

    /** A general store's every item 20 ticks, upstream's 12,400 ms rounded to whole ticks the same. */
    @Test
    void aGeneralStoreIsTwoCycles() {
        assertArrayEquals(new int[] {2, 2, 2, 2, 2, 2, 2},
            of(true, 12400, 130, 40, 3, 135, 3, 140, 2, 144, 2, 21, 2, 166, 2, 167, 2, 168, 5));
    }

    /** Bob's axes: the bronze axe 20 ticks and the steel axe 80 (measured over his stock), the mithril battle axe 384 s. */
    @Test
    void bobsAxesEachOnTheirOwnPeriod() {
        assertArrayEquals(new int[] {2, 2, 4, 8, 2, 4, 60},
            of(false, 15000, 100, 60, 2, 156, 5, 87, 10, 12, 5, 88, 3, 89, 5, 90, 2, 91, 1));
    }

    /** Herquin's two definitions share the gem trader's header and ids; each finds its own row by the amounts. */
    @Test
    void theSameIdsAreToldApartByTheirAmounts() {
        assertArrayEquals(new int[] {500, 10, 10, 10, 300, 20, 20, 20},
            of(false, 600000, 100, 70, 3, 160, 1, 159, 0, 158, 0, 157, 0, 164, 1, 163, 0, 162, 0, 161, 0));
        assertArrayEquals(new int[] {94, 94, 94, 94, 94, 94, 94, 94},
            of(false, 600000, 100, 70, 3, 160, 1, 159, 1, 158, 0, 157, 0, 164, 1, 163, 1, 162, 0, 161, 0));
    }

    /** A shop no row has stays on upstream's event. */
    @Test
    void aShopNoRowHasIsNotOnTheCycle() {
        assertNull(of(false, 3000, 100, 70, 2, 4000, 1));
    }
}
