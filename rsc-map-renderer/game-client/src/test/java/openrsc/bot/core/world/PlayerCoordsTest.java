package openrsc.bot.core.world;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;
import openrsc.bot.api.MutablePlayer;
import org.junit.jupiter.api.Test;

class PlayerCoordsTest {

    @Test
    void aViewAlignsAsWithBoxedSets() {
        Random rnd = new Random(3);
        for (int trial = 0; trial < 20_000; trial++) {
            int m = rnd.nextInt(trial % 7 == 0 ? 120 : 12);
            List<MutablePlayer> held = new ArrayList<>(m);
            Set<Integer> used = new HashSet<>();
            int range = rnd.nextBoolean() ? 40 : PlayerCoords.INDICES;
            while (held.size() < m && used.size() < range) {
                int idx = rnd.nextInt(range);
                if (used.add(idx)) {
                    held.add(new MutablePlayer(idx, 100 + rnd.nextInt(33) - 16, 600 + rnd.nextInt(33) - 16, 0));
                }
            }
            int count = Math.max(0, held.size() + rnd.nextInt(5) - 2);
            byte[] kind = new byte[count];
            for (int i = 0; i < count; i++) {
                kind[i] = (byte) rnd.nextInt(4);
            }
            Set<Integer> resent = new HashSet<>();
            long[] bits = new long[PlayerCoords.INDICES / 64];
            for (int n = rnd.nextInt(6); n > 0; n--) {
                int idx = rnd.nextBoolean() && !held.isEmpty()
                        ? held.get(rnd.nextInt(held.size())).serverIndex()
                        : rnd.nextInt(range);
                resent.add(idx);
                bits[idx >>> 6] |= 1L << idx;
            }
            assertArrayEquals(
                    LegacyPlayerCoords.align(kind, count, held, resent, 100, 600),
                    PlayerCoords.align(kind, count, held, bits, 100, 600),
                    "trial " + trial);
        }
    }

    @Test
    void aBodyDecodesAsWithBoxedSets() {
        Random rnd = new Random(5);
        for (int trial = 0; trial < 20_000; trial++) {
            int wireCount = rnd.nextInt(6);
            byte[] bytes = new byte[1 + rnd.nextInt(24)];
            rnd.nextBytes(bytes);
            ByteBuf body = Unpooled.wrappedBuffer(bytes);
            int totalBits = bytes.length * 8;
            LegacyPlayerCoords.Decoded was = LegacyPlayerCoords.decode(body, 0, totalBits, wireCount, wireCount);
            PlayerCoords.Decoded now = PlayerCoords.decode(body, 0, totalBits, wireCount, wireCount);
            if (was == null) {
                assertNull(now, "trial " + trial);
                continue;
            }
            assertEquals(was.count(), now.count());
            assertArrayEquals(was.kind(), now.kind());
            assertArrayEquals(was.value(), now.value());
            assertEquals(was.spawns().toString(), now.spawns().toString());
            long[] bits = now.resent();
            for (int idx = 0; idx < PlayerCoords.INDICES; idx++) {
                assertEquals(was.resent().contains(idx), (bits[idx >>> 6] & (1L << idx)) != 0, "index " + idx);
            }
        }
    }

    @Test
    void aSpawnListNamingAnIndexTwiceIsUndecodable() {
        ByteBuf body = Unpooled.buffer();
        long[] spawn = {spawnBits(7), spawnBits(7)};
        // No held players, then two spawns of index 7: 54 bits, padded to 7 bytes.
        long packed = (spawn[0] << 27) | spawn[1];
        packed <<= 64 - 54;
        body.writeLong(packed);
        body.writerIndex(7);
        assertNull(PlayerCoords.decode(body, 0, 56, 0, 0));
        assertNull(LegacyPlayerCoords.decode(body, 0, 56, 0, 0), "the premise: it was refused before too");
    }

    private static long spawnBits(int index) {
        return (long) index << 16;
    }
}
