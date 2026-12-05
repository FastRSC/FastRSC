package fastrsc.server.audit;

import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.time.Instant;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.function.Consumer;
import java.util.function.Supplier;
import java.util.zip.GZIPOutputStream;

/**
 * A world's audit log (docs/item-integrity.md §14.6): what passed between characters, what each save covered and how
 * the store answered it, and, where the world asks for it, every change of an inventory, a bank or what is worn. A file
 * per world and hour, {@code <dir>/<world's name>-<yyyyMMdd>-<HH>.audit} (UTC), appended to and gzipped once its hour
 * is over. Upstream keeps no such record, a deliberate deviation (design §2, D-audit-log).
 *
 * <p>The game thread appends records to arrays, and {@link #flush} formats them and hands the bytes to a writer thread of
 * the log's own, which writes each flush in order, so the game thread never waits on the disk. The save pass flushes
 * before it hands a save to the store, and the store's commit waits for that flush to be written
 * ({@link fastrsc.server.persist.CharacterStore.AuditBarrier}), so the lines of everything a stored save covers reached
 * the operating system before the commit was sent. Past {@link #HELD} bytes handed and not yet written, a flush waits for
 * the writer. A second thread syncs the file once a second and compresses the files of past hours, {@link #SLICE} bytes
 * of them a second, one world's slice at a time in a JVM: every world's hour ends at once, and a whole hour's file
 * compressed at once is a second of a core's work. Nothing here throws into the game: a file that cannot be written is
 * logged and tried again.
 *
 * <p>A line is tab-separated: its kind, the wall clock at its flush (epoch ms), the save pass it happened before
 * ({@code GameWorld.savePass}), the world's number, then
 * <ul>
 *   <li>{@code H}, one side of a hand-over, and {@code M}, a change at a container's funnel: character id, name,
 *       container ({@code I}nventory, {@code B}ank, {@code E}quipment), item id, noted (0 or 1), signed amount, cause,
 *       and the pairing number the two sides of a hand-over share (0 on {@code M});</li>
 *   <li>{@code F}, a hand-over one of whose sides could not be saved: as {@code H}, then {@code possible-duplicate}
 *       (the character gave) or {@code possible-loss} (it received), the cluster's number and the other character's
 *       id;</li>
 *   <li>{@code T}, a save taken by the pass: character id, name, {@code save}, {@code autosave} or {@code logout}, the
 *       cluster's number (0 alone), its members' ids and, where movements are logged, the {@link #sum} of what the
 *       character holds as the save takes it, in hex; or a character an auction house operation writes: id, name,
 *       {@code auction}, the operation's cluster number, the ids of the characters it writes, its player's first. Its
 *       hand-over lines come just before;</li>
 *   <li>{@code A}, the store's answer: character id, name, {@code committed}, {@code refused}, {@code unreachable} or
 *       {@code session-lost}, the cluster's number, the reason; for an auction house operation, the player's id and name,
 *       {@code committed}, {@code refused}, {@code unknown} (held until the store says whether it landed, then a second
 *       line) or {@code session-lost}, its cluster number, then {@code auction}, its key and a detail: a sale's listing
 *       id; and for each other character it left out, its session lost alone, a {@code session-lost} line and its
 *       hand-overs' {@code F} lines;</li>
 *   <li>{@code C}, a cluster the store split: its number, {@code split}, the ids committed, the ids refused;</li>
 *   <li>{@code B}, a boot, and {@code Z}, a clean stop: the instance's number. A boot not preceded by a stop followed
 *       a death: what stood on the ground or in a shop's stock then is gone, and so is whatever a character's last
 *       committed save does not cover.</li>
 * </ul>
 */
public final class AuditLog implements AutoCloseable, fastrsc.server.persist.CharacterStore.AuditBarrier {

    /** The bytes handed to the writer and not yet written past which a flush waits: hours of a busy world's lines. */
    static final long HELD = 64L << 20;
    private final long held;

    public static final char INVENTORY = 'I';
    public static final char BANK = 'B';
    public static final char EQUIPMENT = 'E';

    public static final String DROP = "drop";
    public static final String TAKE = "take";
    public static final String TRADE = "trade";
    public static final String STAKE = "stake";
    public static final String DEATH = "death";
    public static final String SHOP_SALE = "shop-sale";
    public static final String SHOP_BUY = "shop-buy";
    public static final String USE_ON_PLAYER = "use-on-player";
    public static final String STAFF = "staff";
    public static final String AMMUNITION = "ammunition";
    /** An item that found no room in the pack it was meant for and went to the ground. */
    public static final String OVERFLOW = "overflow";
    /** An item a script laid on the ground for the player it acts for. */
    public static final String LAID = "laid";
    public static final String AUCTION = "auction";
    public static final String AUCTION_PAY = "auction-pay";
    public static final String AUCTION_CANCEL = "auction-cancel";
    public static final String AUCTION_COLLECT = "auction-collect";

    private static final DateTimeFormatter HOUR = DateTimeFormatter.ofPattern("yyyyMMdd-HH").withZone(ZoneOffset.UTC);
    private static final long HOUR_MS = 3_600_000L;
    /** 2026-01-01T00:00:00Z: the numbers start from the boot's distance to it, so a later boot's are all higher. */
    private static final long NUMBER_EPOCH_MS = 1_767_225_600_000L;
    private static final long ALERT_EVERY_MS = 60_000L;
    /** The bytes of past hours' files compressed at each of the syncing thread's rounds, a second apart. */
    static final int SLICE = 2 << 20;
    /** Held through a slice, so that the worlds of a JVM compress one at a time. */
    private static final Object SLICING = new Object();

    private final fastrsc.server.model.GameWorld game;
    private final Path dir;
    private final String stem;
    private final int world;
    private final boolean movements;
    private final Consumer<String> log;
    private final long instance;
    private long numbers;

    /**
     * What the game thread is doing, for the cause of a change no hand-over names: the event or the packet being run,
     * set by whoever runs it; null between them.
     */
    public Object scope;
    /** The name of the script the game thread is running, null outside one; set by the content runtime. */
    public Supplier<String> running = () -> null;

    private int count;
    private byte[] kinds = new byte[256];
    private Object[] whos = new Object[256];
    private Object[] texts = new Object[256];
    private long[] passes = new long[256];
    private long[] amounts = new long[256];
    private long[] pairs = new long[256];
    private int[] items = new int[256];
    private byte[] flags = new byte[256];

    private byte[] out = new byte[8192];
    private int at;
    private final java.util.IdentityHashMap<Object, String> causeNames = new java.util.IdentityHashMap<>();

    /** The writer's file and its hour; the closing thread's once the writer has stopped. */
    private FileChannel channel;
    private long hour = -1;
    private long alertAt;
    /** Flushes handed to the writer and flushes written or failed, each numbered from 1; and the bytes between them. */
    private volatile long handed;
    private volatile long written;
    private long heldBytes;
    /**
     * Guards {@link #heldBytes}; a flush and a commit wait on {@link #moved}. Not a monitor: the store's commits wait on
     * virtual threads, and one in {@code Object.wait} can stay mounted on its carrier (JDK 27.0.1).
     */
    private final java.util.concurrent.locks.ReentrantLock progress = new java.util.concurrent.locks.ReentrantLock();
    private final java.util.concurrent.locks.Condition moved = progress.newCondition();
    private final LinkedBlockingQueue<Chunk> queue = new LinkedBlockingQueue<>();
    private Thread writer;
    /** The writer thread calls it with each flush's number before writing it: a test's hold on the disk. */
    public volatile java.util.function.LongConsumer writing = seq -> {};
    private volatile boolean dirty;
    private volatile FileChannel syncing;
    final java.util.concurrent.ConcurrentLinkedQueue<Path> rotated = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private Thread syncer;
    private volatile boolean closed;
    /** The bytes a round compresses; a test's own. */
    int slice = SLICE;
    /** The wall clock flushes are stamped with and the hours are named by; a test's own. */
    java.util.function.LongSupplier clock = System::currentTimeMillis;
    /** Called with the name of each step of a compression's end as it is reached: a test's kill at that point. */
    volatile Consumer<String> step = s -> {};
    /** The past hour's file being compressed, between the syncing thread's rounds. */
    private Compressing compressing;
    private final byte[] sliceBuffer = new byte[1 << 16];

    private volatile long lines;
    private volatile long bytes;
    private volatile long failures;

    /** A world's log that keeps numbers and writes nothing: a world with no log directory, or with the log off. */
    public AuditLog(fastrsc.server.model.GameWorld game) {
        this(game, null, "", 0, false, line -> {}, HELD);
    }

    /** A log not yet {@link #start started}, keeping up to {@code held} bytes handed and not yet written. */
    AuditLog(fastrsc.server.model.GameWorld game, Path dir, String stem, int world, boolean movements, Consumer<String> log, long held) {
        this.game = game;
        this.held = held;
        this.dir = dir;
        this.stem = stem;
        this.world = world;
        this.movements = movements && dir != null;
        this.log = log;
        long now = System.currentTimeMillis();
        this.instance = now;
        this.numbers = Math.max(0, now - NUMBER_EPOCH_MS) << 20;
    }

    /**
     * The log of the world {@code game}, named {@code name}, number {@code world}, in {@code dir}: its boot line written, the files of
     * earlier hours left uncompressed by a death queued for compression.
     *
     * @param movements whether every container change is logged ({@code M} lines), not the hand-overs and saves alone
     */
    public static AuditLog open(fastrsc.server.model.GameWorld game, Path dir, String name, int world, boolean movements,
            Consumer<String> log) {
        return start(new AuditLog(game, dir, name.toLowerCase(java.util.Locale.ROOT).trim().replace(' ', '_'), world, movements, log,
                HELD), name);
    }

    /** {@code a}, whose threads are named for {@code name}, with its boot line written. */
    static AuditLog start(AuditLog a, String name) {
        Path dir = a.dir;
        long now = a.clock.getAsLong();
        // The writer's hours start here and never go back, so it never opens a file queued below.
        a.hour = now / HOUR_MS;
        try {
            Files.createDirectories(dir);
            String current = a.fileName(now);
            List<Path> earlier = new ArrayList<>();
            try (var files = Files.newDirectoryStream(dir, a.stem + "-*.audit")) {
                for (Path p : files) {
                    // A later hour's file, from a run whose clock was ahead, is written on when its hour comes.
                    if (p.getFileName().toString().compareTo(current) < 0) {
                        earlier.add(p);
                    }
                }
            }
            earlier.sort(java.util.Comparator.comparing(p -> p.getFileName().toString()));
            a.rotated.addAll(earlier);
        } catch (IOException | RuntimeException e) {
            a.failed(e);
        }
        a.writer = Thread.ofPlatform().daemon().name(name + " : audit log writer").start(a::write);
        a.text('B', 0, Long.toString(a.instance) + "\t" + (a.movements ? "movements" : "hand-overs"));
        a.flush();
        a.syncer = Thread.ofPlatform().daemon().name(name + " : audit log").start(a::sync);
        return a;
    }

    /** Whether anything is written at all. */
    public boolean on() {
        return dir != null;
    }

    /** Whether container changes are logged. */
    public boolean movements() {
        return movements;
    }

    /** The next number of this world's own: a pairing's, a cluster's. Higher than any an earlier boot gave. */
    public long number() {
        return ++numbers;
    }

    /** The ground item's number, given at its first asking. */
    public long number(GroundItem g) {
        if (g.number == 0) {
            g.number = ++numbers;
        }
        return g.number;
    }

    /**
     * What a holding of {@code amount} of an item in a container adds to a character's sum, modulo 2^64. The sum is
     * linear, so between two saves it moves by the sum of the changes logged between them, whatever their order; the
     * factor is odd, so a difference that is one item's gives that item's amount back.
     */
    public static long weight(char container, int item, boolean noted) {
        long z = ((long) container << 40 | (long) item << 1 | (noted ? 1 : 0)) + 0x9E3779B97F4A7C15L;
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return (z ^ z >>> 31) | 1;
    }

    /** The sum of everything {@code p} holds: its inventory, what it wears in the equipment slots, its bank. */
    public static long sum(Player p) {
        long sum = 0;
        for (fastrsc.server.model.player.Item i : p.inventory) {
            sum += i.amount * weight(INVENTORY, i.id, i.noted);
        }
        for (fastrsc.server.model.player.Item i : p.equipment) {
            if (i != null) {
                sum += i.amount * weight(EQUIPMENT, i.id, i.noted);
            }
        }
        for (fastrsc.server.model.player.Item i : p.bank) {
            sum += i.amount * weight(BANK, i.id, false);
        }
        return sum;
    }

    /** One side of a hand-over: {@code amount} is what the character's container gained, negative for what it gave. */
    public void side(Player p, char container, int item, boolean noted, long amount, String cause, long pair) {
        if (dir == null) {
            return;
        }
        add((byte) 'H', p, cause, game.savePass, container, item, noted, amount, pair);
    }

    /** A container of the character's changed by {@code amount}; logged where the world logs movements. */
    public void moved(Player p, char container, int item, boolean noted, long amount) {
        if (!movements) {
            return;
        }
        Object cause = running.get();
        if (cause == null) {
            cause = scope;
        }
        add((byte) 'M', p, cause, game.savePass, container, item, noted, amount, 0);
    }

    /** A line of {@code kind} whose columns after the world's number are {@code columns}, tab-separated. */
    public void text(char kind, long pass, String columns) {
        if (dir == null) {
            return;
        }
        add((byte) kind, null, columns, pass, ' ', 0, false, 0, 0);
    }

    /**
     * An {@code F} line: {@code p}'s side of a hand-over of cluster {@code cluster} with the character {@code other},
     * which the store may hold for one of the two and not the other.
     */
    public void flagged(Player p, fastrsc.server.persist.Handover h, long cluster) {
        if (dir == null) {
            return;
        }
        boolean gave = h.giver() == p.databaseId;
        text('F', h.pass(), p.databaseId + "\t" + p.username + "\t" + INVENTORY + "\t" + h.item() + "\t" + (h.noted() ? 1 : 0) + "\t"
                + (gave ? -h.amount() : h.amount()) + "\t" + h.cause() + "\t" + h.pair() + "\t"
                + (gave ? "possible-duplicate" : "possible-loss") + "\t" + cluster + "\t" + (gave ? h.taker() : h.giver()));
    }

    private void add(byte kind, Object who, Object text, long pass, char container, int item, boolean noted, long amount, long pair) {
        int i = count;
        if (i == kinds.length) {
            int n = i * 2;
            kinds = Arrays.copyOf(kinds, n);
            whos = Arrays.copyOf(whos, n);
            texts = Arrays.copyOf(texts, n);
            passes = Arrays.copyOf(passes, n);
            amounts = Arrays.copyOf(amounts, n);
            pairs = Arrays.copyOf(pairs, n);
            items = Arrays.copyOf(items, n);
            flags = Arrays.copyOf(flags, n);
        }
        kinds[i] = kind;
        whos[i] = who;
        texts[i] = text;
        passes[i] = pass;
        amounts[i] = amount;
        pairs[i] = pair;
        items[i] = item;
        flags[i] = (byte) (container | (noted ? 0x80 : 0));
        count = i + 1;
    }

    /**
     * Every record so far, formatted and handed to the writer: the flush's number, which {@link #awaitWritten} takes; the
     * last flush's when there is nothing to hand. The save pass calls it before it hands its saves to the store, whose
     * commit waits for it.
     */
    public long flush() {
        int n = count;
        if (n == 0) {
            return handed;
        }
        count = 0;
        if (dir == null) {
            return handed;
        }
        try {
            long now = clock.getAsLong();
            at = 0;
            for (int i = 0; i < n; i++) {
                format(i, now);
            }
            Chunk c = new Chunk(handed + 1, Arrays.copyOf(out, at), n, now);
            if (closed) {
                // The writer has stopped: written here, as the stop wrote the last of its own.
                writeChunks(List.of(c));
                handed = c.seq;
                progressed(c.seq, 0);
                return c.seq;
            }
            // An interrupt is kept for after: the lines are handed over whatever, as a save that covers them may follow.
            boolean interrupted = false;
            progress.lock();
            try {
                while (heldBytes > 0 && heldBytes + c.bytes.length > held) {
                    try {
                        moved.await();
                    } catch (InterruptedException e) {
                        interrupted = true;
                    }
                }
                heldBytes += c.bytes.length;
            } finally {
                progress.unlock();
            }
            handed = c.seq;
            queue.add(c);
            if (interrupted) {
                Thread.currentThread().interrupt();
            }
            return c.seq;
        } catch (RuntimeException e) {
            failed(e);
            return handed;
        } finally {
            Arrays.fill(whos, 0, n, null);
            Arrays.fill(texts, 0, n, null);
            if (out.length > 1 << 20) {
                out = new byte[8192];
            }
        }
    }

    @Override
    public long handed() {
        return handed;
    }

    /** Returns once flush {@code seq} is with the operating system, or its write failed and was reported. */
    @Override
    public void awaitWritten(long seq) {
        if (written >= seq) {
            return;
        }
        boolean interrupted = false;
        progress.lock();
        try {
            while (written < seq) {
                try {
                    moved.await();
                } catch (InterruptedException e) {
                    interrupted = true;
                }
            }
        } finally {
            progress.unlock();
        }
        if (interrupted) {
            Thread.currentThread().interrupt();
        }
    }

    /** A flush's lines, as handed to the writer: its number, its bytes, how many lines, and the wall clock it took. */
    private record Chunk(long seq, byte[] bytes, int lines, long at) {}

    /** The writer's last item, which {@link #end} queues. */
    private static final Chunk STOP = new Chunk(-1, new byte[0], 0, 0);

    /** The writer thread: each run of flushes the queue holds, written in order. */
    private void write() {
        List<Chunk> run = new ArrayList<>();
        while (true) {
            try {
                run.add(queue.take());
            } catch (InterruptedException e) {
                continue;
            }
            queue.drainTo(run);
            boolean stop = run.getLast() == STOP;
            if (stop) {
                run.removeLast();
            }
            if (!run.isEmpty()) {
                long bytes = 0;
                for (Chunk c : run) {
                    bytes += c.bytes.length;
                }
                // A commit waits for this run: whatever happens to the write, it is counted done, its failure reported.
                try {
                    for (Chunk c : run) {
                        writing.accept(c.seq);
                    }
                    writeChunks(run);
                } catch (Throwable t) {
                    failed(t);
                } finally {
                    progressed(run.getLast().seq, bytes);
                }
            }
            run.clear();
            if (stop) {
                return;
            }
        }
    }

    private void progressed(long seq, long bytes) {
        progress.lock();
        try {
            written = seq;
            heldBytes -= bytes;
            moved.signalAll();
        } finally {
            progress.unlock();
        }
    }

    /** {@code run}'s bytes, each hour's in one gathering {@code write}; a failure loses the lines it could not write. */
    private void writeChunks(List<Chunk> run) {
        int from = 0;
        while (from < run.size()) {
            // A flush stamped before the current hour, the clock stepped back, goes to the current hour's file: an earlier
            // hour's may be queued for compression, which deletes it.
            long h = Math.max(run.get(from).at / HOUR_MS, hour);
            int to = from + 1;
            while (to < run.size() && Math.max(run.get(to).at / HOUR_MS, h) == h) {
                to++;
            }
            try {
                if (h != hour || channel == null) {
                    rotate(h);
                }
                ByteBuffer[] bs = new ByteBuffer[to - from];
                long n = 0;
                int lineCount = 0;
                for (int i = from; i < to; i++) {
                    bs[i - from] = ByteBuffer.wrap(run.get(i).bytes);
                    n += run.get(i).bytes.length;
                    lineCount += run.get(i).lines;
                }
                long left = n;
                while (left > 0) {
                    left -= channel.write(bs);
                }
                lines += lineCount;
                bytes += n;
                dirty = true;
            } catch (IOException | RuntimeException e) {
                failed(e);
                drop();
            }
            from = to;
        }
    }

    private void format(int i, long now) {
        byte kind = kinds[i];
        put((char) kind);
        tab(now);
        tab(passes[i]);
        tab(world);
        if (kind == 'H' || kind == 'M') {
            Player p = (Player) whos[i];
            tab(p.databaseId);
            tab(p.username);
            put('\t');
            put((char) (flags[i] & 0x7f));
            tab(items[i]);
            put('\t');
            put((flags[i] & 0x80) != 0 ? '1' : '0');
            tab(amounts[i]);
            tab(causeName(texts[i]));
            tab(pairs[i]);
        } else {
            tab((String) texts[i]);
        }
        put('\n');
    }

    /** A cause as the file names it: an event's or a script's name without its package, a packet's opcode. */
    private String causeName(Object cause) {
        if (cause == null) {
            return "engine";
        }
        String name = causeNames.get(cause);
        if (name == null) {
            String s = cause.toString();
            int dollar = s.indexOf('$');
            int dot = s.lastIndexOf('.', dollar < 0 ? s.length() : dollar);
            // A script is named <class>.on<Trigger>, which stays whole; an engine event by its class with its package.
            name = s.startsWith("fastrsc.") && dot >= 0 ? s.substring(dot + 1) : s;
            if (causeNames.size() < 4096) {
                causeNames.put(cause, name);
            }
        }
        return name;
    }

    private void room(int n) {
        if (at + n > out.length) {
            out = Arrays.copyOf(out, Math.max(out.length * 2, at + n));
        }
    }

    private void put(char c) {
        room(1);
        out[at++] = (byte) c;
    }

    private void tab(long v) {
        room(21);
        out[at++] = '\t';
        if (v < 0) {
            out[at++] = '-';
        }
        int start = at;
        // Digits of the negative value, so Long.MIN_VALUE needs no case of its own.
        long r = v > 0 ? -v : v;
        do {
            out[at++] = (byte) ('0' - r % 10);
            r /= 10;
        } while (r != 0);
        for (int a = start, b = at - 1; a < b; a++, b--) {
            byte t = out[a];
            out[a] = out[b];
            out[b] = t;
        }
    }

    /** {@code s} after a tab; a line break in it is written as a space, and a character outside ASCII as {@code ?}. */
    private void tab(String s) {
        int n = s.length();
        room(n + 1);
        out[at++] = '\t';
        for (int i = 0; i < n; i++) {
            char c = s.charAt(i);
            out[at++] = (byte) (c == '\n' || c == '\r' ? ' ' : c < 0x80 ? c : '?');
        }
    }

    private String fileName(long ms) {
        return stem + "-" + HOUR.format(Instant.ofEpochMilli(ms)) + ".audit";
    }

    /** The writer on hour {@code h}'s file; the hour it leaves on disk and queued for compression. */
    private void rotate(long h) throws IOException {
        Path old = hour >= 0 && h != hour ? dir.resolve(fileName(hour * HOUR_MS)) : null;
        if (old != null && channel != null) {
            try {
                channel.force(false);
            } catch (IOException e) {
                failed(e);
            }
        }
        drop();
        channel = FileChannel.open(dir.resolve(fileName(h * HOUR_MS)), StandardOpenOption.CREATE, StandardOpenOption.WRITE,
                StandardOpenOption.APPEND);
        hour = h;
        syncing = channel;
        if (old != null) {
            rotated.add(old);
        }
    }

    private void drop() {
        FileChannel c = channel;
        channel = null;
        syncing = null;
        if (c != null) {
            try {
                c.close();
            } catch (IOException e) {
                // The file is opened anew at the next flush.
            }
        }
    }

    /** Called by the writer, the syncing thread and a flush after the stop. */
    private synchronized void failed(Throwable e) {
        failures++;
        long now = System.currentTimeMillis();
        if (now >= alertAt) {
            alertAt = now + ALERT_EVERY_MS;
            try {
                log.accept("ALERT the audit log in " + dir + " could not be written, " + failures + " time(s) so far; its lines since are lost: " + e);
            } catch (RuntimeException ignored) {
                // The log's own failure must not reach the game.
            }
        }
    }

    /** The log's thread: the file synced once a second when it was written, and a slice of past hours' files compressed. */
    private void sync() {
        while (!closed) {
            try {
                Thread.sleep(1_000);
            } catch (InterruptedException e) {
                break;
            }
            syncNow();
            compressSlice();
        }
        abandon();
    }

    private void syncNow() {
        if (!dirty) {
            return;
        }
        dirty = false;
        FileChannel c = syncing;
        if (c != null) {
            try {
                c.force(false);
            } catch (IOException | RuntimeException e) {
                // Closed by a rotation meanwhile, whose close wrote it out; any other failure shows at the next write.
            }
        }
    }

    /**
     * A past hour's file part compressed: its {@code .gz.tmp} written as far as the file is read, from past the bytes its
     * {@code .gz} already holds; and how many it has read.
     */
    private static final class Compressing {
        final Path file;
        final InputStream in;
        final FileChannel raw;
        final Gz out;
        final long held;
        long size;

        Compressing(Path file) throws IOException {
            this.file = file;
            this.held = held(gz(file), file);
            this.in = Files.newInputStream(file);
            try {
                in.skipNBytes(held);
                this.raw = FileChannel.open(tmp(file), StandardOpenOption.CREATE, StandardOpenOption.WRITE,
                        StandardOpenOption.TRUNCATE_EXISTING);
            } catch (IOException | RuntimeException e) {
                in.close();
                throw e;
            }
            this.out = new Gz(java.nio.channels.Channels.newOutputStream(raw));
        }

        static Path tmp(Path file) {
            return file.resolveSibling(file.getFileName() + ".gz.tmp");
        }
    }

    static Path gz(Path file) {
        return file.resolveSibling(file.getFileName() + ".gz");
    }

    /** A gzip stream that can be dropped unfinished, its deflater's memory given back. */
    private static final class Gz extends GZIPOutputStream {
        Gz(OutputStream out) throws IOException {
            super(out, 1 << 16);
        }

        void drop() {
            def.end();
        }
    }

    /**
     * Up to {@link #slice} bytes more of past hours' files compressed, oldest queued first ({@link #finish} for a file
     * read to its end). One that cannot be is logged and left, for the next boot to queue again. The syncing thread's.
     */
    void compressSlice() {
        synchronized (SLICING) {
            try {
                long left = slice;
                while (left > 0 && !closed) {
                    if (compressing == null) {
                        Path p = rotated.poll();
                        if (p == null) {
                            return;
                        }
                        if (!Files.exists(p)) {
                            continue;
                        }
                        compressing = new Compressing(p);
                    }
                    int n = compressing.in.read(sliceBuffer, 0, (int) Math.min(sliceBuffer.length, left));
                    if (n < 0) {
                        finish();
                    } else {
                        compressing.size += n;
                        compressing.out.write(sliceBuffer, 0, n);
                        left -= n;
                        step.accept("slice");
                    }
                }
            } catch (IOException | RuntimeException e) {
                abandon();
                if (!closed) {
                    failed(e);
                }
            }
        }
    }

    /**
     * A file read to its end as its hour's {@code .gz}, and then gone. The {@code .gz} is only ever replaced whole, by a
     * rename of a file on disk, and the source is deleted only once the rename is: a death at any point leaves either the
     * source, or the source and a {@code .gz} whose last members hold its start ({@link #held}), which the next
     * compression of it, or a reader, leaves out. An existing {@code .gz}, from an earlier run, gets the new member after
     * its own.
     */
    private void finish() throws IOException {
        Compressing c = compressing;
        c.in.close();
        c.out.finish();
        c.out.flush();
        c.raw.force(true);
        c.out.close();
        compressing = null;
        step.accept("tmp written");
        Path gz = gz(c.file);
        Path tmp = Compressing.tmp(c.file);
        if (c.held > 0 && c.size == 0) {
            Files.delete(tmp);
        } else if (Files.exists(gz)) {
            Path next = gz.resolveSibling(gz.getFileName() + ".new");
            try (FileChannel to = FileChannel.open(next, StandardOpenOption.CREATE, StandardOpenOption.WRITE,
                    StandardOpenOption.TRUNCATE_EXISTING)) {
                append(gz, to);
                step.accept("appending");
                append(tmp, to);
                to.force(true);
            }
            Files.move(next, gz, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            step.accept("moved");
            forceDirectory(gz.getParent());
            Files.delete(tmp);
        } else {
            Files.move(tmp, gz, StandardCopyOption.ATOMIC_MOVE);
            step.accept("moved");
            forceDirectory(gz.getParent());
        }
        step.accept("directory forced");
        Files.delete(c.file);
        step.accept("source deleted");
    }

    /** How many of {@code file}'s first bytes the members of {@code gz} hold ({@link #held(List, Path)}). */
    static long held(Path gz, Path file) throws IOException {
        return held(members(gz), file);
    }

    /**
     * The CRC-32 and length (RFC 1952 §2.3.1) of each whole member of {@code gz} in order, each checked against what it
     * inflates to; none with no such file. A member that is not whole ends the walk, with none before it kept: a file
     * this log writes is replaced whole, so only a legacy one has such a member.
     */
    static List<long[]> members(Path gz) throws IOException {
        List<long[]> out = new ArrayList<>();
        java.nio.MappedByteBuffer b;
        try (FileChannel ch = FileChannel.open(gz, StandardOpenOption.READ)) {
            b = ch.map(FileChannel.MapMode.READ_ONLY, 0, ch.size());
        } catch (java.nio.file.NoSuchFileException e) {
            return out;
        }
        b.order(java.nio.ByteOrder.LITTLE_ENDIAN);
        java.util.zip.Inflater inf = new java.util.zip.Inflater(true);
        java.util.zip.CRC32 crc = new java.util.zip.CRC32();
        byte[] buf = new byte[1 << 16];
        try {
            for (int at = 0; at < b.limit();) {
                int i = memberData(b, at);
                if (i < 0) {
                    out.clear();
                    break;
                }
                inf.reset();
                crc.reset();
                inf.setInput(b.slice(i, b.limit() - i));
                long size = 0;
                while (!inf.finished()) {
                    int n = inf.inflate(buf);
                    crc.update(buf, 0, n);
                    size += n;
                    if (n == 0 && (inf.needsInput() || inf.needsDictionary())) {
                        break;
                    }
                }
                int trailer = b.limit() - inf.getRemaining();
                if (!inf.finished() || trailer + 8 > b.limit() || (b.getInt(trailer) & 0xffffffffL) != crc.getValue()
                        || (b.getInt(trailer + 4) & 0xffffffffL) != (size & 0xffffffffL)) {
                    out.clear();
                    break;
                }
                out.add(new long[] {crc.getValue(), size & 0xffffffffL});
                at = trailer + 8;
            }
        } catch (java.util.zip.DataFormatException e) {
            out.clear();
        } finally {
            inf.end();
        }
        return out;
    }

    /** Where the deflate data of the gzip member at {@code at} starts, past its header (RFC 1952 §2.3), or -1. */
    private static int memberData(ByteBuffer b, int at) {
        if (at + 18 > b.limit() || (b.get(at) & 0xff) != 0x1f || (b.get(at + 1) & 0xff) != 0x8b || b.get(at + 2) != 8) {
            return -1;
        }
        int flags = b.get(at + 3) & 0xff;
        int i = at + 10;
        try {
            if ((flags & 4) != 0) {
                i += 2 + (b.getShort(i) & 0xffff);
            }
            for (int f : new int[] {8, 16}) {
                if ((flags & f) != 0) {
                    while (b.get(i) != 0) {
                        i++;
                    }
                    i++;
                }
            }
            if ((flags & 2) != 0) {
                i += 2;
            }
        } catch (IndexOutOfBoundsException e) {
            return -1;
        }
        return i < b.limit() ? i : -1;
    }

    /** The trailer of the member ending at {@code end} in {@code b}. */
    static long[] trailer(byte[] b, int end) {
        ByteBuffer t = ByteBuffer.wrap(b, end - 8, 8).order(java.nio.ByteOrder.LITTLE_ENDIAN);
        return new long[] {t.getInt() & 0xffffffffL, t.getInt() & 0xffffffffL};
    }

    /**
     * How many of {@code file}'s first bytes {@code members} (CRC-32 and length each, in order) hold: the most that the
     * last of them, taken together in order, have the CRC-32s of {@code file}'s consecutive parts from its start, else 0.
     * A death between a {@code .gz}'s rename and its source's delete leaves the source in its members, and a boot within
     * the same hour then writes on after it, perhaps more than once.
     */
    static long held(List<long[]> members, Path file) throws IOException {
        long size = Files.size(file);
        long[] sums = new long[members.size() + 1];
        for (int j = members.size() - 1; j >= 0; j--) {
            sums[j] = sums[j + 1] + members.get(j)[1];
        }
        for (int j = 0; j < members.size(); j++) {
            if (sums[j] > 0 && sums[j] <= size && covers(members.subList(j, members.size()), file)) {
                return sums[j];
            }
        }
        return 0;
    }

    /** Whether {@code file}'s consecutive parts from its start have the CRC-32s and lengths of {@code members}. */
    private static boolean covers(List<long[]> members, Path file) throws IOException {
        java.util.zip.CRC32 c = new java.util.zip.CRC32();
        byte[] buf = new byte[1 << 16];
        try (InputStream in = Files.newInputStream(file)) {
            for (long[] m : members) {
                c.reset();
                for (long left = m[1]; left > 0;) {
                    int n = in.read(buf, 0, (int) Math.min(buf.length, left));
                    if (n < 0) {
                        return false;
                    }
                    c.update(buf, 0, n);
                    left -= n;
                }
                if (c.getValue() != m[0]) {
                    return false;
                }
            }
        }
        return true;
    }

    private static void append(Path from, FileChannel to) throws IOException {
        try (FileChannel in = FileChannel.open(from, StandardOpenOption.READ)) {
            long n = in.size();
            for (long at = 0; at < n;) {
                at += in.transferTo(at, n - at, to);
            }
        }
    }

    /** A rename in {@code dir} on disk. */
    private static void forceDirectory(Path dir) throws IOException {
        try (FileChannel d = FileChannel.open(dir, StandardOpenOption.READ)) {
            d.force(true);
        }
    }

    /** The file under way left as it is, uncompressed; its {@code .gz.tmp} is written anew when it is next taken up. */
    private void abandon() {
        Compressing c = compressing;
        compressing = null;
        if (c == null) {
            return;
        }
        try {
            c.in.close();
        } catch (IOException e) {
            // Nothing more is read from it.
        }
        try {
            c.raw.close();
        } catch (IOException e) {
            // Nothing more is written to it.
        }
        c.out.drop();
    }

    /** Lines written so far. */
    public long lines() {
        return lines;
    }

    /** Bytes written so far, uncompressed. */
    public long bytes() {
        return bytes;
    }

    /** Flushes that could not be written, each of which lost its lines. */
    public long failures() {
        return failures;
    }

    /** A clean stop: its line written and synced. */
    @Override
    public void close() {
        end(true);
    }

    /** A stop that saved nobody: the file synced and closed with no line of a clean stop, as a death leaves it. */
    public void halt() {
        end(false);
    }

    private void end(boolean clean) {
        if (dir == null || closed) {
            return;
        }
        if (clean) {
            text('Z', 0, Long.toString(instance));
        }
        flush();
        if (writer != null) {
            queue.add(STOP);
            boolean interrupted = false;
            while (writer.isAlive()) {
                try {
                    writer.join();
                } catch (InterruptedException e) {
                    interrupted = true;
                }
            }
            if (interrupted) {
                Thread.currentThread().interrupt();
            }
        }
        closed = true;
        if (syncer != null) {
            syncer.interrupt();
            try {
                syncer.join(5_000);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
        dirty = true;
        syncNow();
        drop();
    }
}
