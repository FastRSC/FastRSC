package fastrsc.harness.replay;

import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import java.util.TreeMap;

/**
 * The control protocol between the harness and a server under replay that runs as a process of its own: the server
 * contract (record/replay design §4.4) as requests and answers on the child's standard input and output. The game's
 * bytes do not travel here: the harness connects to the port the child answers {@link #PORT} with, on loopback, as it
 * does for a server in its own JVM. {@link ProcessTarget} is the harness's end, {@link ProcessHost} a child that
 * serves a contract jar; the Rust crate {@code fastrsc-replay-control} is the same protocol for a child written in
 * Rust.
 *
 * <h2>The child</h2>
 *
 * The harness starts the child with the command line it was given and nothing else: no argument or environment
 * variable of the protocol's own. Standard input carries requests, standard output answers, and nothing else may be
 * written there; standard error is the child's log, which the harness copies to a file. Everything a boot depends on
 * arrives in {@link #INIT} and {@link #START}. When standard input ends the harness is gone, and the child stops its
 * server and exits.
 *
 * <h2>Encoding</h2>
 *
 * Integers are big-endian two's complement. A {@code bool} is one byte, 0 or 1. {@code bytes} is a {@code u32} length
 * and that many bytes; a {@code string} is {@code bytes} of UTF-8; a {@code map} is a {@code u32} count and that many
 * pairs of strings, in ascending order of the keys' bytes, no key twice.
 *
 * <h2>Handshake</h2>
 *
 * The harness writes four bytes, {@code 'R' 'R' 'T'} and its {@link #VERSION}; the child answers with the same three
 * letters and its own version. A child that reads anything else answers all the same and exits with status 2; a
 * harness that reads anything else, or a version other than its own, kills the child. Nothing else is negotiated: a
 * change to any request or answer is a new version.
 *
 * <h2>Requests and answers</h2>
 *
 * After the handshake the harness sends one request and reads its answer before it sends the next; the child writes
 * nothing unasked. A request is a {@code u32} length, then that many bytes: the opcode, a {@code u8}, and its
 * arguments. An answer is a {@code u32} length, then that many bytes: a status, a {@code u8}, and
 *
 * <ul>
 *   <li>{@link #OK}: the call's result;
 *   <li>{@link #FAILED}: a {@code string}, the failure as one line, which the harness reports as the replay's FAILED
 *       detail word for word. The child stays in step and may be asked more, though the harness only stops and closes
 *       it. An opcode the child does not know and a request whose arguments do not parse are answered so;
 *   <li>{@link #REFUSED}: a {@code string}, why this child cannot run what {@link #INIT} or {@link #START} asked (a
 *       zone it has no rules for, a conf key it does not implement). The harness reports the recording REFUSED, with
 *       the reason. No other request is answered so.
 * </ul>
 *
 * <table>
 *   <caption>The opcodes</caption>
 *   <tr><th>opcode</th><th>request</th><th>arguments</th><th>result</th></tr>
 *   <tr><td>0x01</td><td>{@link #DESCRIBE}</td><td></td><td>{@code bytes} identity, {@code u32} needs</td></tr>
 *   <tr><td>0x02</td><td>{@link #INIT}</td><td>{@code map} environment</td><td>{@code u32} capabilities</td></tr>
 *   <tr><td>0x03</td><td>{@link #START}</td><td>{@code string} conf, {@code map} overrides</td><td></td></tr>
 *   <tr><td>0x04</td><td>{@link #PORT}</td><td></td><td>{@code i32}</td></tr>
 *   <tr><td>0x05</td><td>{@link #HOST_EXCLUSIVE}</td><td>{@code bool} on</td><td></td></tr>
 *   <tr><td>0x06</td><td>{@link #TICK_ONCE}</td><td>{@code i64} timeoutMs</td><td>{@code bool} ran</td></tr>
 *   <tr><td>0x07</td><td>{@link #AWAIT_ACCEPTED}</td><td>{@code i32} clientPort, {@code i64} timeoutMs</td><td>{@code i32} ordinal</td></tr>
 *   <tr><td>0x08</td><td>{@link #AWAIT_ACCEPTS_QUEUED}</td><td>{@code i64} timeoutMs</td><td></td></tr>
 *   <tr><td>0x09</td><td>{@link #WROTE_ON}</td><td>{@code i32} clientPort, {@code i64} totalBytes</td><td></td></tr>
 *   <tr><td>0x0A</td><td>{@link #CLOSED_ON}</td><td>{@code i32} clientPort</td><td></td></tr>
 *   <tr><td>0x0B</td><td>{@link #INIT_DIGEST}</td><td></td><td></td></tr>
 *   <tr><td>0x0C</td><td>{@link #DIGEST}</td><td></td><td>{@code bytes}</td></tr>
 *   <tr><td>0x0D</td><td>{@link #DUMP}</td><td></td><td>{@code string}</td></tr>
 *   <tr><td>0x0E</td><td>{@link #SEED}</td><td>{@code i64} seed</td><td></td></tr>
 *   <tr><td>0x0F</td><td>{@link #SAVED}</td><td></td><td>{@code bytes}</td></tr>
 *   <tr><td>0x10</td><td>{@link #FENCES}</td><td>{@code i32} clientPort</td><td>{@code i64} start, {@code i64} end, {@code i64} closing</td></tr>
 *   <tr><td>0x11</td><td>{@link #LOG_FILE}</td><td></td><td>{@code string}</td></tr>
 *   <tr><td>0x12</td><td>{@link #STOP}</td><td></td><td></td></tr>
 *   <tr><td>0x13</td><td>{@link #CLOSE}</td><td></td><td></td></tr>
 *   <tr><td>0x14</td><td>{@link #LINK_OPEN}</td><td></td><td>{@code i32} ordinal</td></tr>
 *   <tr><td>0x15</td><td>{@link #LINK_WRITE}</td><td>{@code i32} ordinal, {@code bytes}</td><td></td></tr>
 *   <tr><td>0x16</td><td>{@link #LINK_READ}</td><td>{@code i32} ordinal</td><td>{@code bool} ended, {@code bytes}</td></tr>
 *   <tr><td>0x17</td><td>{@link #LINK_CLOSE}</td><td>{@code i32} ordinal</td><td></td></tr>
 *   <tr><td>0x18</td><td>{@link #LINK_FENCES}</td><td>{@code i32} ordinal</td><td>{@code i64} start, {@code i64} end, {@code i64} closing</td></tr>
 *   <tr><td>0x19</td><td>{@link #LINK_TOKEN}</td><td>{@code string} username, {@code string} token</td><td>{@code bool} kept</td></tr>
 * </table>
 *
 * The order of a child's life: {@link #DESCRIBE} any number of times, {@link #INIT} once, then {@link #START}, the
 * calls on the running server and {@link #STOP}, over again for each replay the harness gives the child, and
 * {@link #CLOSE}. A call on a server that is not running is answered {@link #FAILED}. {@link #STOP} with none running
 * and {@link #CLOSE} at any time are {@link #OK}.
 *
 * <h2>Failure</h2>
 *
 * The harness gives each request a time to be answered in: a request that carries a timeout that long and
 * {@link ProcessTarget.Timeouts#graceMs} more, {@link #START} and {@link #INIT}
 * {@link ProcessTarget.Timeouts#bootMs}, every other {@link ProcessTarget.Timeouts#callMs}. A child that does not
 * answer in time is killed. A child that exits, is killed, closes its standard output or answers with bytes that are
 * no answer fails the call it was asked, and every call after it, with a line that names the call, the exit status
 * and the last line of its standard error: the replay is FAILED, as it is when a call throws in a server in the
 * harness's own JVM.
 */
public final class ControlProtocol {

    private ControlProtocol() {}

    /** The protocol's version: the handshake's fourth byte. */
    public static final int VERSION = 2;

    /** The handshake's first three bytes, from either side. */
    static final byte[] GREETING = {'R', 'R', 'T'};

    /** An answer's status. */
    public static final int OK = 0;
    public static final int FAILED = 1;
    public static final int REFUSED = 2;

    /** The longest request or answer either side takes: a world's {@link #DUMP} is the largest, tens of megabytes. */
    static final int MAX_FRAME = 1 << 30;

    /**
     * What the child is, before it is given anything. The identity is what a recording's META {@code jarSha256} would
     * be had this child recorded it: for a jar, the SHA-256 of the jar, 32 bytes; for another build, 32 bytes that
     * name the build. A replay whose META names the identity is a determinism replay, any other a differential one.
     * The needs are flags: {@link #NEEDS_POSTGRES}.
     */
    public static final int DESCRIBE = 0x01;

    /** {@link #DESCRIBE}: the child's worlds keep their rows on a Postgres server the harness is to start and name. */
    public static final int NEEDS_POSTGRES = 1;

    /**
     * What holds for every server this child starts, once, before the first {@link #START}. The keys:
     *
     * <ul>
     *   <li>{@code data_root}: the data root's directory, the server's working directory for every data path;
     *   <li>{@code log_dir}: the directory the server writes its own logs in;
     *   <li>{@code zone}: the time zone's id (IANA) the server's calendar is to read;
     *   <li>{@code locale}: the locale's BCP 47 language tag the server is to format in;
     *   <li>{@code store_host}: {@code host:port} of the Postgres server, when the child asked for one; each server
     *       started makes a scratch database of its own through its {@code postgres} database and drops it at
     *       {@link #STOP};
     *   <li>{@code store_user}: the user to reach that server as;
     *   <li>{@code property.<name>}: a switch the harness sets as a JVM system property for a server in its own JVM
     *       ({@code property.openrsc.record.digest}, {@code property.fastrsc.view.live}); a child that does not know a
     *       name ignores it.
     * </ul>
     *
     * The zone and locale are the recording's (its META), where it names them, else the harness's own: the child
     * takes them on or answers {@link #REFUSED}. The capabilities answered are flags: {@link #HAS_SAVED},
     * {@link #HAS_FENCES}, {@link #HAS_LOG_FILE}; the harness asks only for what the child has.
     */
    public static final int INIT = 0x02;

    public static final int HAS_SAVED = 1;
    public static final int HAS_FENCES = 2;
    public static final int HAS_LOG_FILE = 4;

    /**
     * Boots one server: {@code conf} is the path of the base conf file (absolute, written by the harness from the
     * recording's META, or the name the recording booted when its META carries no confs), {@code overrides} the
     * settings laid over it, {@code boot_seed}, {@code clock_origin} and {@code server_port} (0: any free port on
     * loopback) among them. Answers once the server listens and stands before its first tick.
     */
    public static final int START = 0x03;

    /** The TCP port the server listens on. */
    public static final int PORT = 0x04;

    /** The host alone decides when a tick runs, from now on: no tick but in {@link #TICK_ONCE}. */
    public static final int HOST_EXCLUSIVE = 0x05;

    /**
     * Runs one tick, with the pass between ticks before it, and answers once it has ended: every byte the tick wrote
     * is handed to its connection by then. Before the tick the server waits until it has taken in what the harness
     * told it of: for each connection named by {@link #WROTE_ON}, that many bytes read off its socket and handled (or
     * the connection closed), and for each named by {@link #CLOSED_ON}, its close seen. Answers false, with no tick
     * run or one abandoned, when that and the tick take longer than {@code timeoutMs}.
     */
    public static final int TICK_ONCE = 0x06;

    /**
     * Waits until the server has accepted the connection whose peer port is {@code clientPort}, and answers the
     * ordinal it gave it: 0 for the first connection it accepted since {@link #START}, 1 for the next. Answers -1
     * when {@code timeoutMs} pass first. The harness opens one connection at a time and asks for each before it opens
     * the next, so ordinals follow the order of the connects.
     */
    public static final int AWAIT_ACCEPTED = 0x07;

    /**
     * Answers once every connection {@link #AWAIT_ACCEPTED} has answered for is queued for the pass between ticks
     * that admits it, so that the next {@link #TICK_ONCE} admits it. A server that queues a connection before it
     * answers {@link #AWAIT_ACCEPTED} for it answers at once. {@link #FAILED} when {@code timeoutMs} pass first.
     */
    public static final int AWAIT_ACCEPTS_QUEUED = 0x08;

    /**
     * The harness has written {@code totalBytes} in all, since the connection opened, on the connection from
     * {@code clientPort}: the next {@link #TICK_ONCE} waits for them. Answers at once; a later call for the same
     * port replaces the total.
     */
    public static final int WROTE_ON = 0x09;

    /**
     * The harness has closed its end of the connection from {@code clientPort}: the next {@link #TICK_ONCE} waits
     * until the server has seen the close, and then forgets the port, which the system may give to a later
     * connection. Answers at once.
     */
    public static final int CLOSED_ON = 0x0A;

    /** Keeps a digest of every tick from now on. A server that always keeps one answers at once. */
    public static final int INIT_DIGEST = 0x0B;

    /**
     * The digest of the last finished tick, or of the world as it booted when none has run: the bytes
     * {@link fastrsc.harness.rrec.RecordCodec#parseServerDigest} reads.
     */
    public static final int DIGEST = 0x0C;

    /** The world's state as JSON, for a report's dump difference. */
    public static final int DUMP = 0x0D;

    /** Seeds the server's random streams anew, as the recording's host did between ticks. */
    public static final int SEED = 0x0E;

    /**
     * Saves every player online, then answers every saved character's digest: the bytes
     * {@link fastrsc.harness.rrec.RecordCodec#parseSaved} reads. Asked only of a child with {@link #HAS_SAVED}.
     */
    public static final int SAVED = 0x0F;

    /**
     * The last finished tick's outbound offsets on the connection from {@code clientPort}: the bytes handed to its
     * writer when the tick started, after the pass between ticks, and when it ended, and 1 when the server had asked
     * to close it by then, else 0; -1, -1, 0 for a port no tick has seen. Asked only of a child with
     * {@link #HAS_FENCES}.
     */
    public static final int FENCES = 0x10;

    /** The path of the running server's own log file. Asked only of a child with {@link #HAS_LOG_FILE}. */
    public static final int LOG_FILE = 0x11;

    /** Stops the running server and frees its port and its scratch database; another {@link #START} may follow. */
    public static final int STOP = 0x12;

    /** Stops the server if one runs, answers, and exits with status 0. */
    public static final int CLOSE = 0x13;

    /**
     * Opens a launcher link the server holds in memory (bot-transport §6.5), a recording's connection from client port 1
     * ({@link fastrsc.harness.rrec.Rec.ConnOpen#LINK}), and answers its number: the server's next accept ordinal, as a
     * connection accepted then would have had. Its bytes travel in {@link #LINK_WRITE} and {@link #LINK_READ}, not over a
     * socket; the other {@code LINK_} calls name it by that ordinal.
     */
    public static final int LINK_OPEN = 0x14;

    /** The client's bytes on a link, preamble and HELLO first: each whole frame handled by the world before the answer. */
    public static final int LINK_WRITE = 0x15;

    /**
     * What the server wrote on a link since the last read, frame by frame as written; ended, with no bytes, once the
     * link has ended and all of it was read.
     */
    public static final int LINK_READ = 0x16;

    /** The client closes a link: its channels lost, in id order. */
    public static final int LINK_CLOSE = 0x17;

    /** A link's fences of the last finished tick, as {@link #FENCES} answers a connection's. Asked only with {@link #HAS_FENCES}. */
    public static final int LINK_FENCES = 0x18;

    /**
     * Keeps a token as a launcher's session token of an account's user, as the launcher's sign-in mints one, for every
     * realm and open for a day: false for no such account.
     */
    public static final int LINK_TOKEN = 0x19;

    /** A request's name, for a failure's line. */
    static String name(int opcode) {
        return switch (opcode) {
            case DESCRIBE -> "describe";
            case INIT -> "init";
            case START -> "start";
            case PORT -> "port";
            case HOST_EXCLUSIVE -> "hostExclusive";
            case TICK_ONCE -> "tickOnce";
            case AWAIT_ACCEPTED -> "awaitAccepted";
            case AWAIT_ACCEPTS_QUEUED -> "awaitAcceptsQueued";
            case WROTE_ON -> "wroteOn";
            case CLOSED_ON -> "closedOn";
            case INIT_DIGEST -> "initDigest";
            case DIGEST -> "digest";
            case DUMP -> "dump";
            case SEED -> "seed";
            case SAVED -> "saved";
            case FENCES -> "fences";
            case LOG_FILE -> "logFile";
            case STOP -> "stop";
            case CLOSE -> "close";
            case LINK_OPEN -> "linkOpen";
            case LINK_WRITE -> "linkWrite";
            case LINK_READ -> "linkRead";
            case LINK_CLOSE -> "linkClose";
            case LINK_FENCES -> "linkFences";
            case LINK_TOKEN -> "linkToken";
            default -> String.format("opcode 0x%02X", opcode);
        };
    }

    /** The four bytes of a handshake at {@code version}. */
    static byte[] greeting(int version) {
        return new byte[] {GREETING[0], GREETING[1], GREETING[2], (byte) version};
    }

    /** A request's or an answer's bytes after its length, being written. */
    static final class Out {
        private final ByteArrayOutputStream body = new ByteArrayOutputStream();

        Out u8(int v) {
            body.write(v);
            return this;
        }

        Out bool(boolean v) {
            return u8(v ? 1 : 0);
        }

        Out i32(int v) {
            body.write(v >>> 24);
            body.write(v >>> 16);
            body.write(v >>> 8);
            body.write(v);
            return this;
        }

        Out i64(long v) {
            return i32((int) (v >>> 32)).i32((int) v);
        }

        Out bytes(byte[] v) {
            i32(v.length);
            body.writeBytes(v);
            return this;
        }

        Out string(String v) {
            return bytes(v.getBytes(StandardCharsets.UTF_8));
        }

        Out map(Map<String, String> v) {
            TreeMap<String, String> sorted = new TreeMap<>(ControlProtocol::compareUtf8);
            sorted.putAll(v);
            i32(sorted.size());
            sorted.forEach((k, x) -> string(k).string(x));
            return this;
        }

        /** Writes the length and the bytes, and flushes. */
        void frame(OutputStream to) throws IOException {
            byte[] b = body.toByteArray();
            byte[] all = new byte[4 + b.length];
            all[0] = (byte) (b.length >>> 24);
            all[1] = (byte) (b.length >>> 16);
            all[2] = (byte) (b.length >>> 8);
            all[3] = (byte) b.length;
            System.arraycopy(b, 0, all, 4, b.length);
            to.write(all);
            to.flush();
        }
    }

    private static int compareUtf8(String a, String b) {
        return java.util.Arrays.compareUnsigned(a.getBytes(StandardCharsets.UTF_8), b.getBytes(StandardCharsets.UTF_8));
    }

    /** A request or an answer that does not parse. */
    static final class Malformed extends RuntimeException {
        private static final long serialVersionUID = 1L;

        Malformed(String message) {
            super(message);
        }
    }

    /** A request's or an answer's bytes after its length, being read. */
    static final class In {
        private final byte[] b;
        private int at;

        In(byte[] b) {
            this.b = b;
        }

        private void need(int n) {
            if (n < 0 || b.length - at < n) {
                throw new Malformed("needs " + n + " more bytes at " + at + " of " + b.length);
            }
        }

        int u8() {
            need(1);
            return b[at++] & 0xFF;
        }

        boolean bool() {
            int v = u8();
            if (v > 1) {
                throw new Malformed("a bool of " + v);
            }
            return v == 1;
        }

        int i32() {
            need(4);
            int v = (b[at] & 0xFF) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | (b[at + 3] & 0xFF);
            at += 4;
            return v;
        }

        long i64() {
            need(8);
            long hi = i32();
            return hi << 32 | (i32() & 0xFFFF_FFFFL);
        }

        byte[] bytes() {
            int n = i32();
            need(n);
            byte[] out = java.util.Arrays.copyOfRange(b, at, at + n);
            at += n;
            return out;
        }

        String string() {
            return new String(bytes(), StandardCharsets.UTF_8);
        }

        Map<String, String> map() {
            int n = i32();
            if (n < 0) {
                throw new Malformed("a map of " + n);
            }
            Map<String, String> out = new TreeMap<>();
            String last = null;
            for (int i = 0; i < n; i++) {
                String k = string();
                if (last != null && compareUtf8(last, k) >= 0) {
                    throw new Malformed("the map's key " + k + " after " + last);
                }
                out.put(k, string());
                last = k;
            }
            return out;
        }

        /** Refuses bytes left over. */
        void end() {
            if (at != b.length) {
                throw new Malformed((b.length - at) + " bytes too many");
            }
        }
    }

    /** Reads exactly {@code n} bytes, or throws {@link EOFException} naming how many came. */
    static byte[] readFully(InputStream in, int n) throws IOException {
        byte[] out = in.readNBytes(n);
        if (out.length < n) {
            throw new EOFException("the stream ended after " + out.length + " of " + n + " bytes");
        }
        return out;
    }

    /** One frame's bytes after its length; null when the stream ends before a frame starts. */
    static byte[] readFrame(InputStream in) throws IOException {
        byte[] head = in.readNBytes(4);
        if (head.length == 0) {
            return null;
        }
        if (head.length < 4) {
            throw new EOFException("the stream ended inside a frame's length");
        }
        int n = (head[0] & 0xFF) << 24 | (head[1] & 0xFF) << 16 | (head[2] & 0xFF) << 8 | (head[3] & 0xFF);
        if (n < 1 || n > MAX_FRAME) {
            throw new Malformed("a frame of " + n + " bytes");
        }
        return readFully(in, n);
    }
}
