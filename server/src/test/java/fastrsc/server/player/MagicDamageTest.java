package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import org.junit.jupiter.api.Test;

/**
 * A combat spell's damage. With a whole-number maximum it is a real U[0, max + 1/2) floored, so the maximum comes up
 * half as often as each lower value, as in Jagex's recordings, a deliberate deviation (design §2, U203); upstream draws
 * U[0, floor(max)] (CombatFormula.java:58-62). A maximum ending in .5 and fire blast keep upstream's draw. 200,000
 * draws a spell on a fixed seed; each frequency is held within 0.01 of its probability, over ten standard deviations at
 * the largest.
 */
class MagicDamageTest {

    private static final int DRAWS = 200_000;
    private static final int FIRE_STRIKE = 6;
    private static final int WIND_BOLT = 8;
    private static final int WATER_BOLT = 11;
    private static final int EARTH_BOLT = 14;
    private static final int FIRE_BOLT = 17;
    private static final int FIRE_BLAST = 32;
    private static final int WATER_WAVE = 39;
    private static final int CRUMBLE_UNDEAD = 19;

    private static double[] frequencies(int spellIndex, double max) {
        Stream s = Streams.seeded(7).stream("magic-damage", 1);
        double[] f = new double[(int) max + 2];
        for (int i = 0; i < DRAWS; i++) {
            f[Magic.spellDamage(s, spellIndex, max)]++;
        }
        for (int i = 0; i < f.length; i++) {
            f[i] /= DRAWS;
        }
        return f;
    }

    private static void assertShape(double[] f, int top, double topWeight, String what) {
        double p = 1 / (top + topWeight);
        for (int v = 0; v < top; v++) {
            assertEquals(p, f[v], 0.01, what + ": " + v);
        }
        assertEquals(p * topWeight, f[top], 0.01, what + ": the maximum, " + top);
        assertEquals(0, f[top + 1], what + ": nothing above the maximum");
    }

    @Test
    void aWholeNumberMaximumComesUpHalfAsOften() {
        assertShape(frequencies(FIRE_STRIKE, 4.0), 4, 0.5, "fire strike");
        assertShape(frequencies(FIRE_BOLT, 6.0), 6, 0.5, "fire bolt");
        assertShape(frequencies(WATER_WAVE, 9.0), 9, 0.5, "water wave");
        assertShape(frequencies(CRUMBLE_UNDEAD, 8.0), 8, 0.5, "crumble undead");
        double[] strike = frequencies(FIRE_STRIKE, 4.0);
        assertTrue(strike[4] < strike[3] * 0.6, "the top value against the one below it: " + strike[4] + ", " + strike[3]);
    }

    @Test
    void aHalfMaximumAndFireBlastKeepUpstreamsDraw() {
        assertShape(frequencies(WIND_BOLT, 4.5), 4, 1, "wind bolt");
        assertShape(frequencies(FIRE_BLAST, 8.0), 8, 1, "fire blast");
    }

    /**
     * The chaos gauntlets' bolts at Jagex's one and a half more, a deliberate deviation (design §2, U204): wind bolt's 6
     * and earth bolt's 7, which upstream's one more never reaches, half-weighted; water bolt's 6.5 and fire bolt's 7.5
     * uniform, as upstream's 6 and 7 are (SpellHandler.java:1795-1800).
     */
    @Test
    void theGauntletsBoltsHitAsJagexs() {
        assertShape(frequencies(WIND_BOLT, 4.5 + Magic.CHAOS_BOLT_BONUS), 6, 0.5, "wind bolt with the gauntlets");
        assertShape(frequencies(WATER_BOLT, 5.0 + Magic.CHAOS_BOLT_BONUS), 6, 1, "water bolt with the gauntlets");
        assertShape(frequencies(EARTH_BOLT, 5.5 + Magic.CHAOS_BOLT_BONUS), 7, 0.5, "earth bolt with the gauntlets");
        assertShape(frequencies(FIRE_BOLT, 6.0 + Magic.CHAOS_BOLT_BONUS), 7, 1, "fire bolt with the gauntlets");
    }

    @Test
    void eachCastIsOneDrawOnItsStream() {
        Stream a = Streams.seeded(7).stream("magic-damage", 1);
        Stream b = Streams.seeded(7).stream("magic-damage", 1);
        for (int i = 0; i < 100; i++) {
            Magic.spellDamage(a, FIRE_BOLT, 6.0);
            b.nextInt(7);
        }
        assertEquals(a.nextInt(1000), b.nextInt(1000), "the streams in step");
    }
}
