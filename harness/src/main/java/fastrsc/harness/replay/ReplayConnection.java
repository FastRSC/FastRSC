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

/** One replayed client: a plain TCP socket that writes recorded bytes and keeps what it reads until released. */
final class ReplayConnection implements Closeable {

    final int conn;
    private final Socket socket;
    private final InputStream in;
    private final OutputStream out;
    private final StreamWindow read = new StreamWindow(1 << 12);
    private final byte[] buf = new byte[1 << 16];
    private long written;
    private boolean eof;
    private boolean closed;

    ReplayConnection(int conn, int serverPort, int connectTimeoutMs) throws IOException {
        this.conn = conn;
        this.socket = new Socket();
        socket.setTcpNoDelay(true);
        socket.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), serverPort), connectTimeoutMs);
        this.in = socket.getInputStream();
        this.out = socket.getOutputStream();
    }

    int localPort() {
        return socket.getLocalPort();
    }

    long written() {
        return written;
    }

    long readSize() {
        return read.end();
    }

    /** What was read, from the first byte not yet released. */
    StreamWindow read() {
        return read;
    }

    /** Lets go of the bytes read before {@code offset}. */
    void release(long offset) {
        read.release(offset);
    }

    boolean eof() {
        return eof;
    }

    boolean closed() {
        return closed;
    }

    /** Writes bytes {@code [from, to)} of {@code s}. */
    void write(StreamWindow s, long from, long to) throws IOException {
        if (to <= from) {
            return;
        }
        out.write(s.copy(from, to));
        out.flush();
        written += to - from;
    }

    /** Reads until {@code target} bytes in all, never past it; false on EOF or at the deadline. */
    boolean readTo(long target, long deadlineNanos) throws IOException {
        while (read.end() < target) {
            if (eof || closed) {
                return false;
            }
            long left = (deadlineNanos - System.nanoTime()) / 1_000_000;
            if (left <= 0) {
                return false;
            }
            socket.setSoTimeout((int) Math.min(Integer.MAX_VALUE, Math.max(1, left)));
            int n;
            try {
                n = in.read(buf, 0, (int) Math.min(buf.length, target - read.end()));
            } catch (SocketTimeoutException e) {
                return false;
            }
            if (n < 0) {
                eof = true;
                return false;
            }
            read.append(buf, 0, n);
        }
        return true;
    }

    /**
     * Reads whatever arrives within {@code waitMs}, and notes EOF. Returns how many bytes came: anything
     * past what the recording holds is a divergence.
     */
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
            socket.setSoTimeout((int) Math.max(1, left));
            int n;
            try {
                n = in.read(buf);
            } catch (SocketTimeoutException e) {
                return got;
            }
            if (n < 0) {
                eof = true;
                return got;
            }
            read.append(buf, 0, n);
            got += n;
        }
    }

    @Override
    public void close() throws IOException {
        if (!closed) {
            closed = true;
            socket.close();
        }
    }
}
