package fastrsc.embeddedpg;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.ThreadLocalRandom;

/**
 * A TCP port that no other JVM on this machine is given here while it is held: for a server that binds it later, an
 * embedded Postgres ({@link PostgresPort}) or a test's world.
 *
 * <p>A port found by binding port 0 and letting go of it is the kernel's again at once: until the server binds it,
 * another JVM's bind to port 0 or an outgoing connection can be given it, and the server's bind fails. Here the ports
 * come from below Linux's ephemeral range (32768 and up by default), where no port the kernel hands out for
 * {@code bind(0)} or an outgoing connection lands, and each is held by a lock on a file of its own in a directory every
 * JVM here shares, which the system lets go of when the JVM ends, however it ends. A port something else listens on is
 * passed over.
 */
public final class HeldPort implements AutoCloseable {

    private static final int FIRST = 20000;
    private static final int COUNT = 12000;

    /** This JVM's ports: a second channel on a lock file this JVM holds would let go of its lock when closed. */
    private static final Set<Integer> HELD = ConcurrentHashMap.newKeySet();
    /** The ports {@link #forTheJvm} gave, held until the JVM ends. */
    private static final List<HeldPort> KEPT = new CopyOnWriteArrayList<>();

    private final int port;
    private final FileChannel channel;
    private final FileLock lock;

    private HeldPort(int port, FileChannel channel, FileLock lock) {
        this.port = port;
        this.channel = channel;
        this.lock = lock;
    }

    /**
     * A port held until {@link #close}, or until the JVM ends while it is still reachable: a lock's file the collector
     * takes lets go of it. The search starts from a random port, so that JVMs starting together do not queue.
     */
    public static HeldPort take() {
        Path dir = Path.of(System.getProperty("java.io.tmpdir"), "fastrsc-ports");
        try {
            Files.createDirectories(dir);
            int start = ThreadLocalRandom.current().nextInt(COUNT);
            for (int i = 0; i < COUNT; i++) {
                int port = FIRST + (start + i) % COUNT;
                if (!HELD.add(port)) {
                    continue;
                }
                HeldPort held = hold(dir, port);
                if (held != null) {
                    return held;
                }
                HELD.remove(port);
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        throw new IllegalStateException("no port free in " + FIRST + " to " + (FIRST + COUNT - 1));
    }

    /** A port held until the JVM ends: a test's server's, for a test that lets go of none. */
    public static int forTheJvm() {
        HeldPort p = take();
        KEPT.add(p);
        return p.port;
    }

    private static HeldPort hold(Path dir, int port) throws IOException {
        FileChannel channel = FileChannel.open(dir.resolve(port + ".lock"), StandardOpenOption.CREATE, StandardOpenOption.WRITE);
        FileLock lock;
        try {
            lock = channel.tryLock();
        } catch (IOException | RuntimeException e) {
            channel.close();
            throw e;
        }
        if (lock == null) {
            channel.close();
            return null;
        }
        if (!free(port)) {
            lock.release();
            channel.close();
            return null;
        }
        return new HeldPort(port, channel, lock);
    }

    /** Whether nothing listens on the port, on any address: a server may bind it on one address alone, as here reused. */
    private static boolean free(int port) {
        try (ServerSocket s = new ServerSocket()) {
            s.setReuseAddress(true);
            s.bind(new InetSocketAddress(port));
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    public int number() {
        return port;
    }

    /** Lets go of the port, for another server to take once this one's has stopped. */
    @Override
    public void close() {
        try {
            lock.release();
            channel.close();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        } finally {
            HELD.remove(port);
        }
    }
}
