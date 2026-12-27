package fastrsc.harness.replay;

import fastrsc.harness.wire.StreamWindow;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;

/**
 * One replayed client that writes recorded bytes and keeps what it reads until released: a plain TCP socket, or a link
 * to the world as the hosted engine's ({@link #engine}), which the target carries in memory.
 */
final class ReplayConnection implements Closeable {

    /** The bytes' way to and from the target. */
    private interface Pipe {
        void write(byte[] b) throws IOException;

        /** Up to {@code max} bytes into {@code buf}, waiting at most {@code waitMs}: 0 for none yet, -1 at the end. */
        int read(byte[] buf, int max, long waitMs) throws IOException;

        void close() throws IOException;
    }

    final int conn;
    private final Pipe pipe;
    private final int localPort;
    private final boolean memory;
    private final StreamWindow read = new StreamWindow(1 << 12);
    private final byte[] buf = new byte[1 << 16];
    private long written;
    private boolean eof;
    private boolean closed;

    private ReplayConnection(int conn, Pipe pipe, int localPort, boolean memory) {
        this.conn = conn;
        this.pipe = pipe;
        this.localPort = localPort;
        this.memory = memory;
    }

    /** A plain TCP socket to the target's game port, connected now. */
    static ReplayConnection socket(int conn, int serverPort, int connectTimeoutMs) throws IOException {
        Socket socket = new Socket();
        socket.setTcpNoDelay(true);
        socket.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), serverPort), connectTimeoutMs);
        InputStream in = socket.getInputStream();
        OutputStream out = socket.getOutputStream();
        return new ReplayConnection(conn, new Pipe() {
            public void write(byte[] b) throws IOException {
                out.write(b);
                out.flush();
            }

            public int read(byte[] into, int max, long waitMs) throws IOException {
                socket.setSoTimeout((int) Math.min(Integer.MAX_VALUE, Math.max(1, waitMs)));
                try {
                    return in.read(into, 0, max);
                } catch (SocketTimeoutException e) {
                    return 0;
                }
            }

            public void close() throws IOException {
                socket.close();
            }
        }, socket.getLocalPort(), false);
    }

    /**
     * A link to {@code target} as the hosted engine's, opened now: its ordinal is the target's. What the world writes on it
     * is there by the end of the call that wrote it, so a read waits for nothing.
     */
    static ReplayConnection engine(int conn, TargetServer target, int ordinal) {
        return memory(conn, ordinal, b -> target.engineWrite(ordinal, b), () -> target.engineRead(ordinal),
                () -> target.engineClose(ordinal));
    }

    /**
     * A launcher link to {@code target} in memory (bot-transport §6.5), opened now: its ordinal is the target's. What the
     * server writes on it is there by the end of the call that wrote it, so a read waits for nothing.
     */
    static ReplayConnection link(int conn, Target target, int ordinal) {
        return memory(conn, ordinal, b -> target.linkWrite(ordinal, b), () -> target.linkRead(ordinal),
                () -> target.linkClose(ordinal));
    }

    private static ReplayConnection memory(int conn, int ordinal, java.util.function.Consumer<byte[]> write,
            java.util.function.Supplier<byte[]> read, Runnable close) {
        return new ReplayConnection(conn, new Pipe() {
            private byte[] pending = new byte[0];
            private int at;

            public void write(byte[] b) {
                write.accept(b);
            }

            public int read(byte[] into, int max, long waitMs) {
                if (at == pending.length) {
                    byte[] got = read.get();
                    if (got == null) {
                        return -1;
                    }
                    pending = got;
                    at = 0;
                }
                int n = Math.min(max, pending.length - at);
                System.arraycopy(pending, at, into, 0, n);
                at += n;
                return n;
            }

            public void close() {
                close.run();
            }
        }, ordinal, true);
    }

    /** The client port: a socket's own, or a link in memory's ordinal, which the target knows it by. */
    int localPort() {
        return localPort;
    }

    /** Whether this is a link in memory, which the target reads as it is written and closes as it is told. */
    boolean memory() {
        return memory;
    }

    long written() {
        return written;
    }

    long readSize() {
        return read.end();
    }

    StreamWindow read() {
        return read;
    }

    void release(long offset) {
        read.release(offset);
    }

    boolean eof() {
        return eof;
    }

    boolean closed() {
        return closed;
    }

    void write(StreamWindow s, long from, long to) throws IOException {
        if (to <= from) {
            return;
        }
        pipe.write(s.copy(from, to));
        written += to - from;
    }

    /** Reads until {@code target} bytes are in; false at the deadline, the end or a close. */
    boolean readTo(long target, long deadlineNanos) throws IOException {
        while (read.end() < target) {
            if (eof || closed) {
                return false;
            }
            long left = (deadlineNanos - System.nanoTime()) / 1_000_000;
            if (left <= 0) {
                return false;
            }
            int n = pipe.read(buf, (int) Math.min(buf.length, target - read.end()), left);
            if (n < 0) {
                eof = true;
                return false;
            }
            if (n == 0) {
                if (memory) {
                    return false;
                }
                continue;
            }
            read.append(buf, 0, n);
        }
        return true;
    }

    /** Reads what comes within {@code waitMs}; the bytes read. */
    int drain(long waitMs) throws IOException {
        if (eof || closed) {
            return 0;
        }
        long deadline = System.nanoTime() + waitMs * 1_000_000;
        int got = 0;
        while (true) {
            long left = (deadline - System.nanoTime()) / 1_000_000;
            if (left <= 0) {
                return got;
            }
            int n = pipe.read(buf, buf.length, left);
            if (n < 0) {
                eof = true;
                return got;
            }
            if (n == 0) {
                if (memory) {
                    return got;
                }
                continue;
            }
            read.append(buf, 0, n);
            got += n;
        }
    }

    @Override
    public void close() throws IOException {
        if (!closed) {
            closed = true;
            pipe.close();
        }
    }
}
