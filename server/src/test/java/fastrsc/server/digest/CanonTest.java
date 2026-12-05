package fastrsc.server.digest;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.HexFormat;
import org.junit.jupiter.api.Test;

/** The worked examples of record/replay §10.6. */
class CanonTest {

    @Test
    void an_npc_entity_hashes_as_the_spec_works_it() {
        Canon c = new Canon();
        for (long v : new long[] {0, 401, 413, 11, 142}) {
            c.writeVarint(v);
        }
        c.writeBool(false);
        c.writeVarint(0);
        c.writeVarint(-1);
        c.writeVarint(0);
        assertEquals("00a206ba06169c0200000100", HexFormat.of().formatHex(c.bytes()));
        assertEquals(0x2deee8d2554c0762L, c.hash(Digest.NPCS));
    }

    @Test
    void an_rng_row_hashes_as_the_spec_works_it() {
        Canon c = new Canon();
        c.writeString("npc-roam");
        c.writeVarint(1358);
        c.writeVarint(42);
        assertEquals("106e70632d726f616d9c1554", HexFormat.of().formatHex(c.bytes()));
        assertEquals(0x9041c777f6ce8848L, c.hash(Digest.RNG));
    }

    @Test
    void varints_are_zigzag_leb128() {
        Canon c = new Canon();
        c.writeVarint(0);
        c.writeVarint(-1);
        c.writeVarint(1);
        c.writeVarint(64);
        assertEquals("00010280" + "01", HexFormat.of().formatHex(c.bytes()));
    }
}
