package fastrsc.server.net;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * The hosted engine's link (docs/hosted-engine.md §2): a byte stream of frames, each a u32 length counting its type and
 * body, a u8 type, the body; big-endian, a string a u16 length and its UTF-8 bytes. Nothing here knows what carries the
 * stream: a Unix socket in a deployment ({@code EngineSocket}), memory in a host that drives the world.
 * A deliberate deviation (design §2, D-hosted-engine).
 *
 * <p>The engine sends {@link #HELLO} once, then {@link #COMMANDS}: a world's entries, each a kind, a seat the engine
 * numbers and a u16-sized body ({@link #OPEN}, {@link #CLOSE}, {@link #COMMAND}, {@link #DETACH}, {@link #MEMORY}). The server answers {@link #WELCOME}, then
 * sends each world's {@link #TICK} as the tick ends, and {@link #ERROR} before it closes a link that broke the protocol.
 */
public final class EngineFrames {

    /** The protocol this server speaks. */
    public static final int PROTOCOL = 10;
    /** The longest frame, type and body. */
    public static final int MAX_FRAME = 16 << 20;

    /** Engine to server: {@code u16 protocol}. */
    public static final int HELLO = 1;
    /**
     * Engine to server: {@code u16 world, u32 join, u32 count}, then each entry {@code u8 kind, u32 seat, u16 length,
     * body}: the join the world's WELCOME entry or its JOINED gave. A frame of an earlier join, on its way when the world
     * left the link, is let go.
     */
    public static final int COMMANDS = 2;
    /**
     * Engine to server: {@code u32 ask, u8 outcome, u64 version, u32 kept, u32 cap, str why, u32 length} and the tree's
     * JSON, {@code u8 part, u32 length} and the bytes: the answer to MEMORY ask {@code ask} (docs/hosted-engine.md §10.1),
     * its outcome {@link #MEMORY_DONE}, {@link #MEMORY_REFUSED}, {@link #MEMORY_NOT_HELD} or {@link #MEMORY_UNREADABLE};
     * the bytes what an edit asked of with no seat makes
     * of what the JVM holds of the store, by {@code part}: {@link #PART_BASE} its new base, {@link #PART_LOG} its log's
     * next part, {@link #MEMORY_LIVE} the user's memory as the engine holds it.
     */
    public static final int MEMORY_ANSWER = 3;

    /** A MEMORY answer's outcomes. */
    public static final int MEMORY_DONE = 1;

    public static final int MEMORY_REFUSED = 3;
    public static final int MEMORY_NOT_HELD = 4;
    public static final int MEMORY_UNREADABLE = 5;
    /**
     * A MEMORY answer's part: the user's memory where the engine holds it, the edit made there, a u64 version and its
     * bytes; written where what the JVM holds is of an earlier version.
     */
    public static final int MEMORY_LIVE = 2;

    /**
     * An entry: log the seat in, {@code str username, str token, str address, u16 interests}, the address the user's own,
     * the interests what its bot cares about ({@link #INTEREST}).
     */
    public static final int OPEN = 1;
    /** An entry: the seat's connection closes, as a client's socket does; no body. */
    public static final int CLOSE = 2;
    /** An entry: a typed command, {@code u8 kind} and its fields ({@link fastrsc.server.protocol.HostedDecoder}). */
    public static final int COMMAND = 3;
    /** An entry: the engine's mirror of the world is lost, and the world's next frame brings a snapshot; no seat, no body. */
    public static final int SNAPSHOT = 4;
    /**
     * An entry: the seat's views are checked, from the next tick its player is in the world on: the server makes its view
     * as a socket player's and writes what it holds in its records ({@link fastrsc.server.protocol.HostedGenerator#VIEW_CHECK});
     * no body. Its player's view is kept whole only where it came before the player joined.
     */
    public static final int CHECK_VIEWS = 5;
    /**
     * An entry: what the seat's bot cares about from the next tick on, {@code u16} interests ({@link
     * fastrsc.server.protocol.HostedGenerator#interestOf}); OPEN carries the first.
     */
    public static final int INTEREST = 6;
    /**
     * An entry: the engine lets the seat go with its player in the world, as a connection cut where the world sees
     * nothing: the player stands until the activity time-out or a logout, and an OPEN of the same character with the same
     * token takes it up again (a reattach); no body. A seat still logging in ends as a lost connection.
     */
    public static final int DETACH = 7;
    /**
     * An entry: part of a store of the seat's bot's memory changed (docs/hosted-engine.md §10), {@code u8 store, u8 part,
     * u8 last}, its bytes: the world holds it and writes it with the character's saves. A store's base replaces what is
     * held of it and empties its log; a log's part is appended to it; either stands once its last chunk came.
     */
    public static final int MEMORY = 8;
    /**
     * An entry: what became of a bot its world asked for ({@link #BOTS}), {@code u64 bot, u8 state} ({@link
     * #STATE_RUNNING}, {@link #STATE_FAULTED}, {@link #STATE_STOPPED}){@code , u8 end} ({@link #END_NONE}, {@link
     * #END_REFUSED}, {@link #END_CLOSED}, {@link #END_DETACHED}){@code , u8 code} (a refusal's login answer, a close's
     * CLOSED code){@code , str why, u16 length} and its last status ({@link BotNotes}) for one faulted or stopped, none
     * else; as it changes; the seat the bot's, 0 for none opened.
     */
    public static final int STATUS = 9;
    /**
     * An entry: a watched seat's bot's turn of the tick ({@link #WATCH}), {@code u8 turn} ({@link #TURN_RAN}, {@link
     * #TURN_SAT_OUT}, {@link #TURN_LATE}){@code , u32 taken, u32 bucket}: the units its run took and its bucket holds after.
     */
    public static final int CPU = 10;
    /** An entry: the seat's bot's variables, asked for ({@link #ASK_VARS}), {@code str} a JSON object of at most 60,000 bytes. */
    public static final int VARS = 11;
    /**
     * An entry: the players' chat a watched seat's bot was shown this tick ({@link #WATCH}), {@code
     * u8 count} (1 to {@link BotWatch#LINES_A_TICK}), then each line's {@code str from, str text}.
     */
    public static final int HEARD = 12;
    /**
     * An entry: a watched seat's bot's notes ({@link BotNotes}) as they changed, {@code u8 flags} ({@link #NOTES_STATUS}:
     * its status follows, {@code u16 length} and its bytes, none for no status; {@link #NOTES_WHOLE}: the log's entries
     * are its whole ring, not those since the last){@code , u8 count}, then each log entry's {@code u16 length} and bytes,
     * oldest first. Its status goes while either watch is on ({@link #WATCH}), its log while its page's is.
     */
    public static final int NOTES = 13;

    public static final int NOTES_STATUS = 1;
    public static final int NOTES_WHOLE = 2;

    /** A STATUS's state: the bot runs, its player in the world. */
    public static final int STATE_RUNNING = 1;
    /** Its script faulted, or the engine failed it, the why its fault: it leaves by the normal rules. */
    public static final int STATE_FAULTED = 2;
    /** It stopped, the why its seat's end: its logout, a refusal, the world's close. */
    public static final int STATE_STOPPED = 3;
    /** A STATUS's end: its seat is not gone. */
    public static final int END_NONE = 0;
    /** Its login was refused. */
    public static final int END_REFUSED = 1;
    /** The world closed its seat. */
    public static final int END_CLOSED = 2;
    /** The engine let its seat go. */
    public static final int END_DETACHED = 3;
    /** A CPU's turn: its script ran. */
    public static final int TURN_RAN = 1;
    /** Its bucket held too little: it sat the tick out. */
    public static final int TURN_SAT_OUT = 2;
    /** Not started by the deadline: it skipped the tick. */
    public static final int TURN_LATE = 3;

    /** A MEMORY's store: {@code bot.memory}. */
    public static final int STORE_BOT = 0;
    /** {@code bot.worldMemory}, the user's on the world. */
    public static final int STORE_WORLD = 1;
    /** {@code bot.userMemory}: a base alone, its version (u64) then its bytes. */
    public static final int STORE_USER = 2;
    /** No more of the seat's memory comes ({@link fastrsc.server.protocol.HostedGenerator#MEMORY} alone). */
    public static final int STORE_END = 3;
    /** A MEMORY's part: the store whole. */
    public static final int PART_BASE = 0;
    /** The changes since the base, one after another. */
    public static final int PART_LOG = 1;
    /** The most bytes of a store one MEMORY record carries: a record is at most 65535 bytes. */
    public static final int MEMORY_CHUNK = 60_000;

    /**
     * Server to engine: {@code u16 protocol, u16 count}, then each world's {@code u16 number, u32 tick ms, u32 join}: the
     * times the link has been served the world, this one counted (1 here), which the world's COMMANDS carry.
     */
    public static final int WELCOME = 1;
    /**
     * Server to engine, as a world's tick ends: {@code u16 world, u32 tick}; {@code u16 count} seats, each {@code u32 seat,
     * u8 flags} ({@link #IN_WORLD}, {@link #WALKING}){@code , u16 index, u16 x, u16 y, u32 length} and that many bytes of
     * its records ({@link fastrsc.server.protocol.HostedGenerator}); then {@code u16 count} controls, each {@code u8 kind,
     * u32 seat, u8 code}; then the world's WORLD section ({@link fastrsc.server.feed.EngineWire}).
     */
    public static final int TICK = 2;
    /** Server to engine: {@code str} why, before the server closes the link. */
    public static final int ERROR = 3;
    /**
     * Server to engine: the bots a world wants run, as that changed (docs/hosted-engine.md §12), {@code u16 world, u16
     * count}, each {@code u8 kind} and its fields: {@link #RUN}, {@link #STOP}, {@link #PROGRAM}.
     */
    public static final int BOTS = 4;
    /**
     * A BOTS entry: run the bot, {@code u64 bot, str user, str character, str token, u8[32] program}, the SHA-256 of its
     * program's IR, which a PROGRAM before it on the link brought: on a seat of its own, or on the one it runs on, its
     * program now this one; then {@code u16 count} and that many {@code u64}, the hashes of the names of its user's
     * characters, which its script's {@code myUser} filter reads.
     */
    public static final int RUN = 1;
    /** A BOTS entry: the bot runs no more, {@code u64 bot}: it leaves by the normal rules. */
    public static final int STOP = 2;
    /** A BOTS entry: a program, {@code u8[32] sha256, u32 length} and that many bytes of its IR, sent a link once. */
    public static final int PROGRAM = 3;
    /**
     * A BOTS entry: no bot the world wants runs program {@code u8[32] sha256} any more: the engine lets it go, and a RUN
     * of it comes after a PROGRAM again.
     */
    public static final int FORGET = 4;
    /**
     * Server to engine: {@code u16 number, u32 tick ms, u32 join}, a world attached after the link's WELCOME, which the
     * link serves from now on as it serves the WELCOME's: its TICK frames and its BOTS follow. The join is one more than
     * the world's last on the link, 1 for its first.
     */
    public static final int JOINED = 5;
    /**
     * Server to engine: {@code u16 number}, a world the link serves no more, which closed: its seats are gone with it, and
     * COMMANDS of its join that were on their way are let go, as are its own frames not yet written (TICK, BOTS).
     */
    public static final int LEFT = 6;
    /**
     * Server to engine: a store shown or edited (docs/hosted-engine.md §10.1), {@code u32 ask, u8 op} ({@link #SHOW},
     * {@link #EDIT}){@code , u8 store, u16 world, u32 seat, str user, str character, u32 length} and the base, {@code
     * u32 length} and the log, {@code u32 length} and the edits' JSON: with a seat, the store its fleet holds, taken at its
     * next tick; with seat 0, the store as the JVM holds it (its row, or a let-go seat's copy), answered at once.
     */
    public static final int MEMORY_ASK = 7;

    /** A MEMORY ask's ops. */
    public static final int SHOW = 1;

    public static final int EDIT = 2;
    /** The most bytes of entries a BOTS frame is made with before the next one starts. */
    static final int BOTS_FRAME = 4 << 20;

    /** A seat's flag: its player is in the world, at the index and tile given. */
    public static final int IN_WORLD = 1;
    /** A seat's flag: its player has steps left to walk. */
    public static final int WALKING = 2;

    /** A control: the login answered with success, the code the answer. */
    public static final int OPENED = 1;
    /** A control: the login refused, the code the answer; the seat is gone. */
    public static final int REFUSED = 2;
    /** A control: the server closed the seat's connection, the code why ({@link #closedCode}); the seat is gone. */
    public static final int CLOSED = 3;
    /**
     * A control: who watches the seat's bot, its code's bits: {@link #WATCH_PAGE}, a page of the bot (its CPU, HEARD and
     * NOTES entries with its log), {@link #WATCH_LIST}, its owner's list of bots (NOTES of its status alone); 0 for no one
     * any more.
     */
    public static final int WATCH = 4;

    public static final int WATCH_PAGE = 1;
    public static final int WATCH_LIST = 2;
    /** A control: the seat's bot's variables are asked for, answered by a VARS entry. */
    public static final int ASK_VARS = 5;

    /** A CLOSED code: the world stopped. */
    public static final int CLOSED_SERVER_STOP = 9;
    /** A CLOSED code: the world restarts. */
    public static final int CLOSED_SERVER_RESTART = 10;
    /** A CLOSED code: a command of the seat's could not be read (a programming bug in the engine's writer). */
    public static final int CLOSED_MALFORMED = 12;
    /** A CLOSED code: the seat's commands came faster than the packet filter lets a connection's. */
    public static final int CLOSED_FLOOD = 13;

    /**
     * The CLOSED code of a session that ended as {@code end} said, 0 for none known: 1 a logout, 2 idle, 3 the client
     * time-out, 4 the connection lost, 5 kicked, 6 banned, 7 the session lost to another world, 8 an error, 9 the world's
     * stop, 10 its restart, 11 any other.
     */
    public static int closedCode(fastrsc.server.persist.LoginHistory.End end) {
        if (end == null) {
            return 0;
        }
        return switch (end) {
            case LOGOUT -> 1;
            case IDLE -> 2;
            case CLIENT_TIMEOUT -> 3;
            case CONNECTION_LOST -> 4;
            case KICKED -> 5;
            case BANNED -> 6;
            case SESSION_LOST -> 7;
            case ERROR -> 8;
            case SERVER_STOP -> 9;
            case SERVER_RESTART -> 10;
            case UNKNOWN -> 11;
        };
    }

    private EngineFrames() {}

    /** A frame of {@code type} with {@code body}, framed. */
    public static byte[] frame(int type, byte[] body) {
        Out o = new Out(body.length + 5);
        o.u32(body.length + 1).u8(type).bytes(body, 0, body.length);
        return o.toByteArray();
    }

    /** A MEMORY ask, framed ({@link #MEMORY_ASK}). */
    public static byte[] memoryAsk(int ask, int op, int store, int world, int seat, String user, String character, byte[] base,
            byte[] log, byte[] edits) {
        Out o = new Out(64 + base.length + log.length + edits.length);
        o.u32(ask & 0xFFFFFFFFL).u8(op).u8(store).u16(world).u32(seat & 0xFFFFFFFFL).str(user).str(character);
        o.u32(base.length).bytes(base, 0, base.length);
        o.u32(log.length).bytes(log, 0, log.length);
        o.u32(edits.length).bytes(edits, 0, edits.length);
        return frame(MEMORY_ASK, o.toByteArray());
    }

    /** A MEMORY answer as read ({@link #MEMORY_ANSWER}). */
    public record MemoryAnswer(int ask, int outcome, long version, long kept, long cap, String why, byte[] tree, int part,
            byte[] bytes) {}

    /** A MEMORY answer's body read; {@link Malformed} for one that is not. */
    static MemoryAnswer memoryAnswer(In in) {
        int ask = (int) in.u32();
        int outcome = in.u8();
        long version = in.u64();
        long kept = in.u32();
        long cap = in.u32();
        String why = in.str();
        byte[] tree = in.bytes(size(in));
        int part = in.u8();
        byte[] bytes = in.bytes(size(in));
        if (in.left() != 0) {
            throw new Malformed(in.left() + " B past a MEMORY answer's fields");
        }
        if (outcome != MEMORY_DONE && outcome != MEMORY_REFUSED && outcome != MEMORY_NOT_HELD && outcome != MEMORY_UNREADABLE) {
            throw new Malformed("a MEMORY answer's outcome " + outcome);
        }
        if (part > MEMORY_LIVE) {
            throw new Malformed("a MEMORY answer's part " + part);
        }
        return new MemoryAnswer(ask, outcome, version, kept, cap, why, tree, part, bytes);
    }

    private static int size(In in) {
        long n = in.u32();
        if (n > in.left()) {
            throw new Malformed("a MEMORY answer's part of " + n + " B, " + in.left() + " left");
        }
        return (int) n;
    }

    /** A frame's type and body. */
    public record Frame(int type, byte[] body) {}

    /** The frames of a byte stream as its pieces arrive; a frame past {@link #MAX_FRAME} breaks it. */
    public static final class Reader {
        private byte[] buf = new byte[256];
        private int len;
        private boolean broken;

        /** Takes {@code n} bytes from {@code b} at {@code off}, and hands each frame completed to {@code out}. */
        public void feed(byte[] b, int off, int n, java.util.function.Consumer<Frame> out) {
            if (broken) {
                return;
            }
            if (len + n > buf.length) {
                buf = Arrays.copyOf(buf, Math.max(buf.length * 2, len + n));
            }
            System.arraycopy(b, off, buf, len, n);
            len += n;
            int at = 0;
            while (len - at >= 4) {
                long size = (buf[at] & 0xFFL) << 24 | (buf[at + 1] & 0xFF) << 16 | (buf[at + 2] & 0xFF) << 8 | buf[at + 3] & 0xFF;
                if (size < 1 || size > MAX_FRAME) {
                    broken = true;
                    return;
                }
                if (len - at - 4 < size) {
                    break;
                }
                out.accept(new Frame(buf[at + 4] & 0xFF, Arrays.copyOfRange(buf, at + 5, at + 4 + (int) size)));
                at += 4 + (int) size;
                if (broken) {
                    return;
                }
            }
            System.arraycopy(buf, at, buf, 0, len - at);
            len -= at;
        }

        /** Whether a frame's length was out of bounds: the stream is no link's. */
        public boolean broken() {
            return broken;
        }
    }

    /** Fields read off a body; a read past its end throws {@link Malformed}. */
    public static final class In {
        private final byte[] b;
        private int at;
        private final int end;

        public In(byte[] b) {
            this(b, 0, b.length);
        }

        /** The {@code n} bytes of {@code b} from {@code off}. */
        public In(byte[] b, int off, int n) {
            this.b = b;
            this.at = off;
            this.end = off + n;
        }

        private void need(int n) {
            if (at + n > end) {
                throw new Malformed("a body of " + end + " B read past its end at " + at);
            }
        }

        public void skip(int n) {
            need(n);
            at += n;
        }

        public int u8() {
            need(1);
            return b[at++] & 0xFF;
        }

        public int u16() {
            need(2);
            int v = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            at += 2;
            return v;
        }

        public long u32() {
            need(4);
            long v = (b[at] & 0xFFL) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | b[at + 3] & 0xFF;
            at += 4;
            return v;
        }

        public long u64() {
            return u32() << 32 | u32();
        }

        /** A var ({@link Out#var}) of at most ten bytes. */
        public long var() {
            long v = 0;
            for (int shift = 0; shift < 70; shift += 7) {
                int b = u8();
                v |= (long) (b & 0x7F) << shift;
                if ((b & 0x80) == 0) {
                    return v;
                }
            }
            throw new Malformed("a var of more than ten bytes");
        }

        public byte[] bytes(int n) {
            need(n);
            byte[] out = Arrays.copyOfRange(b, at, at + n);
            at += n;
            return out;
        }

        public String str() {
            return new String(bytes(u16()), StandardCharsets.UTF_8);
        }

        public int left() {
            return end - at;
        }
    }

    /** Fields written into a body. */
    public static final class Out {
        private byte[] buf;
        private int count;

        public Out() {
            this(32);
        }

        public Out(int size) {
            buf = new byte[Math.max(size, 8)];
        }

        private void room(int n) {
            if (count + n > buf.length) {
                buf = Arrays.copyOf(buf, Math.max(buf.length * 2, count + n));
            }
        }

        public Out u8(int v) {
            room(1);
            buf[count++] = (byte) v;
            return this;
        }

        public Out u16(int v) {
            room(2);
            buf[count++] = (byte) (v >>> 8);
            buf[count++] = (byte) v;
            return this;
        }

        public Out u32(long v) {
            room(4);
            putU32(count, v);
            count += 4;
            return this;
        }

        public Out u64(long v) {
            return u32(v >>> 32).u32(v & 0xFFFFFFFFL);
        }

        /** A var: an unsigned value seven bits a byte, the low first, each byte but the last with its top bit set. */
        public Out var(long v) {
            while ((v & ~0x7FL) != 0) {
                u8((int) (v & 0x7F) | 0x80);
                v >>>= 7;
            }
            return u8((int) v);
        }

        public Out bytes(byte[] b, int off, int n) {
            room(n);
            System.arraycopy(b, off, buf, count, n);
            count += n;
            return this;
        }

        public Out str(String s) {
            byte[] b = s.getBytes(StandardCharsets.UTF_8);
            return u16(b.length).bytes(b, 0, b.length);
        }

        public int size() {
            return count;
        }

        public void reset() {
            count = 0;
        }

        public byte[] toByteArray() {
            return Arrays.copyOf(buf, count);
        }

        /** What it holds, its first {@link #size} bytes, read in place. */
        byte[] array() {
            return buf;
        }

        /** Appends what this holds to {@code o}. */
        public void appendTo(Out o) {
            o.bytes(buf, 0, count);
        }

        /** Writes a u32 at {@code at}, over what is there. */
        public void putU32(int at, long v) {
            buf[at] = (byte) (v >>> 24);
            buf[at + 1] = (byte) (v >>> 16);
            buf[at + 2] = (byte) (v >>> 8);
            buf[at + 3] = (byte) v;
        }

        /** Writes a u16 at {@code at}, over what is there. */
        public void putU16(int at, int v) {
            buf[at] = (byte) (v >>> 8);
            buf[at + 1] = (byte) v;
        }
    }

    /** A frame or body that breaks the protocol: the link is closed with an {@link #ERROR}. */
    public static final class Malformed extends RuntimeException {
        private static final long serialVersionUID = 1L;

        public Malformed(String message) {
            super(message);
        }
    }

    /** The bytes of {@code hex}, two lower or upper case hex digits a byte (a TeaVM build has no {@code HexFormat}). */
    static byte[] unhex(String hex) {
        if (hex.length() % 2 != 0) {
            throw new IllegalArgumentException("an odd count of hex digits: " + hex);
        }
        byte[] out = new byte[hex.length() / 2];
        for (int i = 0; i < out.length; i++) {
            int hi = Character.digit(hex.charAt(2 * i), 16);
            int lo = Character.digit(hex.charAt(2 * i + 1), 16);
            if (hi < 0 || lo < 0) {
                throw new IllegalArgumentException("not hex: " + hex);
            }
            out[i] = (byte) (hi << 4 | lo);
        }
        return out;
    }
}
