package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.protocol.Isaac;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A channel's frames as a launcher's port carries them (docs/launcher-tunnel.md §4): the world's cut whole, an ISAAC
 * family's opcode ciphered toward the client, the client's encoded as they came, and the configs given another key.
 */
class ChannelFramesTest {

    /** A custom world's configs frame: its realm, then its RSA key, then settings after it. */
    static final byte[] CONFIGS;

    static {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write(0);
        b.write(0);
        b.write(19);
        b.writeBytes("Kimchi\n".getBytes(StandardCharsets.US_ASCII));
        b.write(1);
        b.writeBytes("65537\n99999999999\n".getBytes(StandardCharsets.US_ASCII));
        b.write(7);
        b.write(8);
        CONFIGS = b.toByteArray();
        CONFIGS[0] = (byte) (CONFIGS.length >> 8);
        CONFIGS[1] = (byte) CONFIGS.length;
    }

    @Test
    void the_worlds_frames_are_handed_on_whole_and_an_isaac_familys_opcode_ciphered() {
        List<byte[]> got = new ArrayList<>();
        ChannelFrames.Outbound custom = new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null);
        byte[] two = {0, 4, 1, 2, 0, 3, 5};
        for (byte b : two) {
            custom.feed(new byte[] {b}, 0, 1, got::add);
        }
        assertEquals(2, got.size());
        assertArrayEquals(new byte[] {0, 4, 1, 2}, got.get(0));
        assertArrayEquals(new byte[] {0, 3, 5}, got.get(1));
        got.clear();
        ChannelFrames.Outbound u16 = new ChannelFrames.Outbound(FrameReader.Framing.U16, null);
        u16.feed(new byte[] {0, 2, 9, 1, 0}, 0, 5, got::add);
        assertArrayEquals(new byte[] {0, 2, 9, 1}, got.get(0));
        got.clear();
        int[] keys = {1, 2, 3, 4};
        ChannelFrames.Outbound isaac = new ChannelFrames.Outbound(FrameReader.Framing.ISAAC, new Isaac(keys));
        byte[] big = new byte[2 + 200];
        big[0] = (byte) 160;
        big[1] = (byte) 200;
        big[2] = 77;
        isaac.feed(new byte[] {1, 33, 3, 9, 44, 8}, 0, 6, got::add);
        isaac.feed(big, 0, big.length, got::add);
        Isaac client = new Isaac(keys);
        assertEquals(3, got.size());
        assertEquals(33, client.decode(got.get(0)[1] & 0xFF), "a frame of the opcode alone");
        assertEquals(44, client.decode(got.get(1)[2] & 0xFF), "under 160 the opcode is the third byte");
        assertEquals(9, got.get(1)[1]);
        assertEquals(77, client.decode(got.get(2)[2] & 0xFF), "a two-byte length");
        isaac.feed(new byte[] {5, 1}, 0, 2, got::add);
        isaac.discardPartial();
        isaac.feed(new byte[] {1, 2}, 0, 2, got::add);
        assertEquals(4, got.size(), "a frame cut by a lost link is dropped, the next read whole");
    }

    @Test
    void an_isaac_familys_frame_of_no_opcode_goes_as_it_came() {
        int[] keys = {1, 2, 3, 4};
        ChannelFrames.Outbound o = new ChannelFrames.Outbound(FrameReader.Framing.ISAAC, new Isaac(keys));
        List<byte[]> got = new ArrayList<>();
        o.feed(new byte[] {(byte) 0xA0, 0x00, 0x01, 0x07}, 0, 4, got::add);
        Isaac c = new Isaac(keys);
        assertEquals(2, got.size());
        assertArrayEquals(new byte[] {(byte) 0xA0, 0x00}, got.get(0));
        assertArrayEquals(new byte[] {0x01, (byte) c.encode(0x07)}, got.get(1), "no cipher value spent on it");
    }

    @Test
    void the_clients_frames_are_encoded_as_they_came() {
        assertArrayEquals(new byte[] {1, 7}, ChannelFrames.encode(7, new byte[0], FrameReader.Head.ONE));
        assertArrayEquals(new byte[] {3, 2, 7, 1}, ChannelFrames.encode(7, new byte[] {1, 2}, FrameReader.Head.ONE));
        byte[] f = ChannelFrames.encode(7, new byte[300], FrameReader.Head.TWO);
        assertEquals(160 + 301 / 256, f[0] & 0xFF);
        assertEquals(301 % 256, f[1] & 0xFF);
        assertArrayEquals(new byte[] {0, 2, 7, 9}, ChannelFrames.encode(7, new byte[] {9}, FrameReader.Head.U16));
    }

    @Test
    void the_configs_carry_a_key_their_length_made_again() {
        byte[] f = CONFIGS;
        byte[] mine = ChannelFrames.withKey(f, BigInteger.valueOf(3), new BigInteger("123456789012345678901234567890"));
        assertEquals(mine.length, (mine[0] & 0xFF) << 8 | mine[1] & 0xFF);
        String s = new String(mine, StandardCharsets.ISO_8859_1);
        assertEquals(true, s.contains("\u00013\n123456789012345678901234567890\n\u0007\u0008"), s);
        assertEquals("\u0013Kimchi\n\u00013\n", s.substring(2, s.indexOf("123")), "the settings before the key kept");
        assertThrows(IllegalArgumentException.class, () -> ChannelFrames.withKey(new byte[] {0, 5, 19, 1, 2}, BigInteger.ONE, BigInteger.TWO));
    }

    @Test
    void the_configs_a_world_sends_at_a_join_carry_the_key_given() {
        BigInteger e = BigInteger.valueOf(3);
        BigInteger m = new BigInteger("123456789012345678901234567890");
        List<byte[]> got = new ArrayList<>();
        new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null, e, m).feed(CONFIGS, 0,
                CONFIGS.length, got::add);
        assertArrayEquals(ChannelFrames.withKey(CONFIGS, e, m), got.get(0));
        got.clear();
        new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null, e, m).feed(new byte[] {0, 4, 20, 1}, 0, 4, got::add);
        assertArrayEquals(new byte[] {0, 4, 20, 1}, got.get(0), "any other frame as it came");
    }
}
