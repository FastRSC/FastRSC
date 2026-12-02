package fastrsc.tools.authentic;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.zip.GZIPInputStream;

/**
 * An rscplus recording, read the way rscplus's own reader reads it (rscplus
 * {@code src/Replay/scraper/ReplayReader.java}, {@code ReplayEditor.java}; rscminus has the same pair).
 *
 * <p>A replay directory holds:
 * <ul>
 *   <li>{@code version.bin}: two big-endian ints, the recording format (0 to 5) and the client
 *       revision (235 for every Jagex recording);</li>
 *   <li>{@code keys.bin}: four ints per login attempt, the ISAAC keys the client put in its login
 *       block;</li>
 *   <li>{@code in.bin.gz} and {@code out.bin.gz} (or plain {@code .bin}): what the client read and
 *       wrote, as records of {@code int frame, int length, bytes}, ended by a frame of -1. A length
 *       of -1 marks a disconnect (format 1 and later). Format 3 and later append the SHA-256 of the
 *       records and the end marker, and every format may append one byte of rscminus's sanitising
 *       flags;</li>
 *   <li>{@code metadata.bin}: the length in frames, the save time in epoch milliseconds, then
 *       optionally the server's address as four ints, rscminus's conversion byte, a user field whose
 *       top bit means a free-to-play world, and a server-extension string.</li>
 * </ul>
 *
 * <p>The records are raw socket reads and writes, so the bytes are concatenated and framed again:
 * a length of one byte below 160, else two ({@code (b0 - 160) * 256 + b1}); the length counts the
 * opcode; below 160 the payload's last byte travels before the opcode; the opcode is shuffled by
 * ISAAC (net/RSCProtocolEncoderMain.java:47-100). The server stream starts with a login response
 * byte, bit 64 set on success. Reconnects within one recording are found as rscplus finds them,
 * by the shape of a fresh login (response, privacy settings, the welcome message) and, from format
 * 1, by the disconnect records; each candidate is accepted only when the next key decodes the two
 * packets a login always starts with.
 *
 * <p>The recorder zeroes the tail of any client write whose bytes look like a login block
 * ({@link #zeroed}). A packet whose opcode byte it zeroed is {@link Packet#SCRUBBED} and spends its
 * ISAAC value. Where it zeroed a length byte, the run is skipped; there, and wherever a packet and
 * the ones after it do not decode to known opcodes their layouts read exactly, the reader looks up
 * to 64 ISAAC values ahead for a skip under which the next four packets do, and counts a resync.
 */
public final class Replay {

    /** metadata.bin. {@code address} is null when the file has only the first two fields. */
    public record Metadata(int lengthFrames, long savedMillis, int[] address, int conversion, int userField,
                           String extension) {

        public boolean freeToPlay() {
            return (userField & (1 << 31)) != 0;
        }
    }

    /**
     * How one stream decoded.
     *
     * @param stop      null when the stream decoded to its end, else why decoding stopped early
     * @param checksum  "match", "mismatch" or "absent"
     * @param flags     rscminus's sanitising flags from the trailer: 1 public chat, 2 private chat,
     *                  4 friends and ignores, 8 version; -1 when absent
     * @param resyncs   client streams only: how often the ISAAC stream was found ahead of the recorded
     *                  packets, and {@code unrecorded} the values skipped in all
     * @param scrubbed  client streams only: packets whose opcode the recorder zeroed, and {@code gaps}
     *                  the zeroed runs that could not be framed at all
     */
    public record Stream(int bytes, int records, int disconnectRecords, boolean truncated, String checksum,
                         int flags, int sessions, int skippedKeys, int resyncs, int unrecorded, int scrubbed, int gaps,
                         String stop) {}

    public final Path dir;
    /** version.bin's format, -1 when the file is missing (rscminus then assumes 0). */
    public final int format;
    public final int revision;
    public final List<int[]> keys;
    public final Metadata metadata;
    public final List<Packet> server;
    public final List<Packet> client;
    public final Stream in;
    public final Stream out;

    private Replay(Path dir, int format, int revision, List<int[]> keys, Metadata metadata, List<Packet> server,
                   List<Packet> client, Stream in, Stream out) {
        this.dir = dir;
        this.format = format;
        this.revision = revision;
        this.keys = keys;
        this.metadata = metadata;
        this.server = server;
        this.client = client;
        this.in = in;
        this.out = out;
    }

    /** True when {@code dir} holds a replay: its keys and its server stream. */
    public static boolean isReplay(Path dir) {
        return Files.isRegularFile(dir.resolve("keys.bin")) && streamFile(dir, "in") != null;
    }

    public static Replay read(Path dir) throws IOException {
        int format = -1;
        int revision = 235;
        Path version = dir.resolve("version.bin");
        if (Files.isRegularFile(version) && Files.size(version) >= 8) {
            ByteBuffer b = ByteBuffer.wrap(Files.readAllBytes(version));
            format = b.getInt();
            revision = b.getInt();
        }
        byte[] keyBytes = Files.readAllBytes(dir.resolve("keys.bin"));
        ByteBuffer kb = ByteBuffer.wrap(keyBytes);
        List<int[]> keys = new ArrayList<>();
        for (int i = 0; i + 16 <= keyBytes.length; i += 16) {
            keys.add(new int[] {kb.getInt(), kb.getInt(), kb.getInt(), kb.getInt()});
        }
        Metadata metadata = metadata(dir.resolve("metadata.bin"));

        Raw inRaw = raw(streamFile(dir, "in"));
        Decoded in = decodeServer(inRaw, keys);
        Path outFile = streamFile(dir, "out");
        if (outFile == null) {
            return new Replay(dir, format, revision, keys, metadata, in.packets, List.of(), inRaw.summary(in),
                new Stream(0, 0, 0, false, "absent", -1, 0, 0, 0, 0, 0, 0, "no out.bin"));
        }
        Raw outRaw = raw(outFile);
        Decoded out = decodeClient(outRaw, keys);
        return new Replay(dir, format, revision, keys, metadata, in.packets, out.packets, inRaw.summary(in),
            outRaw.summary(out));
    }

    /** The last frame either stream reached. */
    public int lastFrame() {
        int last = 0;
        if (!server.isEmpty()) {
            last = server.getLast().frame();
        }
        if (!client.isEmpty()) {
            last = Math.max(last, client.getLast().frame());
        }
        return last;
    }

    private static Path streamFile(Path dir, String name) {
        Path gz = dir.resolve(name + ".bin.gz");
        if (Files.isRegularFile(gz)) {
            return gz;
        }
        Path plain = dir.resolve(name + ".bin");
        return Files.isRegularFile(plain) ? plain : null;
    }

    private static Metadata metadata(Path file) throws IOException {
        if (!Files.isRegularFile(file) || Files.size(file) < 12) {
            return null;
        }
        ByteBuffer b = ByteBuffer.wrap(Files.readAllBytes(file));
        int length = b.getInt();
        long saved = b.getLong();
        if (b.remaining() < 21) {
            return new Metadata(length, saved, null, 0, 0, "");
        }
        int[] address = {b.getInt(), b.getInt(), b.getInt(), b.getInt()};
        int conversion = b.get();
        int user = b.getInt();
        String extension = "";
        if (b.remaining() >= 4) {
            int n = b.getInt();
            if (n >= 0 && n <= b.remaining()) {
                byte[] s = new byte[n];
                b.get(s);
                extension = new String(s, java.nio.charset.StandardCharsets.ISO_8859_1);
            }
        }
        return new Metadata(length, saved, address, conversion, user, extension);
    }

    /** A stream's records, concatenated. */
    private record Raw(byte[] data, int[] starts, int[] frames, int records, int[] markers, boolean truncated,
                       String checksum, int flags) {

        int frameAt(int offset) {
            int i = Arrays.binarySearch(starts, 0, records, offset);
            if (i < 0) {
                i = -i - 2;
            }
            return i < 0 ? 0 : frames[i];
        }

        Stream summary(Decoded d) {
            return new Stream(data.length, records, markers.length, truncated, checksum, flags, d.sessions,
                d.skippedKeys, d.resyncs, d.unrecorded, d.scrubbed, d.gaps, d.stop);
        }
    }

    private static Raw raw(Path file) throws IOException {
        MessageDigest sha;
        try {
            sha = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
        ByteArrayOutputStream data = new ByteArrayOutputStream(1 << 20);
        int[] starts = new int[1024];
        int[] frames = new int[1024];
        int records = 0;
        List<Integer> markers = new ArrayList<>();
        boolean truncated = false;
        byte[] trailer = null;
        InputStream base = new BufferedInputStream(Files.newInputStream(file), 1 << 16);
        if (file.getFileName().toString().endsWith(".gz")) {
            base = new GZIPInputStream(base, 1 << 16);
        }
        ByteBuffer header = ByteBuffer.allocate(8);
        try (DataInputStream in = new DataInputStream(base)) {
            while (true) {
                int frame = in.readInt();
                header.clear();
                header.putInt(frame);
                sha.update(header.array(), 0, 4);
                if (frame == -1) {
                    trailer = in.readAllBytes();
                    break;
                }
                int length = in.readInt();
                header.clear();
                header.putInt(length);
                sha.update(header.array(), 0, 4);
                if (length == -1) {
                    markers.add(data.size());
                    continue;
                }
                if (length < 0) {
                    truncated = true;
                    break;
                }
                byte[] bytes = in.readNBytes(length);
                sha.update(bytes);
                if (records == starts.length) {
                    starts = Arrays.copyOf(starts, records * 2);
                    frames = Arrays.copyOf(frames, records * 2);
                }
                starts[records] = data.size();
                frames[records] = frame;
                records++;
                data.write(bytes);
                if (bytes.length < length) {
                    truncated = true;
                    break;
                }
            }
        } catch (EOFException | java.util.zip.ZipException e) {
            truncated = true;
        } catch (IOException e) {
            if (!"Unexpected end of ZLIB input stream".equals(e.getMessage())) {
                throw e;
            }
            truncated = true;
        }
        String checksum = "absent";
        int flags = -1;
        if (trailer != null) {
            if (trailer.length >= 32) {
                checksum = Arrays.equals(Arrays.copyOf(trailer, 32), sha.digest()) ? "match" : "mismatch";
                if (trailer.length > 32) {
                    flags = trailer[32];
                }
            } else if (trailer.length >= 1) {
                flags = trailer[0];
            }
        }
        return new Raw(data.toByteArray(), starts, frames, records,
            markers.stream().mapToInt(Integer::intValue).toArray(), truncated, checksum, flags);
    }

    private record Decoded(List<Packet> packets, int sessions, int skippedKeys, int resyncs, int unrecorded, int scrubbed,
                           int gaps, String stop) {

        Decoded(List<Packet> packets, int sessions, int skippedKeys, String stop) {
            this(packets, sessions, skippedKeys, 0, 0, 0, 0, stop);
        }
    }

    /** One framed packet at a position, its opcode still shuffled. */
    private record Frame(int start, int end, int wireOpcode, byte[] payload) {}

    private static Frame frame(byte[] data, int pos) {
        int n = data.length;
        if (pos >= n) {
            return null;
        }
        int length = data[pos++] & 0xFF;
        if (length >= 160) {
            if (pos >= n) {
                return null;
            }
            length = (length - 160) * 256 + (data[pos++] & 0xFF);
        }
        if (length == 0 || pos + length > n) {
            return null;
        }
        byte[] payload = new byte[length - 1];
        int opcode;
        if (length < 160 && length > 1) {
            payload[length - 2] = data[pos++];
            opcode = data[pos++] & 0xFF;
            System.arraycopy(data, pos, payload, 0, length - 2);
            pos += length - 2;
        } else {
            opcode = data[pos++] & 0xFF;
            System.arraycopy(data, pos, payload, 0, length - 1);
            pos += length - 1;
        }
        return new Frame(-1, pos, opcode, payload);
    }

    /** rscplus's shape of a fresh login, from the response byte: privacy settings then "Welc". */
    private static final int[] LOGIN_SHAPE = {
        -1, 0x05, -2, -1, -2, -2, -2, 0x1A, 0x00, -1, 0x03, 0x00, 0x00, 'W', 'e', 'l', 'c'};

    private static boolean loginShape(byte[] data, int pos) {
        if (data.length - pos < LOGIN_SHAPE.length) {
            return false;
        }
        for (int i = 0; i < LOGIN_SHAPE.length; i++) {
            int want = LOGIN_SHAPE[i];
            int got = data[pos + i] & 0xFF;
            if (want == -2 ? got > 1 : want >= 0 && got != want) {
                return false;
            }
        }
        return true;
    }

    /** Whether {@code keys} decode a login's first two packets from {@code pos}: privacy settings, then a message or the appearance screen. */
    private static boolean opensLogin(byte[] data, int pos, int[] keys) {
        Isaac isaac = new Isaac(keys);
        Frame first = frame(data, pos);
        if (first == null || ((first.wireOpcode - isaac.next()) & 0xFF) != 51) {
            return false;
        }
        Frame second = frame(data, first.end);
        if (second == null) {
            return false;
        }
        int op = (second.wireOpcode - isaac.next()) & 0xFF;
        return op == 131 || op == 59;
    }

    private static Decoded decodeServer(Raw raw, List<int[]> keys) {
        byte[] data = raw.data;
        Set<Integer> candidates = new HashSet<>();
        for (int p = 1; p < data.length; p++) {
            if (loginShape(data, p)) {
                candidates.add(p);
            }
        }
        for (int m : raw.markers) {
            candidates.add(m);
        }
        List<Packet> packets = new ArrayList<>();
        int pos = 0;
        boolean loggedIn = false;
        int keyIndex = -1;
        int session = -1;
        int skipped = 0;
        Isaac isaac = null;
        while (pos < data.length) {
            if (loggedIn) {
                for (int skip = 0; skip <= 2; skip++) {
                    int at = pos + skip;
                    if (candidates.contains(at) && at + 1 < data.length && (data[at] & 64) != 0
                        && keyIndex + 1 < keys.size() && nextKey(data, at + 1, keys, keyIndex) >= 0) {
                        pos = at;
                        loggedIn = false;
                        break;
                    }
                }
            }
            if (!loggedIn) {
                int response = data[pos] & 0xFF;
                int frame = raw.frameAt(pos);
                pos++;
                session++;
                if ((response & 64) != 0) {
                    int k = nextKey(data, pos, keys, keyIndex);
                    if (k < 0) {
                        packets.add(new Packet(true, frame, session, Packet.CONNECT, new byte[] {(byte) response}));
                        return new Decoded(packets, session + 1, skipped, "no key opens login at byte " + pos);
                    }
                    skipped += k - keyIndex - 1;
                    keyIndex = k;
                    isaac = new Isaac(keys.get(k));
                    loggedIn = true;
                }
                packets.add(new Packet(true, frame, session, Packet.CONNECT, new byte[] {(byte) response}));
                continue;
            }
            Frame f = frame(data, pos);
            if (f == null) {
                return new Decoded(packets, session + 1, skipped, "partial packet at byte " + pos);
            }
            int opcode = (f.wireOpcode - isaac.next()) & 0xFF;
            packets.add(new Packet(true, raw.frameAt(f.end - 1), session, opcode, f.payload));
            pos = f.end;
        }
        return new Decoded(packets, session + 1, skipped, null);
    }

    private static int nextKey(byte[] data, int pos, List<int[]> keys, int keyIndex) {
        for (int k = keyIndex + 1; k < keys.size(); k++) {
            if (opensLogin(data, pos, keys.get(k))) {
                return k;
            }
        }
        return -1;
    }

    /** A client login packet at the opcode position: opcode 0, the reconnect flag, then int 235. */
    private static boolean loginPacket(byte[] data, int opcodeAt) {
        if (opcodeAt < 0 || opcodeAt + 6 > data.length) {
            return false;
        }
        return data[opcodeAt] == 0 && (data[opcodeAt + 1] == 0 || data[opcodeAt + 1] == 1) && data[opcodeAt + 2] == 0
            && data[opcodeAt + 3] == 0 && data[opcodeAt + 4] == 0 && (data[opcodeAt + 5] & 0xFF) == 235;
    }

    /** How far ahead of the recorded packets the client's ISAAC stream is searched, and how many packets must then fit. */
    private static final int RESYNC_REACH = 64;
    private static final int RESYNC_WINDOW = 4;

    private enum Kind { PACKET, LOGIN, SCRUBBED, GAP }

    /**
     * The byte ranges rscplus's recorder zeroed: in each write, from the byte after the first 235
     * among bytes 5 to 14 that has a 0 five bytes before and a 0 or 1 four before, to the write's end
     * (rscplus {@code Replay.dumpRawOutputStream}). It is meant to blank the login block's
     * credentials, and also hits an ordinary write whose bytes happen to match.
     */
    private static int[] zeroed(Raw raw) {
        int[] from = new int[raw.records];
        for (int r = 0; r < raw.records; r++) {
            int s = raw.starts[r];
            int e = r + 1 < raw.records ? raw.starts[r + 1] : raw.data.length;
            from[r] = e;
            for (int i = s + 5; i < s + Math.min(15, e - s); i++) {
                if ((raw.data[i] & 0xFF) == 235 && raw.data[i - 5] == 0 && (raw.data[i - 4] == 0 || raw.data[i - 4] == 1)) {
                    from[r] = i + 1;
                    break;
                }
            }
        }
        return from;
    }

    private static Decoded decodeClient(Raw raw, List<int[]> keys) {
        byte[] data = raw.data;
        int[] zeroedFrom = zeroed(raw);
        List<Frame> frames = new ArrayList<>();
        List<Kind> kinds = new ArrayList<>();
        String stop = null;
        int pos = 0;
        while (pos < data.length) {
            int record = Arrays.binarySearch(raw.starts, 0, raw.records, pos);
            record = record < 0 ? -record - 2 : record;
            int recordEnd = record + 1 < raw.records ? raw.starts[record + 1] : data.length;
            int zeroFrom = record >= 0 ? zeroedFrom[record] : data.length;
            int lengthBytes = (data[pos] & 0xFF) >= 160 ? 2 : 1;
            Frame f = frame(data, pos);
            boolean login = f != null && f.wireOpcode == 0 && (loginPacket(data, pos + lengthBytes)
                || f.payload.length >= 5 && loginPacket(data, pos + lengthBytes + 1));
            if (!login && pos + lengthBytes > zeroFrom) {
                frames.add(new Frame(pos, recordEnd, 0, new byte[0]));
                kinds.add(Kind.GAP);
                pos = recordEnd;
                continue;
            }
            if (f == null) {
                stop = "partial packet at byte " + pos;
                break;
            }
            int opcodeAt = pos + lengthBytes + (f.payload.length > 0 && f.payload.length + 1 < 160 ? 1 : 0);
            frames.add(new Frame(pos, f.end, f.wireOpcode, f.payload));
            kinds.add(frames.size() == 1 || login ? Kind.LOGIN : opcodeAt >= zeroFrom ? Kind.SCRUBBED : Kind.PACKET);
            pos = f.end;
        }
        List<Packet> packets = new ArrayList<>(frames.size());
        int keyIndex = -1;
        int session = -1;
        int resyncs = 0;
        int unrecorded = 0;
        int scrubbed = 0;
        int gaps = 0;
        boolean afterGap = false;
        Isaac isaac = null;
        for (int i = 0; i < frames.size(); i++) {
            Frame f = frames.get(i);
            int frame = raw.frameAt(f.end - 1);
            switch (kinds.get(i)) {
                case LOGIN -> {
                    if (f.wireOpcode != 0) {
                        return new Decoded(packets, session + 1, 0, resyncs, unrecorded, scrubbed, gaps,
                            "expected a login packet at byte " + f.start);
                    }
                    keyIndex++;
                    session++;
                    if (keyIndex >= keys.size()) {
                        return new Decoded(packets, session + 1, 0, resyncs, unrecorded, scrubbed, gaps,
                            "more logins than keys at byte " + f.start);
                    }
                    isaac = new Isaac(keys.get(keyIndex));
                    afterGap = false;
                    packets.add(new Packet(false, frame, session, Packet.CONNECT, f.payload));
                }
                case GAP -> {
                    gaps++;
                    afterGap = true;
                }
                case SCRUBBED -> {
                    scrubbed++;
                    isaac.next();
                    packets.add(new Packet(false, frame, session, Packet.SCRUBBED, f.payload));
                }
                case PACKET -> {
                    if (afterGap || !fits(frames, kinds, i, 1, isaac.copy())) {
                        int ahead = resync(frames, kinds, i, isaac, afterGap);
                        if (ahead > 0) {
                            for (int k = 0; k < ahead; k++) {
                                isaac.next();
                            }
                            resyncs++;
                            unrecorded += ahead;
                        }
                        afterGap = false;
                    }
                    packets.add(new Packet(false, frame, session, (f.wireOpcode - isaac.next()) & 0xFF, f.payload));
                }
            }
        }
        return new Decoded(packets, session + 1, 0, resyncs, unrecorded, scrubbed, gaps, stop);
    }

    /**
     * How many ISAAC values the client spent on packets the recorder never saw before frame {@code i}:
     * the smallest skip under which the next {@link #RESYNC_WINDOW} packets all fit their layouts, when
     * without a skip the packets after this one do not all fit (after a gap: when the packets from this
     * one do not). 0 when there is none.
     */
    private static int resync(List<Frame> frames, List<Kind> kinds, int i, Isaac isaac, boolean afterGap) {
        if (afterGap ? fits(frames, kinds, i, RESYNC_WINDOW, isaac.copy())
            : fits(frames, kinds, i + 1, RESYNC_WINDOW - 1, advanced(isaac, 1))) {
            return 0;
        }
        for (int skip = 1; skip <= RESYNC_REACH; skip++) {
            if (fits(frames, kinds, i, RESYNC_WINDOW, advanced(isaac, skip))) {
                return skip;
            }
        }
        return 0;
    }

    private static Isaac advanced(Isaac isaac, int n) {
        Isaac c = isaac.copy();
        for (int k = 0; k < n; k++) {
            c.next();
        }
        return c;
    }

    /** Whether {@code count} packets from {@code from}, up to the next login, decode to known opcodes their layouts read exactly. */
    private static boolean fits(List<Frame> frames, List<Kind> kinds, int from, int count, Isaac isaac) {
        for (int i = from; i < Math.min(frames.size(), from + count); i++) {
            Kind k = kinds.get(i);
            if (k == Kind.LOGIN || k == Kind.GAP) {
                return true;
            }
            if (k == Kind.SCRUBBED) {
                isaac.next();
                continue;
            }
            Frame f = frames.get(i);
            int opcode = (f.wireOpcode - isaac.next()) & 0xFF;
            if (!Opcodes.knownClient(opcode)) {
                return false;
            }
            Layouts.Check c = Layouts.check(new Packet(false, 0, 0, opcode, f.payload));
            if (c.fit() != Layouts.Fit.EXACT) {
                return false;
            }
        }
        return true;
    }
}
