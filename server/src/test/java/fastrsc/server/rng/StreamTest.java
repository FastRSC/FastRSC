package fastrsc.server.rng;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

class StreamTest {

    @Test
    void the_key_is_splitmix64s_first_two_outputs() {
        SplittableRandom r = new SplittableRandom(1234);
        assertEquals(r.nextLong(), Streams.mix64(1234 + 0x9e3779b97f4a7c15L));
        assertEquals(r.nextLong(), Streams.mix64(1234 + 2 * 0x9e3779b97f4a7c15L));
    }

    @Test
    void a_draw_is_siphash_of_the_purpose_owner_and_counter() {
        long k0 = Streams.mix64(7 + 0x9e3779b97f4a7c15L);
        long k1 = Streams.mix64(7 + 2 * 0x9e3779b97f4a7c15L);
        Streams set = Streams.seeded(7);
        for (String purpose : List.of("npc-roam", "pid-shuffle", "a", "plugin:authentic.defaults.Default")) {
            Stream s = set.stream(purpose, 1358);
            for (long i = 0; i < 20; i++) {
                byte[] name = purpose.getBytes(StandardCharsets.UTF_8);
                ByteBuffer m = ByteBuffer.allocate(name.length + 17);
                m.put(name).put((byte) 0).putLong(1358).putLong(i);
                long want = SipHash.hash(k0, k1, m.array(), 0, m.capacity());
                assertEquals(want, s.value(i), purpose + " draw " + i);
            }
        }
    }

    @Test
    void siphash_matches_the_paper_vector() {
        byte[] key = new byte[16];
        byte[] msg = new byte[15];
        for (int i = 0; i < 16; i++) {
            key[i] = (byte) i;
        }
        for (int i = 0; i < 15; i++) {
            msg[i] = (byte) i;
        }
        // SipHash-2-4 paper, Appendix A: 15-byte message, key 00..0f.
        assertEquals(0xa129ca6149be45e5L, SipHash.hash(SipHash.le64(key, 0), SipHash.le64(key, 8), msg, 0, 15));
    }

    @Test
    void the_digest_lists_each_stream_drawn_in_its_span_once() {
        Streams set = Streams.seeded(1);
        set.stream("b", 2).nextInt(10);
        set.stream("a", 5).nextDouble();
        set.stream("b", 2).nextInt();
        List<Streams.Row> rows = set.drawn(true);
        assertEquals(List.of(new Streams.Row("a", 5, 2), new Streams.Row("b", 2, 2)), rows);
        assertTrue(set.drawn(true).isEmpty());
        set.stream("a", 5).nextBoolean();
        assertEquals(List.of(new Streams.Row("a", 5, 3)), set.drawn(true));
    }
}
