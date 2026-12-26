package fastrsc.server.ops;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

/**
 * The inbound log's disk half ({@link InboundLog}): the game thread fills preallocated chunks and hands each full one
 * over; a thread of its own compresses them with zstd into segment files under {@code inbound_log_dir}, starting a new
 * segment past {@link #segmentBytes} and deleting its oldest past {@code inbound_log_mb}, so its own segments there
 * take at most that; worlds sharing the directory each take their own cap. With no free chunk the game thread drops
 * the record from the disk, counts it, and writes a {@code LOST} record once a chunk is free again; it never waits.
 *
 * <p>A segment is {@code <server>-<yyyyMMdd-HHmmss-SSS>.ilog.zst}, a zstd stream of records, its first a {@code SEGMENT}
 * record naming the world; the game thread then writes a {@code PLAYER} record for everyone in the world
 * ({@link #rosterWanted}), so a segment names everyone it holds packets of, whatever older segments are gone.
 */
public final class InboundLogWriter {

    /** A chunk: its bytes and how many of them hold records. */
    private static final class Chunk {
        final byte[] bytes;
        int length;
        /** A marker chunk asking the writer to flush, not to write. */
        boolean flush;

        Chunk(int size) {
            this.bytes = new byte[size];
        }
    }

    static final int CHUNK_BYTES = 256 * 1024;
    /** How long a part-filled chunk waits for the game thread to fill it before it goes to disk anyway. */
    static final long HAND_OVER_MS = 2_000;
    static final String SUFFIX = ".ilog.zst";

    private final Path dir;
    private final long capBytes;
    final long segmentBytes;
    private final String server;
    private final byte[] segmentHeader;
    private volatile boolean rosterWanted;
    private final Consumer<String> log;
    private final BlockingQueue<Chunk> free;
    private final BlockingQueue<Chunk> full;
    private final Chunk flushMark = new Chunk(0);
    private Chunk current;
    private long currentSince;
    private long lostPackets;
    private long lostBytes;
    private long pendingLost;
    private final byte[] lost = new byte[10];
    private volatile boolean closed;
    private final Thread thread;
    private volatile Path segment;
    private volatile long written;
    private final Object flushed = new Object();
    private long flushRequests;
    private long flushesDone;

    /**
     * @param chunks how many chunks the game thread and the writer share
     * @param segmentHeader the body of the {@code SEGMENT} record each segment starts with
     */
    public InboundLogWriter(Path dir, long capBytes, String server, int chunks, byte[] segmentHeader, Consumer<String> log)
            throws IOException {
        Files.createDirectories(dir);
        this.dir = dir;
        this.capBytes = capBytes;
        this.segmentBytes = Math.max(1L << 20, Math.min(64L << 20, capBytes / 8));
        this.server = server.replaceAll("[^A-Za-z0-9_.-]", "_");
        this.segmentHeader = segmentHeader;
        this.log = log;
        this.free = new ArrayBlockingQueue<>(chunks);
        this.full = new ArrayBlockingQueue<>(chunks + 1);
        for (int i = 0; i < chunks; i++) {
            free.add(new Chunk(CHUNK_BYTES));
        }
        this.thread = Thread.ofPlatform().name(server + " : InboundLog").daemon().start(this::run);
    }

    /** Game thread: whether a new segment wants the players in the world named; asked once. */
    public boolean rosterWanted() {
        if (!rosterWanted) {
            return false;
        }
        rosterWanted = false;
        return true;
    }

    /** The segment being written, for a crash report to point at; null before the first. */
    public Path segment() {
        return segment;
    }

    /** The directory, the packets the disk lost to a writer behind, and the compressed bytes written. */
    public Path dir() {
        return dir;
    }

    public long lostPackets() {
        return lostPackets;
    }

    public long written() {
        return written;
    }

    /** Game thread: one record for the disk. */
    void append(int type, int body, byte[] head, int headLen, byte[] payload, int from, int payloadLen) {
        if (closed) {
            return;
        }
        if (pendingLost > 0 && type != InboundLog.LOST) {
            int len = InboundLog.putVarLong(lost, 0, pendingLost);
            if (room(1 + InboundLog.varLongSize(len) + len)) {
                pendingLost = 0;
                write(InboundLog.LOST, len, lost, len, null, 0, 0);
            }
        }
        int n = 1 + InboundLog.varLongSize(body) + body;
        if (!room(n)) {
            if (type == InboundLog.PACKET) {
                lostPackets++;
                pendingLost++;
            }
            lostBytes += n;
            return;
        }
        write(type, body, head, headLen, payload, from, payloadLen);
    }

    /** Whether the current chunk, or a free one, has {@code n} bytes; hands over a full one. Never waits. */
    private boolean room(int n) {
        if (n > CHUNK_BYTES) {
            return false;
        }
        if (current != null && current.length + n <= CHUNK_BYTES) {
            return true;
        }
        if (current != null) {
            full.offer(current);
            current = null;
        }
        current = free.poll();
        currentSince = System.currentTimeMillis();
        return current != null;
    }

    private void write(int type, int body, byte[] head, int headLen, byte[] payload, int from, int payloadLen) {
        byte[] b = current.bytes;
        int at = current.length;
        b[at++] = (byte) type;
        at = InboundLog.putVarLong(b, at, body);
        System.arraycopy(head, 0, b, at, headLen);
        at += headLen;
        if (payloadLen > 0) {
            System.arraycopy(payload, from, b, at, payloadLen);
            at += payloadLen;
        }
        current.length = at;
    }

    /** Game thread, at a tick's end: a chunk that has waited long enough goes to disk part filled. */
    void tickEnd(long wallMs) {
        if (current != null && current.length > 0 && System.currentTimeMillis() - currentSince >= HAND_OVER_MS) {
            full.offer(current);
            current = null;
        }
    }

    /** What the game thread holds goes to disk, and the writer syncs it; waits up to five seconds for that. */
    void flush() {
        if (closed) {
            return;
        }
        long ask;
        synchronized (flushed) {
            ask = ++flushRequests;
        }
        if (current != null && current.length > 0) {
            full.offer(current);
            current = null;
        }
        full.offer(flushMark);
        long until = System.currentTimeMillis() + 5_000;
        synchronized (flushed) {
            while (flushesDone < ask && System.currentTimeMillis() < until) {
                try {
                    flushed.wait(100);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    return;
                }
            }
        }
    }

    /** Flushed, then the writer stops with its segment closed. */
    void close() {
        if (closed) {
            return;
        }
        flush();
        closed = true;
        thread.interrupt();
        try {
            thread.join(10_000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        if (lostPackets > 0) {
            log.accept("ALERT the inbound log lost " + lostPackets + " packets (" + lostBytes + " bytes) to a writer behind");
        }
    }

    private OutputStream out;
    private CountingStream counted;

    private void run() {
        try {
            while (!closed || !full.isEmpty()) {
                Chunk c;
                try {
                    c = full.poll(1, TimeUnit.SECONDS);
                } catch (InterruptedException e) {
                    if (closed) {
                        break;
                    }
                    continue;
                }
                if (c == null) {
                    continue;
                }
                if (c == flushMark) {
                    if (out != null) {
                        out.flush();
                    }
                    synchronized (flushed) {
                        flushesDone++;
                        flushed.notifyAll();
                    }
                    continue;
                }
                if (out == null || counted.count >= segmentBytes) {
                    rotate();
                }
                out.write(c.bytes, 0, c.length);
                written = counted.count + closedBytes;
                c.length = 0;
                free.offer(c);
            }
            if (out != null) {
                out.close();
                out = null;
            }
        } catch (IOException | RuntimeException e) {
            log.accept("ALERT the inbound log's writer stopped: " + e);
            closed = true;
            synchronized (flushed) {
                flushesDone = Long.MAX_VALUE;
                flushed.notifyAll();
            }
        }
    }

    private long closedBytes;

    private void rotate() throws IOException {
        if (out != null) {
            out.close();
            closedBytes += counted.count;
        }
        String stamp = java.time.format.DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss-SSS").withZone(java.time.ZoneOffset.UTC)
                .format(java.time.Instant.now());
        Path p = dir.resolve(server + "-" + stamp + SUFFIX);
        counted = new CountingStream(Files.newOutputStream(p));
        out = new com.github.luben.zstd.ZstdOutputStream(counted, 3);
        segment = p;
        byte[] rec = new byte[1 + 5 + segmentHeader.length];
        int n = 0;
        rec[n++] = (byte) InboundLog.SEGMENT;
        n = InboundLog.putVarLong(rec, n, segmentHeader.length);
        System.arraycopy(segmentHeader, 0, rec, n, segmentHeader.length);
        out.write(rec, 0, n + segmentHeader.length);
        rosterWanted = true;
        prune(p);
    }

    /**
     * The oldest of this writer's own segments out until the rest, the current one at its full size, fit the cap.
     * Another writer's segments in the same directory are its own to keep.
     */
    private void prune(Path keep) throws IOException {
        List<Path> all = segments(dir).stream().filter(p -> own(p, server)).toList();
        // The current segment at its most: past its size by at most the chunk it rotates after.
        long total = segmentBytes + CHUNK_BYTES;
        for (Path p : all) {
            if (!p.equals(keep)) {
                total += Files.size(p);
            }
        }
        for (Path p : all) {
            if (total <= capBytes || p.equals(keep)) {
                continue;
            }
            total -= Files.size(p);
            Files.deleteIfExists(p);
        }
    }

    /** Whether {@code p} is a segment of writer {@code server}'s: {@code <server>-<yyyyMMdd-HHmmss-SSS>.ilog.zst}. */
    static boolean own(Path p, String server) {
        String name = p.getFileName().toString();
        String head = server + "-";
        return name.startsWith(head) && name.endsWith(SUFFIX)
                && name.substring(head.length(), name.length() - SUFFIX.length()).matches("[0-9]{8}-[0-9]{6}-[0-9]{3}");
    }

    /** The segments in {@code dir}, oldest first. */
    public static List<Path> segments(Path dir) throws IOException {
        if (!Files.isDirectory(dir)) {
            return List.of();
        }
        try (var s = Files.list(dir)) {
            return s.filter(p -> p.getFileName().toString().endsWith(SUFFIX)).sorted().toList();
        }
    }

    /** A stream counting what goes through it. */
    private static final class CountingStream extends java.io.FilterOutputStream {
        long count;

        CountingStream(OutputStream out) {
            super(out);
        }

        @Override
        public void write(int b) throws IOException {
            out.write(b);
            count++;
        }

        @Override
        public void write(byte[] b, int off, int len) throws IOException {
            out.write(b, off, len);
            count += len;
        }
    }
}
