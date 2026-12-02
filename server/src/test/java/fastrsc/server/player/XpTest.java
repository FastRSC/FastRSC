package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.login.SkillTable;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.nio.ByteBuffer;
import java.util.Arrays;
import org.junit.jupiter.api.Test;

/**
 * Experience as a world holds it ({@link Xp}): upstream's int without {@code uncapped_experience}; with it, a long that
 * only stops at its top, a deliberate deviation (design §2, D-uncapped-experience).
 */
class XpTest {

    private static final long TWO_31 = 1L << 31;
    private static final long TWO_32 = 1L << 32;

    @Test
    void uncappedAdditionsSaturateAtTheTopAndFloorAtZero() {
        assertEquals(Long.MAX_VALUE, Xp.add(true, Long.MAX_VALUE - 5, 100));
        assertEquals(Long.MAX_VALUE, Xp.add(true, Long.MAX_VALUE, Integer.MAX_VALUE));
        assertEquals(Long.MAX_VALUE, Xp.add(true, Long.MAX_VALUE, Long.MAX_VALUE));
        assertEquals(Long.MAX_VALUE - 1, Xp.add(true, Long.MAX_VALUE - 5, 4));
        assertEquals(0, Xp.add(true, 5, -10));
        assertEquals(0, Xp.add(true, 0, Long.MIN_VALUE));
        assertEquals(0, Xp.set(true, -1));
        assertEquals(Long.MAX_VALUE, Xp.set(true, Long.MAX_VALUE));
    }

    @Test
    void uncappedCountsOnPastTwoToThe31And32() {
        assertEquals(TWO_31, Xp.add(true, TWO_31 - 1, 1));
        assertEquals(TWO_31 + 99, Xp.add(true, TWO_31 - 1, 100));
        assertEquals(TWO_32, Xp.add(true, TWO_32 - 1, 1));
        assertEquals(TWO_32 + 99, Xp.add(true, TWO_32 - 1, 100));
        assertEquals(TWO_32 * 3, Xp.add(true, TWO_32 * 3 - Integer.MAX_VALUE, Integer.MAX_VALUE));
    }

    /** Without the switch, upstream's int: negative past 2^31 (Skills.java:212), back past zero at 2^32 (:213). */
    @Test
    void cappedWrapsAsUpstreamsInt() {
        assertEquals(Integer.MIN_VALUE, Xp.add(false, Integer.MAX_VALUE, 1));
        assertEquals(Integer.MIN_VALUE + 99, Xp.add(false, Integer.MAX_VALUE, 100));
        assertEquals(99, Xp.add(false, -1, 100));
        assertEquals(Integer.MAX_VALUE, Xp.add(false, Integer.MIN_VALUE, -1));
        assertEquals(-1, Xp.set(false, TWO_32 - 1));
        assertEquals(5, Xp.set(false, TWO_32 + 5));
        assertEquals(-5, Xp.fromInt(false, -5));
        assertEquals(TWO_32 - 5, Xp.fromInt(true, -5));
        for (long v : new long[] {0, 1, Integer.MAX_VALUE, Integer.MIN_VALUE, -1}) {
            assertEquals((int) v, Xp.asInt(v), "content reads upstream's int itself");
        }
        assertEquals(Integer.MAX_VALUE, Xp.asInt(TWO_31));
        assertEquals(Integer.MAX_VALUE, Xp.asInt(Long.MAX_VALUE));
    }

    @Test
    void theStoreKeepsTheTrueCountAndAWorldLoadsItAsItHoldsIt() {
        assertEquals(TWO_32 - 1, Xp.stored(-1));
        assertEquals(TWO_31, Xp.stored(Integer.MIN_VALUE));
        assertEquals(4000, Xp.stored(4000));
        assertEquals(Long.MAX_VALUE, Xp.stored(Long.MAX_VALUE));
        for (long held : new long[] {0, 4000, Integer.MAX_VALUE, Integer.MIN_VALUE, -294_967_296, -1}) {
            assertEquals(held, Xp.loaded(false, Xp.stored(held)), "an int round-trips: " + held);
        }
        assertEquals(TWO_31, Xp.loaded(true, Xp.stored(Integer.MIN_VALUE)));
        assertEquals(Long.MAX_VALUE, Xp.loaded(true, Long.MAX_VALUE));
        assertEquals(-1, Xp.loaded(false, Long.MAX_VALUE), "past an unsigned int, held at its top");
        assertEquals(-1, Xp.loaded(false, TWO_32));
    }

    /** The curve's levels as upstream gives them, and its limit for any count past its last step. */
    @Test
    void theLevelOfAHugeCountIsTheLimit() {
        for (long xp : new long[] {TWO_31, TWO_32 - 1, TWO_32, TWO_32 + 5, 400_000_000_000_000L, Long.MAX_VALUE}) {
            assertEquals(99, SkillTable.levelForExperience(xp, 99), "level of " + xp);
            assertEquals(99, SkillTable.levelForExperience(xp, 50, 99), "level of " + xp + " from 50");
        }
        for (int xp : new int[] {0, 331, 332, 13_034_376, 13_034_375, Integer.MAX_VALUE, Integer.MIN_VALUE, -1}) {
            assertEquals(SkillTable.levelForExperience(xp, 99), SkillTable.levelForExperience((long) xp, 99), "level of " + xp);
        }
        assertEquals(SkillTable.levelForExperience(-1, 140), SkillTable.levelForExperience(TWO_32 - 1, 140), "unsigned as upstream's");
        assertEquals(140, SkillTable.levelForExperience(Long.MAX_VALUE, 140));
    }

    /**
     * Each protocol's ceiling: an authentic client reads the int signed, the custom one unsigned. Without the switch every
     * value is an int, sent as its bits.
     */
    @Test
    void theWireValueIsHeldAtWhatEachClientShows() {
        long[] values = {0, 4000, Integer.MAX_VALUE, TWO_31, TWO_32 - 1, TWO_32, Long.MAX_VALUE, -1, Integer.MIN_VALUE};
        int[] authentic = {0, 4000, Integer.MAX_VALUE, Integer.MAX_VALUE, Integer.MAX_VALUE, Integer.MAX_VALUE, Integer.MAX_VALUE, -1,
            Integer.MIN_VALUE};
        int[] custom = {0, 4000, Integer.MAX_VALUE, Integer.MIN_VALUE, -1, -1, -1, -1, Integer.MIN_VALUE};
        java.util.List<fastrsc.server.protocol.Generator> generators = new java.util.ArrayList<>();
        for (var r : fastrsc.server.protocol.rev177.Revision.values()) {
            generators.add(fastrsc.server.protocol.rev177.Generator.of(r));
        }
        for (var r : fastrsc.server.protocol.rev203.Revision.values()) {
            generators.add(fastrsc.server.protocol.rev203.Generator.of(r));
        }
        generators.add(fastrsc.server.protocol.rev235.Generator.INSTANCE);
        int checked = 0;
        for (int i = 0; i < values.length; i++) {
            long v = values[i];
            assertEquals(authentic[i], Xp.authenticWire(v), "authentic " + v);
            assertEquals(custom[i], Xp.customWire(v), "custom " + v);
            for (fastrsc.server.protocol.Generator g : generators) {
                for (Outbound p : new Outbound[] {new Outbound.Stat(3, 99, 99, v), new Outbound.Experience(3, v),
                    new Outbound.ExperienceChange(3, 99, 99, v)}) {
                    byte[] frame = sent(g, p);
                    if (frame.length > 0) {
                        assertEquals(authentic[i], lastInt(frame), g + " " + p);
                        checked++;
                    }
                }
            }
            Outbox o = new Outbox();
            o.send(new Outbound.Stat(3, 99, 99, v));
            assertEquals(custom[i], lastInt(o.take()), "custom stat " + v);
            o.send(new Outbound.Experience(3, v));
            assertEquals(custom[i], lastInt(o.take()), "custom exp " + v);
            o.send(new Outbound.ExperienceChange(3, 99, 99, v));
            assertEquals(custom[i], lastInt(o.take()), "custom change " + v);
        }
        assertEquals(true, checked >= values.length * 3 * 3, "each authentic generator family sends them: " + checked);
    }

    private static byte[] sent(fastrsc.server.protocol.Generator g, Outbound p) {
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.U16, g);
        o.send(p);
        return o.take();
    }

    private static int lastInt(byte[] frame) {
        return ByteBuffer.wrap(Arrays.copyOfRange(frame, frame.length - 4, frame.length)).getInt();
    }
}
