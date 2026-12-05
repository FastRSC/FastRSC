package fastrsc.server.net;

import fastrsc.server.CheckResult;
import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import java.util.zip.GZIPOutputStream;

/**
 * Upstream's session recording, {@code want_pcap_logging} (PcapLogger.java, PcapLoggerService.java): every packet a
 * logged-in player sends and is sent, its opcode and payload before any cipher, with the session's metadata first, as a
 * gzipped pcap in rscminus's framing that rscminus and its replay tools read. One file a session, at upstream's path
 * under the world's log directory: {@code pcaps/<server name>/<username>/<yyyy-MM>/<yyyy-MM-dd_HH.mm.ss username>.pcap.gz}
 * (PcapLogger.java:106-121, LoginPacketHandler.java:52-61).
 *
 * <p>The bytes of a file are upstream's (PcapLogger.java:54-144). How they reach it is not: upstream keeps a session's
 * every packet in memory and writes the file at the logout (World.java:884-890), which a world of players in long
 * sessions cannot hold. Here a session's records go to its file in chunks of {@link #CHUNK} bytes as they fill, on
 * one writer thread for the JVM, the file named {@code .part} until the logout closes it. A writer that falls
 * {@link #MOST_QUEUED} bytes behind drops what comes next, logged once a session.
 */
public final class Pcap {

    /** Recorded as the client sees it: what the server sends is incoming (RSCProtocolEncoderMain.java:27). */
    private static final boolean SENT = true;
    private static final boolean RECEIVED = false;
    private static final int VIRTUAL_OPCODE_CONNECT = 10000;
    private static final int VIRTUAL_OPCODE_NOP = 10001;
    /** The session's first record, upstream's metadata (LoginPacketHandler.java:62-71). */
    public static final int VIRTUAL_OPCODE_SERVER_METADATA = 12345;
    private static final byte[] CLIENT_MAC = {0, 0, 0, (byte) 0xCC, (byte) 0xCC, (byte) 0xCC};
    private static final byte[] SERVER_MAC = {0, 0, 0, 0x55, 0x55, 0x55};
    static final int CHUNK = 64 * 1024;
    static final long MOST_QUEUED = 64L << 20;

    private static final LinkedBlockingQueue<Runnable> JOBS = new LinkedBlockingQueue<>();
    private static final AtomicLong QUEUED = new AtomicLong();
    private static volatile Thread writer;

    private Pcap() {}

    /** One session's recording: made as the player joins, closed as it leaves. The world's game thread. */
    public static final class Recorder {
        private final Path file;
        private final Path part;
        private final Consumer<String> log;
        private final ByteArrayOutputStream records = new ByteArrayOutputStream(CHUNK + 1024);
        private final DataOutputStream out;
        private boolean dropped;
        private boolean closed;
        /** The session's open file, the writer thread's alone. */
        private OutputStream stream;

        private Recorder(Path file, Consumer<String> log) {
            this.file = file;
            this.part = file.resolveSibling(file.getFileName() + ".part");
            this.log = log;
            this.out = new DataOutputStream(records);
            var _ = submit(this::open, 0);
        }

        /** A frame the server sends: its opcode and payload, before any cipher. */
        public void sent(int opcode, byte[] buf, int off, int len) {
            record(opcode, buf, off, len, SENT);
        }

        /** A packet the player's client sent, as decoded. */
        public void received(int opcode, byte[] payload) {
            record(opcode, payload, 0, payload.length, RECEIVED);
        }

        /** {@code writePCAPPacket} (PcapLogger.java:54-104) for a packet of {@code opcode} with {@code len} bytes of payload. */
        private void record(int opcode, byte[] buf, int off, int len, boolean incoming) {
            if (closed || opcode == VIRTUAL_OPCODE_NOP) {
                return;
            }
            try {
                int size = 1 + len;
                int lengthSize = size >= 160 ? 2 : 1;
                int wireOpcode = opcode;
                if (opcode == VIRTUAL_OPCODE_CONNECT) {
                    if (!incoming) {
                        wireOpcode = 0;
                    } else {
                        wireOpcode = buf[off];
                        size = 1;
                        lengthSize = 0;
                    }
                }
                long ms = System.currentTimeMillis();
                DataOutputStream d = out;
                d.writeInt((int) (ms / 1000));
                d.writeInt((int) ((ms * 1000) % 1_000_000));
                d.writeInt(size + lengthSize + 19);
                d.writeInt(size + lengthSize + 19);
                d.write(incoming ? CLIENT_MAC : SERVER_MAC);
                d.write(incoming ? SERVER_MAC : CLIENT_MAC);
                d.writeShort(0);
                d.writeByte(!incoming ? 1 : 0);
                d.writeInt(opcode);
                if (lengthSize > 0) {
                    if (size >= 160) {
                        d.writeByte(size / 256 + 160);
                        d.writeByte(size & 0xFF);
                    } else {
                        d.writeByte(size);
                    }
                }
                d.writeByte(wireOpcode);
                if (size > 1) {
                    d.write(buf, off, len);
                }
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
            if (records.size() >= CHUNK) {
                flush();
            }
        }

        private void flush() {
            byte[] chunk = records.toByteArray();
            records.reset();
            if (!submit(() -> write(chunk), chunk.length) && !dropped) {
                dropped = true;
                log.accept("pcap: the recording writer is " + QUEUED.get() / (1 << 20) + " MB behind; " + file.getFileName()
                        + " is missing what comes next");
            }
        }

        /** The logout: what is left written, the file closed under its own name (World.java:884-890). */
        public void close() {
            if (closed) {
                return;
            }
            flush();
            closed = true;
            var _ = submit(this::finish, 0);
        }

        private void open() {
            try {
                Files.createDirectories(file.getParent());
                stream = new BufferedOutputStream(new GZIPOutputStream(Files.newOutputStream(part), 8192));
                DataOutputStream d = new DataOutputStream(stream);
                d.writeInt(0xa1b2c3d4);
                d.writeShort(2);
                d.writeShort(4);
                d.writeInt(0);
                d.writeInt(0);
                d.writeInt(65535);
                d.writeInt(1);
            } catch (IOException e) {
                stream = null;
                log.accept("pcap: could not open " + part + ": " + e);
            }
        }

        private void write(byte[] chunk) {
            if (stream == null) {
                return;
            }
            try {
                stream.write(chunk);
            } catch (IOException e) {
                log.accept("pcap: could not write " + part + ": " + e);
                closeQuietly();
            }
        }

        private void finish() {
            if (stream == null) {
                return;
            }
            try {
                stream.close();
                Files.move(part, file, StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException e) {
                log.accept("pcap: could not finish " + file + ": " + e);
            }
            stream = null;
        }

        private void closeQuietly() {
            try {
                stream.close();
            } catch (IOException ignored) {
                // already failing; the .part file stays as far as it got
            }
            stream = null;
        }

        /** The file the session's recording ends in. */
        public Path file() {
            return file;
        }
    }

    /**
     * A session's recording from the player's login (LoginPacketHandler.java:52-71): its file named from the clock, the
     * metadata first.
     *
     * @param logDir the world's log directory, upstream's working directory's {@code logs}
     */
    public static Recorder start(Path logDir, String serverName, String username, int loginResponse, int clientVersion,
            boolean customClient, int worldNumber, String ip, Consumer<String> log) {
        long startTime = System.currentTimeMillis();
        Date now = new Date(startTime);
        String name = new SimpleDateFormat("yyyy-MM-dd_HH.mm.ss ").format(now) + username;
        Path file = logDir.resolve("pcaps").resolve(serverName).resolve(username).resolve(new SimpleDateFormat("yyyy-MM").format(now))
                .resolve(name + ".pcap.gz");
        Recorder r = new Recorder(file, log);
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        try {
            d.writeInt(loginResponse);
            d.writeInt(clientVersion);
            d.writeInt(customClient ? 0 : 1);
            d.writeLong(startTime);
            d.writeInt(worldNumber);
            for (String s : new String[] {serverName, username, ip}) {
                d.writeByte(0);
                d.write(s.getBytes(Charset.defaultCharset()));
                d.writeByte(0);
            }
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
        byte[] meta = b.toByteArray();
        r.record(VIRTUAL_OPCODE_SERVER_METADATA, meta, 0, meta.length, SENT);
        return r;
    }

    /** Queues {@code job}, false when the writer is too far behind to take its {@code bytes}; one of no bytes always. */
    @CheckResult
    private static boolean submit(Runnable job, int bytes) {
        if (bytes > 0 && QUEUED.get() + bytes > MOST_QUEUED) {
            return false;
        }
        QUEUED.addAndGet(bytes);
        JOBS.add(() -> {
            try {
                job.run();
            } finally {
                QUEUED.addAndGet(-bytes);
            }
        });
        startWriter();
        return true;
    }

    private static synchronized void startWriter() {
        if (writer != null) {
            return;
        }
        writer = Thread.ofPlatform().name("pcap writer").daemon().start(() -> {
            while (true) {
                try {
                    JOBS.take().run();
                } catch (InterruptedException e) {
                    return;
                } catch (RuntimeException e) {
                    System.err.println("pcap writer: " + e);
                }
            }
        });
    }

    /** Waits until every job queued so far has run: a world's stop, so its last files are closed before the JVM exits. */
    public static void drain(long timeoutMs) {
        java.util.concurrent.CountDownLatch done = new java.util.concurrent.CountDownLatch(1);
        var _ = submit(done::countDown, 0);
        try {
            done.await(timeoutMs, java.util.concurrent.TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
