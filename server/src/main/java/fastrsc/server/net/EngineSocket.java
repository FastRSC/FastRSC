package fastrsc.server.net;

import java.io.IOException;
import java.net.StandardProtocolFamily;
import java.net.UnixDomainSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.function.Consumer;

/**
 * The hosted engine's links on a Unix domain socket ({@code hosted_engine_socket}, docs/hosted-engine.md §1), the trusted
 * acceptor: each link speaks the launcher link's wire with the trusted extension ({@link HostedWire}), a link a
 * connection, taken only from a process of the JVM's own user ({@code SO_PEERCRED}). Each link has a reader thread that
 * feeds it and a writer thread that drains what it is sent, so the game thread never waits on the engine; a link with more
 * than {@link #MAX_QUEUED} bytes waiting is closed. A deliberate deviation (design §2, D-hosted-engine).
 */
public final class EngineSocket implements AutoCloseable {

    /** The most bytes a link may have waiting to be written. */
    static final long MAX_QUEUED = 256L << 20;

    private final EngineLinks hub;
    private final ServerSocketChannel server;
    private final Path path;
    private final Consumer<String> log;
    /** The user whose processes alone it takes links from. */
    private final String owner;
    private volatile boolean closed;

    private EngineSocket(EngineLinks hub, ServerSocketChannel server, Path path, Consumer<String> log, String owner) {
        this.hub = hub;
        this.server = server;
        this.path = path;
        this.log = log;
        this.owner = owner;
    }

    /** Listens at {@code path}, a socket a stopped JVM left there taken over, for the JVM's own user's processes. */
    public static EngineSocket listen(EngineLinks hub, Path path, Consumer<String> log) throws IOException {
        return listen(hub, path, log, System.getProperty("user.name"));
    }

    /** Listens at {@code path} for {@code owner}'s processes alone. */
    static EngineSocket listen(EngineLinks hub, Path path, Consumer<String> log, String owner) throws IOException {
        if (Files.exists(path) && !Files.isDirectory(path)) {
            boolean live;
            try (SocketChannel probe = SocketChannel.open(StandardProtocolFamily.UNIX)) {
                live = probe.connect(UnixDomainSocketAddress.of(path));
            } catch (IOException e) {
                live = false;
            }
            if (live) {
                throw new IOException("something listens at " + path + " already");
            }
            Files.delete(path);
        }
        ServerSocketChannel server = ServerSocketChannel.open(StandardProtocolFamily.UNIX);
        server.bind(UnixDomainSocketAddress.of(path));
        EngineSocket s = new EngineSocket(hub, server, path, log, owner);
        Thread.ofPlatform().daemon().name("hosted engine accept").start(s::accept);
        return s;
    }

    private void accept() {
        String me = owner;
        while (!closed) {
            SocketChannel ch;
            try {
                ch = server.accept();
            } catch (IOException e) {
                if (!closed) {
                    log.accept("the hosted engine's socket failed: " + e);
                }
                return;
            }
            try {
                String peer = ch.getOption(jdk.net.ExtendedSocketOptions.SO_PEERCRED).user().getName();
                if (!peer.equals(me)) {
                    log.accept("a hosted engine link from user " + peer + ", not " + me + ": refused");
                    ch.close();
                    continue;
                }
            } catch (IOException | RuntimeException e) {
                log.accept("a hosted engine link whose peer could not be read: refused (" + e + ")");
                closeQuietly(ch);
                continue;
            }
            Writer w = new Writer(ch);
            EngineLink link = hub.open(HostedWire.Trusted.grant(), w, -1, -1);
            w.link = link;
            log.accept(link + " opened");
            Thread.ofPlatform().daemon().name(link + " writer").start(w::run);
            Thread.ofPlatform().daemon().name(link + " reader").start(() -> read(ch, link));
        }
    }

    private void read(SocketChannel ch, EngineLink link) {
        ByteBuffer buf = ByteBuffer.allocate(1 << 16);
        try {
            while (true) {
                buf.clear();
                int n = ch.read(buf);
                if (n < 0) {
                    break;
                }
                link.feed(buf.array(), 0, n);
            }
        } catch (IOException e) {
            if (!link.closing()) {
                log.accept(link + " failed: " + e);
            }
        }
        log.accept(link + " closed");
        link.lost();
        closeQuietly(ch);
    }

    /** A link's bytes, written in order on a thread of their own. */
    private final class Writer implements EngineLink.Peer {
        private static final byte[] END = new byte[0];
        private final SocketChannel ch;
        private final LinkedBlockingQueue<byte[]> queue = new LinkedBlockingQueue<>();
        private final java.util.concurrent.atomic.AtomicLong queued = new java.util.concurrent.atomic.AtomicLong();
        volatile EngineLink link;

        Writer(SocketChannel ch) {
            this.ch = ch;
        }

        @Override
        public void write(byte[] bytes) {
            if (queued.addAndGet(bytes.length) > MAX_QUEUED) {
                log.accept(link + " has more than " + MAX_QUEUED + " B waiting: closing it");
                queue.add(END);
                closeQuietly(ch);
                return;
            }
            queue.add(bytes);
        }

        @Override
        public void close() {
            queue.add(END);
        }

        void run() {
            try {
                while (true) {
                    byte[] b = queue.take();
                    if (b == END) {
                        break;
                    }
                    ByteBuffer bb = ByteBuffer.wrap(b);
                    while (bb.hasRemaining()) {
                        ch.write(bb);
                    }
                    queued.addAndGet(-b.length);
                }
            } catch (IOException | InterruptedException e) {
                // the reader sees the channel go
            }
            closeQuietly(ch);
        }
    }

    private static void closeQuietly(SocketChannel ch) {
        try {
            ch.close();
        } catch (IOException ignored) {
            // closing anyway
        }
    }

    @Override
    public void close() throws IOException {
        closed = true;
        server.close();
        Files.deleteIfExists(path);
    }
}
