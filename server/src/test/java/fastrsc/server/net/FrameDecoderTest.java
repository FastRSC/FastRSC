package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.Isaac;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.Test;

class FrameDecoderTest {

    private static List<Frame> feed(FrameDecoder d, String hex) {
        byte[] b = HexFormat.of().parseHex(hex);
        List<Frame> out = new ArrayList<>();
        d.feed(b, b.length, false, out::add);
        return out;
    }

    /** Its packet's buffer is one byte, unwritten (RSCProtocolDecoder.java:110): an empty payload of length 1. */
    @Test
    void a_config_request_is_three_bytes_and_an_empty_opcode_19() {
        List<Frame> f = feed(new FrameDecoder(), "000113");
        assertEquals(1, f.size());
        assertEquals(19, f.getFirst().opcode());
        assertEquals(0, f.getFirst().payload().length);
        assertEquals(1, f.getFirst().length());
        assertEquals(3, f.getFirst().wireBytes());
    }

    @Test
    void a_login_marks_the_connection_custom_and_later_frames_follow_the_u16_framing() {
        FrameDecoder d = new FrameDecoder();
        StringBuilder login = new StringBuilder("0030" + "00");
        for (int i = 0; i < 47; i++) {
            login.append("aa");
        }
        List<Frame> first = feed(d, login.toString());
        assertEquals(0, first.getFirst().opcode());
        assertEquals(47, first.getFirst().length());
        assertEquals(50, first.getFirst().wireBytes());
        List<Frame> next = feed(d, "0005" + "bb" + "01020304" + "0001" + "f8");
        assertEquals(2, next.size());
        assertEquals(0xbb, next.get(0).opcode());
        assertEquals(4, next.get(0).length());
        assertEquals(0xf8, next.get(1).opcode());
        assertEquals(3, next.get(1).wireBytes());
    }

    /**
     * A 235 client's login is read whole, its last byte back at the payload's end, and leaves the connection not known;
     * from its join each opcode comes off the cipher (RSCProtocolDecoder.java:74-85, :166-214).
     */
    @Test
    void a_joined_235_clients_opcodes_come_off_its_cipher() {
        FrameDecoder d = new FrameDecoder();
        List<Frame> login = feed(d, "04" + "cc" + "00" + "aabb");
        assertEquals(0, login.getFirst().opcode());
        assertEquals("aabbcc", HexFormat.of().formatHex(login.getFirst().payload()));
        assertEquals(4, login.getFirst().length());
        assertEquals(FrameDecoder.Client.UNKNOWN, d.client());
        int[] keys = {9, 8, 7, 6};
        Isaac client = new Isaac(keys);
        d.authentic(new Isaac(keys), fastrsc.server.protocol.Codecs.opcodeCheck(fastrsc.server.protocol.ClientProfile.Family.R235));
        assertEquals(FrameDecoder.Client.AUTHENTIC, d.client());
        int heartbeat = client.encode(67);
        int drop = client.encode(246);
        String frames = String.format("01%02x", heartbeat) + String.format("03%02x%02x%02x", 0x05, drop, 0x00);
        List<Frame> f = feed(d, frames);
        assertEquals(2, f.size());
        assertEquals(67, f.get(0).opcode());
        assertEquals(246, f.get(1).opcode());
        assertEquals("0005", HexFormat.of().formatHex(f.get(1).payload()));
        assertEquals(3, f.get(1).length());
    }

    private static String customFrame(int opcode, int n) {
        return String.format("%04x%02x", n + 1, opcode) + "00".repeat(n);
    }

    /**
     * A custom-framed first packet upstream's decoder cannot place leaves the connection without a client kind, for the
     * login handler's authentic branch: a login with fewer than 38 bytes after its opcode, a registration with 80 or
     * more, a RELOGIN (RSCProtocolDecoder.java:122-131).
     */
    @Test
    void a_first_frame_the_decoder_cannot_place_leaves_the_client_unknown() {
        int[][] unplaced = {{0, 36}, {2, 80}, {19, 60}, {1, 60}};
        for (int[] c : unplaced) {
            FrameDecoder d = new FrameDecoder();
            List<Frame> f = feed(d, customFrame(c[0], c[1]));
            assertEquals(c[0], f.getFirst().opcode());
            assertEquals(FrameDecoder.Client.UNKNOWN, d.client(), "opcode " + c[0]);
        }
        int[][] placed = {{0, 38}, {2, 78}, {5, 3}};
        for (int[] c : placed) {
            FrameDecoder d = new FrameDecoder();
            feed(d, customFrame(c[0], c[1]));
            assertEquals(FrameDecoder.Client.CUSTOM, d.client(), "opcode " + c[0]);
        }
    }

    @Test
    void a_frame_split_across_reads_waits_for_its_end() {
        FrameDecoder d = new FrameDecoder();
        feed(d, "000113");
        assertTrue(feed(d, "0004").isEmpty());
        assertTrue(feed(d, "4f0102").isEmpty());
        List<Frame> f = feed(d, "03");
        assertEquals(1, f.size());
        assertEquals(0x4f, f.getFirst().opcode());
        assertEquals(3, f.getFirst().length());
        assertEquals(6, f.getFirst().wireBytes());
    }

    /** A read larger than the buffer after a frame was taken from it: the buffer grows to hold what is left and the read. */
    @Test
    void a_large_read_after_a_frame_grows_the_buffer_to_fit() {
        FrameDecoder d = new FrameDecoder();
        feed(d, "000113");
        StringBuilder big = new StringBuilder(customFrame(0x2d, 8000));
        big.append(customFrame(0x43, 0));
        List<Frame> f = feed(d, big.toString());
        assertEquals(2, f.size());
        assertEquals(8000, f.get(0).payload().length);
        assertEquals(0x43, f.get(1).opcode());
    }

    /**
     * A zero length at the stream's head is never read past, in any framing (RSCProtocolDecoder.java:120, :160, :330):
     * once more is waiting than any frame takes, what follows is dropped, as upstream keeps it unread.
     */
    @Test
    void a_zero_length_head_is_stuck_for_good_and_what_follows_is_dropped() {
        for (String head : new String[] {"0000", "000113" + "0000"}) {
            FrameDecoder d = new FrameDecoder();
            List<Frame> before = feed(d, head);
            byte[] flood = new byte[8192];
            java.util.Arrays.fill(flood, (byte) 0x05);
            List<Frame> out = new ArrayList<>();
            for (int i = 0; i < 64 && !d.stalled(); i++) {
                d.feed(flood, flood.length, false, out::add);
            }
            assertTrue(d.stalled(), head);
            assertTrue(out.isEmpty(), head);
            for (int i = 0; i < 1000; i++) {
                d.feed(flood, flood.length, false, out::add);
            }
            assertTrue(out.isEmpty(), head);
            assertEquals(head.length() > 4 ? 1 : 0, before.size(), head);
        }
    }

    /** An ISAAC family's frame of length zero, one byte or two, stalls the stream as the custom one's does. */
    @Test
    void an_authentic_zero_length_stalls_and_a_long_wait_for_a_real_frame_does_not() {
        for (String head : new String[] {"00", "a000"}) {
            FrameDecoder d = new FrameDecoder();
            d.authentic(new Isaac(new int[] {1, 2, 3, 4}),
                    fastrsc.server.protocol.Codecs.opcodeCheck(fastrsc.server.protocol.ClientProfile.Family.R235));
            feed(d, head);
            byte[] flood = new byte[70_000];
            java.util.Arrays.fill(flood, (byte) 0x05);
            d.feed(flood, flood.length, false, f -> {});
            assertTrue(d.stalled(), head);
        }
        FrameDecoder d = new FrameDecoder();
        feed(d, "000113");
        // A custom frame of 65535 waits for its end, and comes out whole.
        byte[] head = HexFormat.of().parseHex("ffff05");
        List<Frame> out = new ArrayList<>();
        d.feed(head, head.length, false, out::add);
        byte[] rest = new byte[65534 + 3];
        rest[65534] = 0;
        rest[65535] = 1;
        rest[65536] = 0x43;
        d.feed(rest, rest.length, false, out::add);
        assertEquals(2, out.size());
        assertEquals(65534, out.get(0).payload().length);
        assertEquals(0x43, out.get(1).opcode());
        assertTrue(!d.stalled());
    }
}
