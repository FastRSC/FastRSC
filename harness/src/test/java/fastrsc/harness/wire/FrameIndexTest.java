package fastrsc.harness.wire;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.harness.Leases;
import java.util.List;
import org.junit.jupiter.api.Test;

class FrameIndexTest {

    private static final byte[] STREAM = Leases.concat(
            new byte[] {1, 2, 3, 4},
            Leases.frame(19, 9, 9),
            new byte[] {0},
            Leases.frame(79, 1, 2, 3),
            Leases.frame(234, 5),
            Leases.frame(248));

    @Test
    void customServerStream() {
        List<Frame> f = FrameIndex.decodeOut(STREAM, STREAM.length, FrameIndex.OutInfo.CUSTOM);
        assertEquals(6, f.size());
        assertEquals(Frame.Kind.SESSION_ID, f.get(0).kind);
        assertEquals(19, f.get(1).opcode);
        assertEquals(Frame.Kind.LOGIN_RESPONSE, f.get(2).kind);
        assertEquals(79, f.get(3).opcode);
        assertEquals("SEND_NPC_COORDS", f.get(3).name);
        assertEquals("SEND_UPDATE_PLAYERS", f.get(4).name);
        assertEquals("248 LOCKSTEP_TICK_END", f.get(5).label());
    }

    private static final StreamWindow WHOLE = StreamWindow.of(STREAM, STREAM.length);

    @Test
    void growingByteByByteFramesTheSame() {
        FrameIndex idx = FrameIndex.outbound(FrameIndex.OutInfo.CUSTOM);
        StreamWindow s = new StreamWindow(1);
        for (int len = 0; len < STREAM.length; len++) {
            s.append(STREAM, len, 1);
            idx.extend(s, false);
        }
        List<Frame> all = FrameIndex.decodeOut(STREAM, STREAM.length, FrameIndex.OutInfo.CUSTOM);
        assertEquals(all, idx.frames(s, STREAM.length, 0, STREAM.length));
    }

    @Test
    void anOffsetMapsToItsFrame() {
        FrameIndex idx = FrameIndex.outbound(FrameIndex.OutInfo.CUSTOM).extend(WHOLE, false);
        int at = 4 + 5 + 1 + 6 + 3;
        Frame f = idx.frameAt(WHOLE, STREAM.length, at);
        assertEquals(234, f.opcode);
        assertEquals(4 + 5 + 1 + 6, f.start);
        assertEquals(idx.count(), idx.firstFrom(STREAM.length));
        assertNull(idx.frameAt(WHOLE, STREAM.length, STREAM.length));
    }

    @Test
    void aReleasedWindowKeepsTheFramesAfterItsStart() {
        StreamWindow s = StreamWindow.of(STREAM, STREAM.length);
        FrameIndex idx = FrameIndex.outbound(FrameIndex.OutInfo.CUSTOM).extend(s, false);
        long bundle = 4 + 5 + 1;
        s.release(bundle + 1);
        idx.release(s.base());
        assertEquals(2, idx.count(), "the 79 started before the window");
        assertEquals(bundle + 6, idx.start(0));
        assertEquals(List.of(234, 248), idx.frames(s, s.end(), 0, s.end()).stream().map(f -> f.opcode).toList());
        assertEquals(234, idx.frameAt(s, s.end(), bundle + 7).opcode);
        assertEquals(-1, idx.indexAt(bundle + 2));
    }

    @Test
    void clientFramesKeepTheirNamesWhenEarlierOnesAreReleased() {
        byte[] in = Leases.concat(Leases.inFrame(19), Leases.inFrame(0, 1, 2), Leases.inFrame(4, 1));
        StreamWindow s = StreamWindow.of(in, in.length);
        FrameIndex idx = FrameIndex.inbound().extend(s, false);
        s.release(3 + 5);
        idx.release(s.base());
        assertEquals(List.of("CAST_ON_INVENTORY_ITEM"), idx.frames(s, s.end(), 0, s.end()).stream().map(f -> f.name).toList(),
                "framed after the login, as it was read");
    }

    @Test
    void aCutFrameIsPartial() {
        int len = STREAM.length - 4;
        StreamWindow s = StreamWindow.of(STREAM, len);
        FrameIndex idx = FrameIndex.outbound(FrameIndex.OutInfo.CUSTOM).extend(s, false);
        Frame tail = idx.frameAt(s, len, len - 1);
        assertEquals(Frame.Kind.PARTIAL, tail.kind);
        assertEquals(234, tail.opcode);
        assertEquals(3, tail.length());
    }

    @Test
    void anAuthenticStreamWithoutKeysStaysRawPastItsLoginResponse() {
        List<Frame> f = FrameIndex.decodeOut(STREAM, STREAM.length, new FrameIndex.OutInfo(8, FrameIndex.ClientKind.AUTHENTIC, null, Opcodes.UNKNOWN));
        assertEquals(3, f.size());
        assertEquals(8, f.get(0).length());
        assertEquals(Frame.Kind.LOGIN_RESPONSE, f.get(1).kind);
        assertEquals(Frame.Kind.RAW, f.get(2).kind);
    }

    private static final int[] KEYS = Leases.KEYS;

    @Test
    void isaacMatchesUpstreamsCipher() {
        // ISAACCipher.java at 273e630b6, seeded with KEYS: values 0-7, 255, 256, 511, 512 and 599.
        Isaac c = new Isaac(KEYS);
        int[] first = {0x357e6407, 0xc32e9f27, 0x0a8ef792, 0x90e25c9a, 0xe42eb2d0, 0x5440796e, 0x7eeca6fa, 0xb955dbb7};
        int[] values = new int[600];
        for (int i = 0; i < values.length; i++) {
            values[i] = c.next();
        }
        for (int i = 0; i < first.length; i++) {
            assertEquals(first[i], values[i], "value " + i);
        }
        assertEquals(0x41fe4c03, values[255]);
        assertEquals(0x86257b75, values[256]);
        assertEquals(0x824a526f, values[511]);
        assertEquals(0x5e089a8e, values[512]);
        assertEquals(0x5edde3d1, values[599]);
    }

    private static byte[] authenticFrame(Isaac isaac, int opcode, int... payload) {
        return Leases.authenticFrame(isaac::encode, opcode, payload);
    }

    private static byte[] authenticServerStream() {
        Isaac out = new Isaac(KEYS);
        return Leases.concat(
                new byte[] {1, 2, 3, 4},
                new byte[] {0},
                authenticFrame(out, 131, 0, 0, 'h', 'i'),
                authenticFrame(out, 79, new int[300]),
                authenticFrame(out, 234, 7),
                authenticFrame(out, 248));
    }

    @Test
    void anAuthenticServerStreamFramesWithItsLoginKeys() {
        byte[] stream = authenticServerStream();
        List<Frame> f = FrameIndex.decodeOut(stream, stream.length, new FrameIndex.OutInfo(4, FrameIndex.ClientKind.AUTHENTIC, KEYS, Opcodes.UNKNOWN));
        assertEquals(List.of(Frame.Kind.SESSION_ID, Frame.Kind.LOGIN_RESPONSE, Frame.Kind.FRAME, Frame.Kind.FRAME, Frame.Kind.FRAME,
                Frame.Kind.FRAME), f.stream().map(x -> x.kind).toList());
        assertEquals(List.of(131, 79, 234, 248), f.subList(2, 6).stream().map(x -> x.opcode).toList());
        assertEquals("131 SEND_SERVER_MESSAGE", f.get(2).label());
        assertEquals(4, f.get(2).payloadLength());
        assertEquals(302 + 1, f.get(3).length(), "a two-byte length");
        assertEquals(300, f.get(3).payloadLength());
        assertEquals("248 LOCKSTEP_TICK_END", f.get(5).label());
        assertEquals(0, f.get(5).payloadLength());
    }

    @Test
    void anAuthenticServerStreamWaitsForWhatTheRecordingShowsLater() {
        byte[] stream = authenticServerStream();
        StreamWindow s = new StreamWindow(1);
        FrameIndex idx = FrameIndex.outbound(new FrameIndex.OutInfo(4, FrameIndex.ClientKind.UNKNOWN, null, Opcodes.UNKNOWN));
        for (int len = 0; len < stream.length; len++) {
            s.append(stream, len, 1);
            idx.extend(s, false);
            if (len == 10) {
                assertEquals(1, idx.count(), "the session ID, then nothing until the protocol is known");
                idx.learn(FrameIndex.ClientKind.AUTHENTIC, null, Opcodes.UNKNOWN).extend(s, false);
                assertEquals(1, idx.count(), "the login response's width is the version's, or one with keys");
                assertEquals(Frame.Kind.RAW, idx.frameAt(s, s.end(), 5).kind);
                idx.learn(FrameIndex.ClientKind.CUSTOM, KEYS, Opcodes.UNKNOWN);
            }
        }
        assertEquals(FrameIndex.ClientKind.AUTHENTIC, idx.client(), "what was known stays");
        assertEquals(FrameIndex.decodeOut(stream, stream.length, new FrameIndex.OutInfo(4, FrameIndex.ClientKind.AUTHENTIC, KEYS, Opcodes.UNKNOWN)),
                idx.frames(s, stream.length, 0, stream.length));
    }

    @Test
    void anAuthenticClientStreamLogsInPlainThenCodesItsOpcodes() {
        Isaac out = new Isaac(KEYS);
        byte[] login = Leases.authenticFrame(op -> op, 0, 0, 0, 0, 0, 235, 9, 9);
        byte[] in = Leases.concat(login, authenticFrame(out, 187, 0, 120, 2, 200), authenticFrame(out, 67), authenticFrame(out, 38, 0, 'a', 0));
        List<Frame> f = FrameIndex.decodeIn(in, in.length, KEYS, Opcodes.UNKNOWN);
        assertEquals(List.of("LOGIN", "WALK_TO_POINT", "HEARTBEAT", "COMMAND"), f.stream().map(x -> x.name).toList());
        assertEquals(FrameIndex.ClientKind.AUTHENTIC, FrameIndex.inbound().extend(StreamWindow.of(in, in.length), false).client());
        List<Frame> noKeys = FrameIndex.decodeIn(in, in.length);
        assertEquals(List.of(Frame.Kind.FRAME, Frame.Kind.RAW), noKeys.stream().map(x -> x.kind).toList());
    }

    private static final FrameIndex.OutInfo R177 = new FrameIndex.OutInfo(4, FrameIndex.ClientKind.AUTHENTIC, null, 177);

    /** A server stream of 93 to 177: the session ID, {@code 00} and the response, then frames with clear opcodes. */
    private static byte[] clearServerStream() {
        return Leases.concat(
                new byte[] {1, 2, 3, 4},
                new byte[] {0, 0},
                Leases.authenticFrame(op -> op, 8, 'h', 'i'),
                Leases.authenticFrame(op -> op, 248, new int[300]),
                Leases.authenticFrame(op -> op, 255));
    }

    @Test
    void aServerStreamOf177HasClearOpcodesAfterItsTwoByteResponse() {
        byte[] stream = clearServerStream();
        List<Frame> f = FrameIndex.decodeOut(stream, stream.length, R177);
        assertEquals(List.of(Frame.Kind.SESSION_ID, Frame.Kind.LOGIN_RESPONSE, Frame.Kind.FRAME, Frame.Kind.FRAME, Frame.Kind.FRAME),
                f.stream().map(x -> x.kind).toList());
        assertEquals(2, f.get(1).length());
        assertEquals(List.of("8 SEND_SERVER_MESSAGE", "248 SEND_NPC_COORDS", "255 SEND_PLAYER_COORDS"),
                f.subList(2, 5).stream().map(Frame::label).toList());
        assertEquals(300, f.get(3).payloadLength());
    }

    @Test
    void aServerStreamOf177WaitsForItsVersion() {
        byte[] stream = clearServerStream();
        StreamWindow s = new StreamWindow(1);
        FrameIndex idx = FrameIndex.outbound(new FrameIndex.OutInfo(4, FrameIndex.ClientKind.AUTHENTIC, null, Opcodes.UNKNOWN));
        for (int len = 0; len < stream.length; len++) {
            s.append(stream, len, 1);
            idx.extend(s, false);
            if (len == 8) {
                assertEquals(1, idx.count());
                idx.learn(FrameIndex.ClientKind.AUTHENTIC, null, 177);
            }
        }
        assertEquals(FrameIndex.decodeOut(stream, stream.length, R177), idx.frames(s, stream.length, 0, stream.length));
    }

    @Test
    void aClientStreamOf177TakesItsVersionFromItsLogin() {
        byte[] login = Leases.authenticFrame(op -> op, 0, 0, 177, 0, 7, 1, 2, 3, 4, 5, 6, 7, 8);
        byte[] in = Leases.concat(login, Leases.authenticFrame(op -> op, 194, 0, 120, 2, 200), Leases.authenticFrame(op -> op, 5),
                Leases.authenticFrame(op -> op, 7, 'a', 10));
        List<Frame> f = FrameIndex.decodeIn(in, in.length);
        assertEquals(List.of("LOGIN", "WALK_TO_POINT", "HEARTBEAT", "COMMAND"), f.stream().map(x -> x.name).toList());
        assertEquals(List.of("LOGIN", "WALK_TO_POINT", "HEARTBEAT", "COMMAND"),
                FrameIndex.decodeIn(in, in.length, null, 177).stream().map(x -> x.name).toList(), "or the recording's");
    }

    /** A retro login: two bytes and a short and an int of the name hash, 20 of password, the protocol short (5 for 38, else the version). */
    private static byte[] retroLogin(int protocol) {
        int[] p = new int[30];
        p[28] = protocol >> 8;
        p[29] = protocol & 0xFF;
        return Leases.inFrame(0, p);
    }

    @Test
    void aClientStreamBelow93FramesAsTheCustomOneAndIsNamedByItsFamily() {
        byte[] in = Leases.concat(retroLogin(69), Leases.inFrame(255, 0, 120, 2, 200), Leases.inFrame(5));
        StreamWindow s = StreamWindow.of(in, in.length);
        FrameIndex idx = FrameIndex.inbound().extend(s, false);
        assertEquals(FrameIndex.ClientKind.AUTHENTIC, idx.client());
        assertEquals(List.of("LOGIN", "WALK_TO_POINT", "HEARTBEAT"), idx.frames(s, in.length, 0, in.length).stream().map(x -> x.name).toList());
        byte[] custom = Leases.concat(Leases.inFrame(0, new int[38]), Leases.inFrame(255));
        assertEquals(FrameIndex.ClientKind.CUSTOM, FrameIndex.inbound().extend(StreamWindow.of(custom, custom.length), false).client(),
                "a login of 38 bytes or more is the custom client's (RSCProtocolDecoder.java:121-123)");
    }

    @Test
    void aServerStreamBelow93AnswersWithThreeBytesThenFramesByU16() {
        byte[] stream = Leases.concat(new byte[] {0, 0, 0}, Leases.inFrame(223, 35), Leases.inFrame(8, 'h', 'i'));
        List<Frame> f = FrameIndex.decodeOut(stream, stream.length, new FrameIndex.OutInfo(0, FrameIndex.ClientKind.AUTHENTIC, null, 69));
        assertEquals(List.of(Frame.Kind.LOGIN_RESPONSE, Frame.Kind.FRAME, Frame.Kind.FRAME), f.stream().map(x -> x.kind).toList());
        assertEquals(3, f.get(0).length());
        assertEquals(List.of("223 SEND_INVENTORY_SIZE", "8 SEND_SERVER_MESSAGE"), f.subList(1, 3).stream().map(Frame::label).toList());
        assertEquals(2, f.get(2).payloadLength());
    }

    @Test
    void aCustomClientStreamSaysSo() {
        byte[] in = Leases.concat(Leases.inFrame(19), Leases.inFrame(0, 1, 2));
        assertEquals(FrameIndex.ClientKind.CUSTOM, FrameIndex.inbound().extend(StreamWindow.of(in, in.length), false).client());
    }

    @Test
    void clientFramesNameTheirOpcodesBeforeAndAfterLogin() {
        byte[] in = Leases.concat(Leases.inFrame(19), Leases.inFrame(0, 1, 2), Leases.inFrame(4, 1), Leases.inFrame(67));
        List<Frame> f = FrameIndex.decodeIn(in, in.length);
        assertEquals(List.of("CONFIG_REQUEST", "LOGIN", "CAST_ON_INVENTORY_ITEM", "HEARTBEAT"),
                f.stream().map(x -> x.name).toList());
    }

    @Test
    void hexWindowBracketsTheByte() {
        StreamWindow b = StreamWindow.of(new byte[] {0x00, 0x03, 0x12, 0x40}, 4);
        assertEquals("00 03 [12] 40", Hex.window(b, 4, 2, 32));
        assertEquals("… 03 [12] 40", Hex.window(b, 4, 2, 1));
        assertEquals("00 [03] 12 …", Hex.window(b, 4, 1, 1));
        assertEquals("00 03 12 40 [end]", Hex.window(b, 4, 4, 32));
        b.release(1);
        assertEquals("… 03 [12] 40", Hex.window(b, 4, 2, 32), "what the window let go of goes unshown");
    }

    @Test
    void aWindowComparesAndCopiesByStreamOffset() {
        StreamWindow a = StreamWindow.of(new byte[] {1, 2, 3, 4, 5}, 5);
        StreamWindow b = StreamWindow.of(new byte[] {9, 3, 4, 6}, 4);
        a.release(2);
        assertEquals(2, a.base());
        assertEquals(5, a.end());
        assertEquals(3, a.at(2));
        assertEquals(-1, a.mismatch(2, 4, b, 1, 3));
        assertEquals(2, a.mismatch(2, 5, b, 1, 4));
        assertEquals(0, a.mismatch(2, 2, b, 1, 2), "an empty range against a byte");
        assertEquals(List.of((byte) 4, (byte) 5), List.of(a.copy(3, 5)[0], a.copy(3, 5)[1]));
        a.append(new byte[] {6});
        assertEquals(6, a.end());
        a.release(10);
        assertEquals(6, a.base(), "never past the end");
    }
}
