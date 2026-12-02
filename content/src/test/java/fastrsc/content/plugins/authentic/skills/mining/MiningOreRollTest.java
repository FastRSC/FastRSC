package fastrsc.content.plugins.authentic.skills.mining;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.util.rsc.Formulae;
import java.util.Locale;
import org.junit.jupiter.api.Test;

/**
 * The ore's chance a swing rolls, Jagex's, a deliberate deviation (design §2, U210): interp(low, high) of the current
 * level in 256ths, where upstream rolls one of 128 against the level + 40 - 1.5 × the requirement for every ore
 * (Mining.java:383-385, Formulae.java:332-343). Jagex's numbers for its later game, which the recordings fit, are the
 * pairs Mod Ash gave as percentages at levels 1 and 99, each the pair over 255 rounded as he wrote it.
 */
class MiningOreRollTest {

    private static int of256(ItemId ore, int level) {
        int[] curve = Mining.jagexCurve(ore.id());
        return (int) Math.round(256 * Formulae.interp(curve[0], curve[1], level));
    }

    /** {ore, low, high, Mod Ash's percentages at 1 and 99, their decimals}. */
    private static final Object[][] ASH = {
        {ItemId.CLAY, 128, 400, "50", "157", 0},
        {ItemId.COAL, 16, 100, "6.3", "39.2", 1},
        {ItemId.GOLD, 7, 75, "3", "29", 0},
        {ItemId.MITHRIL_ORE, 4, 50, "1.6", "19.6", 1},
        {ItemId.ADAMANTITE_ORE, 2, 25, "0.8", "9.8", 1},
        {ItemId.RUNITE_ORE, 1, 18, "0.4", "7.1", 1},
    };

    @Test
    void theCurvesAreModAshsPercentagesOver255() {
        for (Object[] a : ASH) {
            int[] curve = Mining.jagexCurve(((ItemId) a[0]).id());
            assertArrayEquals(new int[] {(int) a[1], (int) a[2]}, curve, a[0].toString());
            String format = "%." + a[5] + "f";
            assertEquals(a[3], String.format(Locale.ROOT, format, 100.0 * curve[0] / 255), a[0] + " at level 1");
            assertEquals(a[4], String.format(Locale.ROOT, format, 100.0 * curve[1] / 255), a[0] + " at level 99");
        }
    }

    /** Mithril at 59 is 31 of 256; Lost City's (5, 50) gives 32. */
    @Test
    void mithrilAtLevel59Is31Of256() {
        assertEquals(31, of256(ItemId.MITHRIL_ORE, 59));
    }

    /** Clay at 41 is 239 of 256, at 47 255, and certain from 48; the recordings' bare fit (131, 518) was certain from 36. */
    @Test
    void clayAtLevel41Is239Of256AndCertainFrom48() {
        assertEquals(239, of256(ItemId.CLAY, 41));
        assertEquals(255, of256(ItemId.CLAY, 47));
        assertEquals(256, of256(ItemId.CLAY, 48));
    }

    /** Runite at its 85 is 16 of 256 and at 99 19, where upstream's is 1 and 12 of 128. */
    @Test
    void runiteIs16Of256AtLevel85And19At99() {
        assertEquals(16, of256(ItemId.RUNITE_ORE, 85));
        assertEquals(19, of256(ItemId.RUNITE_ORE, 99));
    }

    /** Adamantite at its 70 is 18 of 256 and at 99 26, where upstream's is 5 and 34 of 128. */
    @Test
    void adamantiteIs18Of256AtLevel70And26At99() {
        assertEquals(18, of256(ItemId.ADAMANTITE_ORE, 70));
        assertEquals(26, of256(ItemId.ADAMANTITE_ORE, 99));
    }

    /** Silver is the later game's wiki value (25, 200), 116 of 256 at level 52, where upstream's is 62 of 128. */
    @Test
    void silverIs116Of256AtLevel52() {
        assertArrayEquals(new int[] {25, 200}, Mining.jagexCurve(ItemId.SILVER.id()));
        assertEquals(116, of256(ItemId.SILVER, 52));
    }

    /** Iron, whose Jagex numbers (96, 350) the recordings reject, and blurite, which has none, keep upstream's roll. */
    @Test
    void ironAndBluriteKeepUpstreamsRoll() {
        assertNull(Mining.jagexCurve(ItemId.IRON_ORE.id()));
        assertNull(Mining.jagexCurve(ItemId.BLURITE_ORE.id()));
    }
}
