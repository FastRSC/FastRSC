package fastrsc.harness.wire;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * The frame boundaries of one connection's byte stream, extended as the stream grows. Line references
 * are upstream at 273e630b6.
 *
 * <p>Server to client on the custom protocol: the session ID raw (RSCSessionIdSender.java:39), the
 * config block as a frame (opcode 19), the login response as one raw byte
 * (LoginPacketHandler.java:545), then frames: a u16 length counting the whole frame, the opcode and
 * the payload (RSCProtocolEncoderMain.java:42).
 *
 * <p>Client to server on the custom protocol: a u16 length counting the opcode and payload, then those
 * (RSCProtocolDecoder.java:329).
 *
 * <p>An authentic client (196 to 203, 235) frames both ways with a length of one byte below 160, else two
 * ({@code (b0 - 160) * 256 + b1}), counting the opcode and payload; a one-byte-length frame of more
 * than the opcode carries its last payload byte before the opcode (RSCProtocolEncoderMain.java:60-97,
 * RSCProtocolDecoder.java:150-171). Its login is framed so with a plain opcode
 * (RSCProtocolDecoder.java:41-90); every frame after it codes its opcode with the ISAAC stream of the
 * login's keys, one value per frame, each direction its own (LoginPacketHandler.java:209-213). Its
 * server stream is the session ID, the login response byte (LoginPacketHandler.java:201), then those frames.
 *
 * <p>A client of 93 to 177 frames so too, its opcodes in the clear both ways (RSCProtocolDecoder.java:239-306,
 * RSCProtocolEncoderMain.java:101-140), and its server stream is the session ID, {@code 00} and the response byte
 * (LoginPacketHandler.java:361, :370). One of 14 to 92 frames as the custom client does inbound, and outbound with a u16
 * length counting the opcode and payload only (RSCProtocolEncoderMain.java:141-151), its server stream {@code 00 00}
 * and the response byte (LoginPacketHandler.java:429, :438).
 *
 * <p>Which protocol a connection speaks shows in its first client byte: a custom frame's u16 length
 * starts with 0, an authentic one with its length (RSCProtocolDecoder.java:37-145 reads the first
 * frame as authentic first). A u16 frame the custom sniff does not take (a login of fewer than 38 bytes, a relogin,
 * a registration of 80 or more: RSCProtocolDecoder.java:115-131) is a client of 14 to 92. Its version, and that of one
 * of 93 to 177, are its login's (LoginPacketHandler.java:117-141, :415-416). An outbound index waits at the end of the
 * session ID until it is told ({@link #learn}), an authentic one until it knows the version, and one of 178 and up at the
 * end of the login response until it has the keys.
 */
public final class FrameIndex {

    private static final int CONFIG_OPCODE = 19;
    private static final int LOGIN_OPCODE = 0;
    /** An authentic client's reconnect, which logs in as its login does (LoginPacketHandler.java:102-103). */
    private static final int RELOGIN_OPCODE = 19;

    /** Which protocol a connection's client speaks, as far as its recording shows yet. */
    public enum ClientKind {
        UNKNOWN,
        CUSTOM,
        AUTHENTIC
    }

    /**
     * How to read one outbound stream: what its recording says about the connection.
     *
     * @param isaacKeys an authentic client's login keys, null until known
     * @param version the client's version from its login, which names its family's opcodes; {@link Opcodes#UNKNOWN} until
     *     known
     */
    public record OutInfo(int sessionIdWidth, ClientKind client, int[] isaacKeys, int version) {

        public static final OutInfo CUSTOM = new OutInfo(4, ClientKind.CUSTOM, null, Opcodes.UNKNOWN);
    }

    private enum Phase {
        SESSION,
        PRE_LOGIN,
        FRAMED,
        INBOUND_FIRST,
        INBOUND,
        AUTHENTIC_LOGIN,
        AWAIT_KEYS,
        ISAAC,
        CLEAR,
        U16_OUT,
        RAW
    }

    private final boolean outbound;
    private final int sessionIdWidth;
    private ClientKind client;
    private Isaac isaac;
    private int[] pendingKeys;
    private int version;
    private Phase phase;
    /** A client of 14 to 92: u16 frames both ways. */
    private boolean u16;
    private boolean loggedIn;
    private long pos;
    private int count;
    private long[] starts = new long[64];
    private int[] lengths = new int[64];
    private short[] opcodes = new short[64];
    private byte[] kinds = new byte[64];
    private String[] inNames = new String[64];

    private FrameIndex(boolean outbound, OutInfo info) {
        this.outbound = outbound;
        this.sessionIdWidth = info.sessionIdWidth();
        this.client = info.client();
        this.pendingKeys = info.isaacKeys();
        this.version = info.version();
        this.phase = outbound ? Phase.SESSION : Phase.INBOUND_FIRST;
    }

    public static FrameIndex outbound(OutInfo info) {
        return new FrameIndex(true, info);
    }

    /** A client stream, whose first byte says its protocol. */
    public static FrameIndex inbound() {
        return new FrameIndex(false, new OutInfo(0, ClientKind.UNKNOWN, null, Opcodes.UNKNOWN));
    }

    /**
     * What the recording has shown since this index was made: the client's protocol, and an authentic
     * client's keys and version. Only what is still unknown is taken.
     */
    public FrameIndex learn(ClientKind kind, int[] isaacKeys, int version) {
        if (client == ClientKind.UNKNOWN && kind != ClientKind.UNKNOWN) {
            client = kind;
        }
        if (pendingKeys == null && isaacKeys != null) {
            pendingKeys = isaacKeys.clone();
        }
        if (this.version == Opcodes.UNKNOWN) {
            this.version = version;
        }
        return this;
    }

    /** The protocol this index frames by, once it knows. */
    public ClientKind client() {
        return client;
    }

    /**
     * Frames the stream up to its end. A tail that may still grow into a frame stays pending, unless
     * {@code complete} says the stream ends there. A complete stream of a client not known to be
     * authentic frames as custom; an authentic one without keys stays raw past its login. Bytes let go
     * of before they were framed leave the rest raw.
     */
    public FrameIndex extend(StreamWindow s, boolean complete) {
        long len = s.end();
        if (pos < s.base()) {
            phase = Phase.RAW;
        }
        while (true) {
            long rem = len - pos;
            switch (phase) {
                case SESSION -> {
                    if (rem < sessionIdWidth && !complete) {
                        return this;
                    }
                    if (sessionIdWidth > 0 && rem > 0) {
                        add(Frame.Kind.SESSION_ID, pos, (int) Math.min(sessionIdWidth, rem), -1);
                    }
                    phase = Phase.PRE_LOGIN;
                }
                case PRE_LOGIN -> {
                    if (client == ClientKind.AUTHENTIC) {
                        if (version == Opcodes.UNKNOWN && pendingKeys == null && !complete) {
                            return this;
                        }
                        int width = responseWidth(pendingKeys, version);
                        if (rem < width && !complete || rem <= 0) {
                            return this;
                        }
                        add(Frame.Kind.LOGIN_RESPONSE, pos, (int) Math.min(width, rem), -1);
                        phase = afterLogin();
                    } else if (client == ClientKind.UNKNOWN && !complete) {
                        return this;
                    } else if (!preLoginCustom(s, rem, complete)) {
                        return this;
                    }
                }
                case FRAMED -> {
                    if (rem < 2) {
                        return this;
                    }
                    int length = u16(s, pos);
                    if (length < 3) {
                        phase = Phase.RAW;
                    } else if (length > rem) {
                        return this;
                    } else {
                        add(Frame.Kind.FRAME, pos, length, s.at(pos + 2) & 0xFF);
                    }
                }
                case INBOUND_FIRST -> {
                    if (rem <= 0) {
                        return this;
                    }
                    if (s.at(pos) != 0) {
                        client = ClientKind.AUTHENTIC;
                        phase = Phase.AUTHENTIC_LOGIN;
                    } else if (rem < 3 || u16(s, pos) + 2 > rem) {
                        if (!complete) {
                            return this;
                        }
                        client = ClientKind.CUSTOM;
                        phase = Phase.INBOUND;
                    } else {
                        u16 = retroLogin(u16(s, pos), s.at(pos + 2) & 0xFF);
                        client = u16 ? ClientKind.AUTHENTIC : ClientKind.CUSTOM;
                        phase = Phase.INBOUND;
                    }
                }
                case INBOUND -> {
                    if (rem < 3) {
                        return this;
                    }
                    int length = u16(s, pos);
                    if (length < 1) {
                        phase = Phase.RAW;
                    } else if (length + 2 > rem) {
                        return this;
                    } else {
                        int opcode = s.at(pos + 2) & 0xFF;
                        long at = pos;
                        add(Frame.Kind.FRAME, pos, length + 2, opcode);
                        inNames[count - 1] = Opcodes.in(u16, version, opcode, loggedIn);
                        if (u16 && !loggedIn && (opcode == LOGIN_OPCODE || opcode == RELOGIN_OPCODE) && version == Opcodes.UNKNOWN
                                && length - 1 >= 30) {
                            version = retroVersion((s.at(at + 31) & 0xFF) << 8 | s.at(at + 32) & 0xFF);
                        }
                        loggedIn |= opcode == LOGIN_OPCODE || u16 && opcode == RELOGIN_OPCODE;
                    }
                }
                case AUTHENTIC_LOGIN -> {
                    int header = authenticHeader(s, rem);
                    if (header == 0) {
                        return this;
                    }
                    int length = authenticLength(s, header);
                    if (length < 1) {
                        phase = Phase.RAW;
                    } else if (header + length > rem) {
                        return this;
                    } else {
                        long at = pos;
                        int opcode = s.at(pos + opcodeAt(header, length)) & 0xFF;
                        add(Frame.Kind.FRAME, pos, header + length, opcode);
                        inNames[count - 1] = Opcodes.in(true, version, opcode, false);
                        if (opcode == LOGIN_OPCODE || opcode == RELOGIN_OPCODE) {
                            loggedIn = true;
                            if (version == Opcodes.UNKNOWN && length >= 3) {
                                version = shortVersion(s, at, header, length);
                            }
                            phase = afterLogin();
                        }
                    }
                }
                case AWAIT_KEYS -> {
                    if (pendingKeys != null) {
                        isaac = new Isaac(pendingKeys);
                        phase = Phase.ISAAC;
                    } else if (version != Opcodes.UNKNOWN && version <= 177) {
                        phase = afterLogin();
                    } else if (complete) {
                        phase = Phase.RAW;
                    } else {
                        return this;
                    }
                }
                case CLEAR -> {
                    int header = authenticHeader(s, rem);
                    if (header == 0) {
                        return this;
                    }
                    int length = authenticLength(s, header);
                    if (length < 1) {
                        phase = Phase.RAW;
                    } else if (header + length > rem) {
                        return this;
                    } else {
                        int opcode = s.at(pos + opcodeAt(header, length)) & 0xFF;
                        add(Frame.Kind.FRAME, pos, header + length, opcode);
                        if (!outbound) {
                            inNames[count - 1] = Opcodes.in(true, version, opcode, true);
                        }
                    }
                }
                case U16_OUT -> {
                    if (rem < 2) {
                        return this;
                    }
                    int length = u16(s, pos);
                    if (length < 1) {
                        phase = Phase.RAW;
                    } else if (length + 2 > rem) {
                        return this;
                    } else {
                        add(Frame.Kind.FRAME, pos, length + 2, s.at(pos + 2) & 0xFF);
                    }
                }
                case ISAAC -> {
                    int header = authenticHeader(s, rem);
                    if (header == 0) {
                        return this;
                    }
                    int length = authenticLength(s, header);
                    if (length < 1) {
                        phase = Phase.RAW;
                    } else if (header + length > rem) {
                        return this;
                    } else {
                        int opcode = isaac.decode(s.at(pos + opcodeAt(header, length)) & 0xFF);
                        add(Frame.Kind.FRAME, pos, header + length, opcode);
                        if (!outbound) {
                            inNames[count - 1] = Opcodes.in(true, version, opcode, true);
                        }
                    }
                }
                case RAW -> {
                    return this;
                }
            }
        }
    }

    /**
     * The bytes an authentic client's login is answered with: the response byte, after {@code 00} for 93 to 177 and
     * {@code 00 00} below 93 (LoginPacketHandler.java:361, :370, :429, :438).
     */
    public static int responseWidth(int[] isaacKeys, int version) {
        return isaacKeys != null || version == Opcodes.UNKNOWN || version > 177 ? 1 : version >= 93 ? 2 : 3;
    }

    /**
     * Where an authentic stream goes past its login: the u16 frames of 14 to 92, the clear opcodes of 93 to 177, else the
     * keys' ISAAC opcodes once known.
     */
    private Phase afterLogin() {
        if (u16 || version != Opcodes.UNKNOWN && version < 93 && pendingKeys == null) {
            u16 = true;
            return outbound ? Phase.U16_OUT : Phase.INBOUND;
        }
        if (version >= 93 && version <= 177 && pendingKeys == null) {
            return Phase.CLEAR;
        }
        return Phase.AWAIT_KEYS;
    }

    /**
     * Whether a first u16 frame of {@code length} (its opcode's included) and {@code opcode} is one the custom sniff
     * leaves to the authentic login (RSCProtocolDecoder.java:121-131): a login under 38 bytes, a relogin, a registration of
     * 80 or more.
     */
    private static boolean retroLogin(int length, int opcode) {
        int payload = length - 1;
        return length != 1 && (opcode == LOGIN_OPCODE && payload < 38 || opcode == RELOGIN_OPCODE || opcode == 2 && payload >= 80);
    }

    /** {@code getVersion} of a retro login's protocol short (LoginPacketHandler.java:415-416, :971-1001). */
    private static int retroVersion(int protocol) {
        return switch (protocol) {
            case 1 -> 14;
            case 2 -> 16;
            case 3 -> 23;
            case 4 -> 26;
            case 5 -> 38;
            case 6 -> 39;
            default -> protocol;
        };
    }

    /**
     * The version an authentic login's first bytes give when they are a short of 93 to 177
     * (LoginPacketHandler.java:117-131); unknown for the later layouts, whose keys tell.
     */
    private static int shortVersion(StreamWindow s, long at, int header, int length) {
        int first;
        int second;
        if (header == 1) {
            // The payload's last byte travels before the opcode: the payload proper starts after the opcode.
            first = length > 2 ? s.at(at + 3) & 0xFF : s.at(at + 1) & 0xFF;
            second = length > 3 ? s.at(at + 4) & 0xFF : s.at(at + 1) & 0xFF;
        } else {
            first = s.at(at + 3) & 0xFF;
            second = s.at(at + 4) & 0xFF;
        }
        int v = first << 8 | second;
        return (first == 0 || first == 1) && second == 0 || v < 93 || v > 177 ? Opcodes.UNKNOWN : v;
    }

    /** The custom pre-login step: a config frame, or the login response; false when it must wait. */
    private boolean preLoginCustom(StreamWindow s, long rem, boolean complete) {
        if (rem <= 0 || (rem < 3 && !complete)) {
            return false;
        }
        int length = rem >= 3 ? u16(s, pos) : -1;
        if (length >= 3 && (s.at(pos + 2) & 0xFF) == CONFIG_OPCODE) {
            if (length > rem) {
                return false;
            }
            add(Frame.Kind.FRAME, pos, length, CONFIG_OPCODE);
        } else {
            add(Frame.Kind.LOGIN_RESPONSE, pos, 1, -1);
            phase = Phase.FRAMED;
        }
        return true;
    }

    /** The bytes of the authentic frame header at {@code pos}: 1 or 2, or 0 when not all there yet. */
    private int authenticHeader(StreamWindow s, long rem) {
        if (rem < 1) {
            return 0;
        }
        int b0 = s.at(pos) & 0xFF;
        if (b0 < 160) {
            return 1;
        }
        return rem < 2 ? 0 : 2;
    }

    private int authenticLength(StreamWindow s, int header) {
        int b0 = s.at(pos) & 0xFF;
        return header == 1 ? b0 : (b0 - 160) * 256 + (s.at(pos + 1) & 0xFF);
    }

    /** Where the opcode lies in an authentic frame: after a one-byte length, past the payload's last byte. */
    private static int opcodeAt(int header, int length) {
        return header == 1 && length > 1 ? 2 : header;
    }

    private void add(Frame.Kind kind, long start, int length, int opcode) {
        if (count == starts.length) {
            int n = count * 2;
            starts = Arrays.copyOf(starts, n);
            lengths = Arrays.copyOf(lengths, n);
            opcodes = Arrays.copyOf(opcodes, n);
            kinds = Arrays.copyOf(kinds, n);
            inNames = Arrays.copyOf(inNames, n);
        }
        starts[count] = start;
        lengths[count] = length;
        opcodes[count] = (short) opcode;
        kinds[count] = (byte) kind.ordinal();
        count++;
        pos = start + length;
    }

    private static int u16(StreamWindow s, long pos) {
        return ((s.at(pos) & 0xFF) << 8) | (s.at(pos + 1) & 0xFF);
    }

    /** The whole frames held: those framed so far, less those {@link #release} let go. */
    public int count() {
        return count;
    }

    /**
     * Lets go of the frames that start before {@code offset}: a stream window released there no longer
     * holds them whole. Indexes shift down by as many.
     */
    public void release(long offset) {
        int n = firstFrom(offset);
        if (n == 0) {
            return;
        }
        count -= n;
        System.arraycopy(starts, n, starts, 0, count);
        System.arraycopy(lengths, n, lengths, 0, count);
        System.arraycopy(opcodes, n, opcodes, 0, count);
        System.arraycopy(kinds, n, kinds, 0, count);
        System.arraycopy(inNames, n, inNames, 0, count);
        Arrays.fill(inNames, count, count + n, null);
    }

    /** Where the whole frames end: the start of the pending or raw tail. */
    public long framedTo() {
        return pos;
    }

    public long start(int i) {
        return starts[i];
    }

    public int length(int i) {
        return lengths[i];
    }

    public int opcode(int i) {
        return opcodes[i];
    }

    public Frame.Kind kind(int i) {
        return Frame.Kind.values()[kinds[i]];
    }

    /** The whole frame holding {@code offset}, or -1 when it lies in the tail. */
    public int indexAt(long offset) {
        int lo = 0;
        int hi = count - 1;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            if (offset < starts[mid]) {
                hi = mid - 1;
            } else if (offset >= starts[mid] + lengths[mid]) {
                lo = mid + 1;
            } else {
                return mid;
            }
        }
        return -1;
    }

    /** The first whole frame starting at or after {@code offset}; {@link #count()} when none. */
    public int firstFrom(long offset) {
        int lo = 0;
        int hi = count;
        while (lo < hi) {
            int mid = (lo + hi) >>> 1;
            if (starts[mid] < offset) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        return lo;
    }

    public Frame frame(StreamWindow s, int i) {
        int opcode = opcodes[i];
        String name = !outbound ? inNames[i] : opcode < 0 ? null : Opcodes.out(client == ClientKind.AUTHENTIC, version, opcode);
        byte[] bytes = s.copy(starts[i], starts[i] + lengths[i]);
        boolean authentic = client == ClientKind.AUTHENTIC && kind(i) == Frame.Kind.FRAME && !u16;
        int overhead = authentic ? ((bytes[0] & 0xFF) < 160 ? 2 : 3) : 3;
        return new Frame(kind(i), starts[i], opcode, name, bytes, overhead);
    }

    /**
     * The unit holding {@code offset} in the first {@code len} bytes of the stream: a whole frame, or the
     * tail. A tail that began before the window, or whose framing is not known yet, is raw from the
     * window's start; an authentic tail's opcode is not decoded, as that would step the ISAAC stream.
     */
    public Frame frameAt(StreamWindow s, long len, long offset) {
        int i = indexAt(offset);
        if (i >= 0) {
            return frame(s, i);
        }
        if (offset < pos || pos >= len) {
            return null;
        }
        long from = Math.max(pos, s.base());
        byte[] tail = s.copy(from, len);
        if (rawTail() || from > pos) {
            return new Frame(Frame.Kind.RAW, from, -1, null, tail);
        }
        if (phase == Phase.ISAAC) {
            return new Frame(Frame.Kind.PARTIAL, pos, -1, null, tail);
        }
        boolean authenticHeader = phase == Phase.AUTHENTIC_LOGIN || phase == Phase.CLEAR;
        int at = authenticHeader ? opcodeAt((tail[0] & 0xFF) < 160 ? 1 : 2, tail.length) : 2;
        int opcode = tail.length > at ? tail[at] & 0xFF : -1;
        boolean authentic = client == ClientKind.AUTHENTIC;
        String name = opcode < 0 ? null
                : outbound ? Opcodes.out(authentic, version, opcode) : Opcodes.in(authentic, version, opcode, loggedIn || phase == Phase.CLEAR);
        return new Frame(Frame.Kind.PARTIAL, pos, opcode, name, tail);
    }

    private boolean rawTail() {
        return switch (phase) {
            case RAW, AWAIT_KEYS, INBOUND_FIRST -> true;
            case PRE_LOGIN -> client != ClientKind.CUSTOM;
            default -> false;
        };
    }

    /** Every unit starting in {@code [from, to)}, the tail included, within the first {@code len} bytes of the stream. */
    public List<Frame> frames(StreamWindow s, long len, long from, long to) {
        List<Frame> out = new ArrayList<>();
        for (int i = firstFrom(from); i < count && starts[i] < to; i++) {
            out.add(frame(s, i));
        }
        if (pos < len && pos >= from && pos < to) {
            Frame tail = frameAt(s, len, pos);
            if (tail != null) {
                out.add(tail);
            }
        }
        return out;
    }

    public static List<Frame> decodeOut(byte[] bytes, int len, OutInfo info) {
        StreamWindow s = StreamWindow.of(bytes, len);
        return outbound(info).extend(s, true).frames(s, len, 0, len);
    }

    public static List<Frame> decodeIn(byte[] bytes, int len) {
        StreamWindow s = StreamWindow.of(bytes, len);
        return inbound().extend(s, true).frames(s, len, 0, len);
    }

    /** A client stream with its authentic login's keys and version: the frames after the login decoded and named. */
    public static List<Frame> decodeIn(byte[] bytes, int len, int[] isaacKeys, int version) {
        StreamWindow s = StreamWindow.of(bytes, len);
        return inbound().learn(ClientKind.UNKNOWN, isaacKeys, version).extend(s, true).frames(s, len, 0, len);
    }
}
