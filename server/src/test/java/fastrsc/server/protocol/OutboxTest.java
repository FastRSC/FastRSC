package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class OutboxTest {

    private static byte[] bytes(int... b) {
        byte[] out = new byte[b.length];
        for (int i = 0; i < b.length; i++) {
            out[i] = (byte) b[i];
        }
        return out;
    }

    /**
     * A string and a zero-quoted string are their UTF-8 bytes with upstream's terminators, written after a buffer's worth
     * of bytes, as many as grow it: ASCII, Latin-1, a CJK char, a pair of surrogates, a lone one, and an empty string.
     */
    @Test
    void strings_are_their_utf8_bytes() {
        String[] cases = {"", "hello", "caf\u00e9", "\u4f60\u597d", "a\ud83d\ude00b", "x\ud800y", "@ran@Bank of RuneScape", "\u007f\u0080"};
        for (int pad : new int[] {0, 509, 511}) {
            for (String c : cases) {
                Outbox o = new Outbox();
                for (int i = 0; i < pad; i++) {
                    o.writeByte(7);
                }
                o.writeString(c).writeZeroQuoted(c);
                byte[] utf8 = c.getBytes(java.nio.charset.StandardCharsets.UTF_8);
                java.io.ByteArrayOutputStream want = new java.io.ByteArrayOutputStream();
                for (int i = 0; i < pad; i++) {
                    want.write(7);
                }
                want.writeBytes(utf8);
                want.write(10);
                want.write(0);
                want.writeBytes(utf8);
                want.write(0);
                assertArrayEquals(want.toByteArray(), o.take(), "\"" + c + "\" after " + pad);
            }
        }
    }

    /** A recorded SEND_PLAYER_COORDS for (122, 647), sprite 0, no players: 11 + 13 + 4 + 8 bits. */
    @Test
    void player_coords_pack_big_endian() {
        Outbox o = new Outbox();
        o.startBits().writeBits(122, 11).writeBits(647, 13).writeBits(0, 4).writeBits(0, 8).finishBits();
        assertArrayEquals(bytes(0x0f, 0x42, 0x87, 0x00, 0x00), o.take());
    }

    /** {@code PacketBuilder.writeBits} on its payload's array (PacketBuilder.java:208-241): ORed into zeroed bytes. */
    private static int upstreamWriteBits(byte[] payload, int bitPosition, int value, int numBits) {
        int[] mask = new int[33];
        for (int i = 0; i < 32; i++) {
            mask[i] = (1 << i) - 1;
        }
        mask[32] = -1;
        int bytePos = bitPosition >> 3;
        int offset = 8 - (bitPosition & 7);
        bitPosition += numBits;
        for (; numBits > offset; offset = 8) {
            payload[bytePos] = (byte) (payload[bytePos] | (value >> (numBits - offset)) & mask[offset]);
            bytePos++;
            numBits -= offset;
        }
        if (numBits == offset) {
            payload[bytePos] = (byte) (payload[bytePos] | value & mask[offset]);
        } else {
            payload[bytePos] = (byte) (payload[bytePos] | (value & mask[numBits]) << (offset - numBits));
        }
        return bitPosition;
    }

    /** Bytes, then bit sections of every width and any value, then bytes, as upstream's builder writes them. */
    @Test
    void bits_are_upstreams_at_every_width() {
        java.util.Random random = new java.util.Random(5);
        for (int round = 0; round < 20_000; round++) {
            Outbox o = new Outbox();
            byte[] want = new byte[4096];
            int at = 0;
            for (int section = random.nextInt(4); section >= 0; section--) {
                for (int n = random.nextInt(4); n > 0; n--) {
                    int b = random.nextInt(256);
                    o.writeByte(b);
                    want[at++] = (byte) b;
                }
                o.startBits();
                int bit = at * 8;
                for (int n = random.nextInt(40); n > 0; n--) {
                    int width = 1 + random.nextInt(32);
                    int value = random.nextInt();
                    o.writeBits(value, width);
                    bit = upstreamWriteBits(want, bit, value, width);
                }
                o.finishBits();
                at = (bit + 7) / 8;
            }
            assertArrayEquals(java.util.Arrays.copyOf(want, at), o.take(), "round " + round);
        }
    }

    /** The recorded unlocked-appearances payload: six counts, then 43 skin bits, the first five set. */
    @Test
    void unlocked_appearances_match_the_recording() {
        boolean[] skins = new boolean[43];
        for (int i = 0; i < 5; i++) {
            skins[i] = true;
        }
        Outbox o = new Outbox();
        o.send(new Outbound.UnlockedAppearances(skins));
        assertArrayEquals(bytes(0x00, 0x21, 0xfa, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x2b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0xf8, 0, 0, 0, 0, 0), o.take());
    }

    /**
     * A 235 client's frames: below 160 the payload's last byte before the opcode, a lone opcode after a length of 1,
     * from 160 two length bytes; each opcode plus the cipher's next value at the take, in order.
     */
    @Test
    void a_235_frame_moves_its_last_byte_and_encodes_its_opcode() {
        int[] keys = {1, 2, 3, 4};
        Isaac cipher = new Isaac(keys);
        Outbox o = new Outbox();
        o.authentic(new Isaac(keys), fastrsc.server.protocol.ClientProfile.Family.R235);
        o.send(new Outbound.TradeWindow(0x0102));
        o.send(new Outbound.LogoutConfirm());
        byte[] big = new byte[200];
        big[0] = 7;
        o.send(new Outbound.Built(48, big));
        byte[] out = o.take();
        byte[] expected = new byte[4 + 2 + 3 + 200];
        expected[0] = 3;
        expected[1] = 0x02;
        expected[2] = (byte) cipher.encode(92);
        expected[3] = 0x01;
        expected[4] = 1;
        expected[5] = (byte) cipher.encode(4);
        expected[6] = (byte) (201 / 256 + 160);
        expected[7] = (byte) 201;
        expected[8] = (byte) cipher.encode(48);
        expected[9] = 7;
        assertArrayEquals(expected, out);
    }

    /**
     * A tap sees each flush's bytes before ISAAC encodes their opcodes, and the client is sent the same bytes as without
     * one. A deliberate deviation (design §2, D-map-link).
     */
    @Test
    void a_tap_sees_the_frames_before_the_cipher_and_changes_none() {
        int[] keys = {1, 2, 3, 4};
        Outbox plain = new Outbox();
        plain.authentic(new Isaac(keys), fastrsc.server.protocol.ClientProfile.Family.R235);
        Outbox tapped = new Outbox();
        tapped.authentic(new Isaac(keys), fastrsc.server.protocol.ClientProfile.Family.R235);
        java.io.ByteArrayOutputStream seen = new java.io.ByteArrayOutputStream();
        tapped.tap = (b, n) -> seen.write(b, 0, n);
        for (Outbox o : new Outbox[] {plain, tapped}) {
            o.send(new Outbound.TradeWindow(0x0102));
            o.send(new Outbound.LogoutConfirm());
        }
        byte[] sent = tapped.take();
        assertArrayEquals(plain.take(), sent);
        assertArrayEquals(bytes(3, 0x02, 92, 0x01, 1, 4), seen.toByteArray());
        for (Outbox o : new Outbox[] {plain, tapped}) {
            o.send(new Outbound.LogoutConfirm());
        }
        byte[] lent = tapped.lend();
        byte[] other = plain.lend();
        assertArrayEquals(java.util.Arrays.copyOf(other, plain.lent()), java.util.Arrays.copyOf(lent, tapped.lent()));
        assertArrayEquals(bytes(3, 0x02, 92, 0x01, 1, 4, 1, 4), seen.toByteArray());
    }

    /** A packet upstream's 235 generator has no opcode for is not sent, and spends no cipher value. */
    @Test
    void a_235_client_is_sent_nothing_for_a_custom_packet() {
        int[] keys = {5, 6, 7, 8};
        Isaac cipher = new Isaac(keys);
        Outbox o = new Outbox();
        o.authentic(new Isaac(keys), fastrsc.server.protocol.ClientProfile.Family.R235);
        o.send(new Outbound.ProgressBar(1, 2, 3));
        o.send(new Outbound.LogoutConfirm());
        assertArrayEquals(bytes(1, cipher.encode(4)), o.take());
    }

    @Test
    void a_bundle_is_an_npc_update() {
        Outbox o = new Outbox();
        o.send(new Outbound.StopSleep());
        assertFalse(o.sentViewUpdate());
        o.send(new Outbound.Built(79, new byte[] {0}));
        assertTrue(o.sentViewUpdate());
        o.take();
        assertFalse(o.sentViewUpdate());
    }

    /**
     * A tick of 100 KB, a crowd's items come into view, grows the buffers; once the ticks since send a few bytes each, the
     * two buffers the outbox lends in turn are small again, and every tick's bytes are lent whole.
     */
    @Test
    void the_buffers_a_crowd_grew_go_back_once_the_ticks_need_less() {
        Outbox o = new Outbox();
        byte[] big = new byte[100_000];
        java.util.Arrays.fill(big, (byte) 7);
        o.raw(big);
        byte[] lent = o.lend();
        assertTrue(lent.length >= 100_000);
        assertArrayEquals(big, java.util.Arrays.copyOf(lent, o.lent()));
        o.giveBack.accept(lent);
        int longest = 0;
        for (int tick = 0; tick < 600; tick++) {
            byte[] small = {(byte) tick, 1, 2, 3, 4, 5, 6, 7, 8, 9};
            o.raw(small);
            lent = o.lend();
            assertArrayEquals(small, java.util.Arrays.copyOf(lent, o.lent()));
            if (tick >= 500) {
                longest = Math.max(longest, lent.length);
            }
            o.giveBack.accept(lent);
        }
        assertTrue(longest <= 4096, "the buffers lent are " + longest + " bytes");
    }
}
