package fastrsc.tools.walklockstep;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.tools.walklockstep.Stretches.Stretch;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The stretches file reads as the walker writes it; a walk packet and the own coordinates frame are the custom client's. */
class StretchesTest {

    private static final String FILE = String.join("\n",
            "stretch\twild98_to_x\t1\t98\t110",
            "tick\t1\t99\t111\t99\t111\t100\t112",
            "tick\t2\t100\t112",
            "end\t100\t112\t2",
            "stretch\tother\t0\t5\t5",
            "tick\t1\t5\t6\t5\t6",
            "lost\t5\t6",
            "escape\t301\t111\t1\t-1\t0",
            "");

    @Test
    void reads() {
        Stretches s = Stretches.parse(FILE);
        assertEquals(2, s.stretches().size());
        Stretch a = s.stretches().getFirst();
        assertEquals("wild98_to_x", a.name());
        assertEquals(Stretches.tile(98, 110), a.expected(0));
        assertEquals(Stretches.tile(100, 112), a.expected(2));
        assertArrayEquals(new int[] {Stretches.tile(99, 111), Stretches.tile(100, 112)}, a.ticks().getFirst().walk());
        assertEquals(0, a.ticks().get(1).walk().length);
        assertEquals(2, a.endTicks());
        assertTrue(s.stretches().get(1).lost());
        Stretches.Escape e = s.escapes().getFirst();
        assertEquals(Stretches.tile(302, 110), e.target());
        assertTrue(e.diagonal());
    }

    @Test
    void refusesTicksOutOfOrder() {
        assertThrows(IllegalArgumentException.class, () -> Stretches.parse("stretch\tc\t0\t1\t1\ntick\t2\t1\t2\nend\t1\t2\t1\n"));
        assertThrows(IllegalArgumentException.class, () -> Stretches.parse("stretch\tc\t0\t1\t1\ntick\t1\t1\t2\n"));
    }

    @Test
    void samplesKeepTheNamedCases() {
        List<Stretch> all = new java.util.ArrayList<>();
        for (int i = 0; i < 100; i++) {
            all.add(new Stretch(i, i % 10 == 0 ? "wild98_to_" + i : "c" + i, 0, 0, List.of(), 0, 0, false));
        }
        List<Stretch> s = WalkLockstep.sample(all, 30);
        assertEquals(30, s.size());
        assertEquals(10, s.stream().filter(x -> x.name().startsWith(WalkLockstep.NAMED)).count());
        assertEquals(s, WalkLockstep.sample(all, 30));
    }

    @Test
    void walksAsTheClientSends() {
        int[] w = Stretches.parse(FILE).stretches().getFirst().ticks().getFirst().walk();
        assertArrayEquals(new byte[] {0, 99, 0, 111, 1, 1}, Bot.walkPayload(w));
        assertArrayEquals(new byte[] {0, 5, (byte) Bot.WALK, 1, 2, 3, 4}, Bot.frame(Bot.WALK, new byte[] {1, 2, 3, 4}));
        assertArrayEquals(new byte[] {1, 44, 0, 3, (byte) -3, (byte) -1}, Bot.walkPayload(
                new int[] {Stretches.tile(300, 3), Stretches.tile(297, 2)}));
        assertThrows(IllegalArgumentException.class, () -> Bot.walkPayload(new int[Bot.MAX_WALK + 1]));
    }

    /** The login's answer, then frames; the own coordinates frame read for the tile and sprite. */
    @Test
    void readsItsOwnTile() {
        Bot b = new Bot(null, 0);
        int x = 1234;
        int y = 3379;
        int sprite = 9;
        int bits = x << 21 | y << 8 | sprite << 4;
        byte[] coords = serverFrame(Bot.PLAYER_COORDS, new byte[] {(byte) (bits >>> 24), (byte) (bits >>> 16), (byte) (bits >>> 8),
                (byte) bits, 0});
        byte[] other = serverFrame(5, new byte[0]);
        byte[] all = new byte[1 + other.length + coords.length];
        all[0] = 0x40;
        System.arraycopy(other, 0, all, 1, other.length);
        System.arraycopy(coords, 0, all, 1 + other.length, coords.length);
        b.read(all);
        assertEquals(Stretches.tile(x, y), b.tile());
        assertTrue(b.fighting());
        assertThrows(IllegalStateException.class, () -> b.read(new byte[] {0, 9, 1}));
    }

    /** A frame the world sends: its length counts itself and the opcode. */
    private static byte[] serverFrame(int opcode, byte[] payload) {
        byte[] f = Bot.frame(opcode, payload);
        int length = payload.length + 3;
        f[0] = (byte) (length >> 8);
        f[1] = (byte) length;
        return f;
    }
}
