// SPDX-License-Identifier: MIT
package openrsc.botlink;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class WireTest {

    @Test
    void the_preamble_names_protocol_2() {
        assertArrayEquals(new byte[] {'F', 'R', 'B', 'T', 2}, Wire.preamble());
    }

    @Test
    void varints_round_trip_at_every_edge() throws Exception {
        long[] values = {0, 1, 127, 128, 255, 16_383, 16_384, 2_097_151, 2_097_152, 1L << 35, Long.MAX_VALUE};
        for (long v : values) {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            Wire.writeUv(b, v);
            assertEquals(v, new Wire.In(b.toByteArray()).uv(), "varint " + v);
        }
        ByteArrayOutputStream one = new ByteArrayOutputStream();
        Wire.writeUv(one, 63L << 1);
        assertEquals(1, one.size(), "channels 0 to 63 cost one byte of head");
        ByteArrayOutputStream two = new ByteArrayOutputStream();
        Wire.writeUv(two, 64L << 1);
        assertEquals(2, two.size());
        assertThrows(IllegalArgumentException.class, () -> Wire.writeUv(new ByteArrayOutputStream(), -1));
    }

    @Test
    void the_reader_takes_frames_split_anywhere() throws Exception {
        ByteArrayOutputStream stream = new ByteArrayOutputStream();
        byte[] big = new byte[300];
        for (int i = 0; i < big.length; i++) {
            big[i] = (byte) i;
        }
        stream.writeBytes(Wire.frame(Wire.dataHead(70), big));
        stream.writeBytes(new Wire.Out().uv(5).control(Wire.BATCH));
        stream.writeBytes(Wire.frame(Wire.dataHead(0), new byte[0]));
        byte[] all = stream.toByteArray();
        for (int step = 1; step <= all.length; step++) {
            List<Wire.Reader.Frame> got = new ArrayList<>();
            Wire.Reader r = new Wire.Reader(Wire.MAX_FRAME);
            for (int at = 0; at < all.length; at += step) {
                r.feed(all, at, Math.min(step, all.length - at), got::add);
            }
            assertEquals(3, got.size(), "pieces of " + step);
            assertTrue(got.get(0).data());
            assertEquals(70, got.get(0).channel());
            assertArrayEquals(big, got.get(0).payload());
            assertEquals(Wire.BATCH, got.get(1).type());
            assertEquals(5, new Wire.In(got.get(1).payload()).uv());
            assertEquals(0, got.get(2).payload().length);
        }
    }

    @Test
    void a_frame_past_the_limit_or_a_field_past_its_frame_is_refused() {
        Wire.Reader r = new Wire.Reader(16);
        byte[] f = Wire.frame(0, new byte[17]);
        assertThrows(Wire.ProtocolException.class, () -> r.feed(f, 0, f.length, x -> {}));
        assertThrows(Wire.ProtocolException.class, () -> new Wire.In(new byte[] {5, 'a'}).str());
        assertThrows(Wire.ProtocolException.class, () -> new Wire.In(new byte[] {1, 2}).i64());
        byte[] endless = new byte[11];
        java.util.Arrays.fill(endless, (byte) 0x80);
        assertThrows(Wire.ProtocolException.class, () -> new Wire.In(endless).uv());
    }

    @Test
    void token_files_take_names_in_any_case_and_refuse_bad_lines(
            @org.junit.jupiter.api.io.TempDir java.nio.file.Path dir) throws Exception {
        java.nio.file.Path p = dir.resolve("tokens.tsv");
        java.nio.file.Files.writeString(p, "# tokens\nStress0001\tAbcdefghij0123456789\n\n");
        java.nio.file.Files.setPosixFilePermissions(
                p, java.nio.file.attribute.PosixFilePermissions.fromString("rw-------"));
        TokenFile t = TokenFile.load(p);
        assertEquals("Abcdefghij0123456789", t.token("stress0001"));
        assertEquals(null, t.token("Stress0002"));
        java.nio.file.Files.writeString(
                p, "Stress0001\tAbcdefghij0123456789\nStress0002\tAbcdefghij0123456789\n*\tZyxwvutsrq9876543210\n");
        TokenFile shared = TokenFile.load(p);
        assertEquals("Abcdefghij0123456789", shared.token("STRESS0002"), "accounts of one user share its session");
        assertEquals("Zyxwvutsrq9876543210", shared.token("Anyone"), "the * line opens every account not named");
        assertEquals(2, shared.sessions().size());
        java.nio.file.Files.writeString(p, "Stress0001\tshort\n");
        assertThrows(java.io.IOException.class, () -> TokenFile.load(p));
        java.nio.file.Files.writeString(p, "Stress0001\tAbcdefghij0123456789\n");
        java.nio.file.Files.setPosixFilePermissions(
                p, java.nio.file.attribute.PosixFilePermissions.fromString("rw-r--r--"));
        assertThrows(java.io.IOException.class, () -> TokenFile.load(p), "a token file others may read");
    }
}
