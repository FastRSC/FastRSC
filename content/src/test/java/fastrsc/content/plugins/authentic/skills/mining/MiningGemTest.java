package fastrsc.content.plugins.authentic.skills.mining;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.constants.ItemId;
import java.util.HashMap;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The gem table a mining swing draws, as the recordings show, a deliberate deviation (design §2, U232): reached on every
 * swing at 1 in 256, 4 in 256 with the charged dragonstone amulet, and split 2, 8, 16 and 32 of 128 for the diamond,
 * ruby, emerald and sapphire, the other 70 a slip, where upstream draws 1 in 200 (2 with the amulet) only on a swing that
 * got the ore, splits 10, 20, 30 and 41 of 101 and never slips (Mining.java:239-240, :338-349). On a fixed seed, each
 * bound about seven standard errors wide.
 */
class MiningGemTest {

    private static final int SWINGS = 512_000;

    private static int hits(boolean dragonstone) {
        Random r = new Random(232);
        int n = 0;
        for (int i = 0; i < SWINGS; i++) {
            if (Mining.gemSwing(r, dragonstone)) {
                n++;
            }
        }
        return n;
    }

    /** 2,000 expected in 512,000 swings, the standard error 45; upstream's 1 in 200 of a coal swing's 0.27 gives 690. */
    @Test
    void aSwingReachesTheGemTableOneTimeIn256() {
        int n = hits(false);
        assertTrue(n > 1690 && n < 2310, n + " hits in " + SWINGS + " swings");
    }

    /** 8,000 expected, the standard error 89; upstream's doubling would give about 4,000. */
    @Test
    void theChargedDragonstoneAmuletMakesItFourIn256() {
        int n = hits(true);
        assertTrue(n > 7380 && n < 8620, n + " hits in " + SWINGS + " swings with the amulet");
    }

    /** Of 128,000 draws, 2,000, 8,000, 16,000, 32,000 and 70,000 expected; upstream's mix gives 12,673 diamonds of 128,000 and no slip. */
    @Test
    void theTableIsTwoEightSixteenAndThirtyTwoOf128AndTheRestASlip() {
        Random r = new Random(232);
        Map<Integer, Integer> got = new HashMap<>();
        for (int i = 0; i < 128_000; i++) {
            got.merge(Mining.jagexGem(r), 1, Integer::sum);
        }
        Map<Integer, Integer> expected = Map.of(ItemId.UNCUT_DIAMOND.id(), 2_000, ItemId.UNCUT_RUBY.id(), 8_000,
            ItemId.UNCUT_EMERALD.id(), 16_000, ItemId.UNCUT_SAPPHIRE.id(), 32_000, Mining.SLIP, 70_000);
        assertTrue(got.keySet().equals(expected.keySet()), "the four gems and the slip: " + got);
        for (Map.Entry<Integer, Integer> e : expected.entrySet()) {
            int n = got.get(e.getKey());
            double se = Math.sqrt(e.getValue() * (1 - e.getValue() / 128_000.0));
            assertTrue(Math.abs(n - e.getValue()) < 7 * se, "outcome " + e.getKey() + ": " + n + " of 128,000, " + e.getValue() + " expected");
        }
    }
}
