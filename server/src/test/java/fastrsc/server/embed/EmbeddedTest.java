package fastrsc.server.embed;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import org.junit.jupiter.api.Test;

class EmbeddedTest {

    private static byte[] bytes(int... v) {
        byte[] out = new byte[v.length];
        for (int i = 0; i < v.length; i++) {
            out[i] = (byte) v[i];
        }
        return out;
    }

    /** The reference's SavedCharactersTest pins these bytes for its {@code EmbeddedServer.saved()}. */
    @Test
    void saved_is_a_count_then_each_characters_saved_payload() {
        String json = "{\"b\":{\"mask\":0,\"hashes\":[]},"
                + "\"bot one\":{\"mask\":137,\"hashes\":[\"0102030405060708\",\"ffffffffffffffff\",\"0000000000000010\"]}}";
        byte[] want = bytes(
                2,
                1, 'b',
                0x00,
                7, 'b', 'o', 't', ' ', 'o', 'n', 'e',
                0x89, 0x01,
                0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10);
        assertArrayEquals(want, Embedded.encodeSaved(json));
    }

    @Test
    void no_saved_characters_is_a_count_of_zero() {
        assertArrayEquals(bytes(0), Embedded.encodeSaved("{}"));
    }

    @Test
    void a_mask_that_disagrees_with_its_hashes_is_refused() {
        assertThrows(IllegalStateException.class, () -> Embedded.encodeSaved("{\"b\":{\"mask\":3,\"hashes\":[\"0000000000000001\"]}}"));
    }
}
