// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.SocketTimeoutException;
import java.util.ArrayDeque;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.ReentrantLock;

/**
 * One character on a link, from its OPENED OK on: the family's stream after the login answer, both ways. Its input
 * reads what the server sent, blocking, and ends (-1) when the channel ends. Its output is held until {@code flush},
 * which hands it to the link; the link sends it with the other channels' when the server's next batch arrives or a few
 * ms later. Thread-safe.
 */
public final class Channel {

    /** Why a channel ended. */
    public enum End {
        /** The server closed it: a logout, a kick, a refused packet. */
        CLOSED_BY_SERVER,
        /** The server answered this side's {@link #close}. */
        CLOSED,
        /** The server closed it under the link's rules. */
        LINK_RULES,
        /** Another open of the account took it over; it must not be opened again on its own. */
        TAKEN_OVER,
        /** The link was lost: the player is held on the server for the hold time, and an open reattaches to it. */
        LINK_LOST
    }

    private final BotLink link;
    private final int id;
    private final String username;
    private final int code;
    private final ReentrantLock lock = new ReentrantLock();
    private final Condition readable = lock.newCondition();
    private final ArrayDeque<byte[]> chunks = new ArrayDeque<>();
    private int chunkAt;
    private boolean eof;
    private volatile int readTimeoutMs;

    /** Set by {@link #close}: written bytes are refused from then on, as a closed socket's are. */
    private boolean closing;

    private final ByteArrayOutputStream pending = new ByteArrayOutputStream(256);
    private final CompletableFuture<End> ended = new CompletableFuture<>();
    private final InputStream in = new In();
    private final OutputStream out = new Out();

    Channel(BotLink link, int id, String username, int code) {
        this.link = link;
        this.id = id;
        this.username = username;
        this.code = code;
    }

    public int id() {
        return id;
    }

    public String username() {
        return username;
    }

    /** The login code OPENED carried: what a socket's login answer byte would have been. */
    public int code() {
        return code;
    }

    public BotLink link() {
        return link;
    }

    public InputStream in() {
        return in;
    }

    public OutputStream out() {
        return out;
    }

    /** How long a read waits before it throws {@link SocketTimeoutException}; 0 for ever. */
    public void readTimeout(int ms) {
        this.readTimeoutMs = ms;
    }

    /** Completes once, with why the channel ended. */
    public CompletableFuture<End> ended() {
        return ended;
    }

    public boolean isEnded() {
        return ended.isDone();
    }

    /**
     * Sends CLOSE after what was written: the server treats it as a lost connection and holds the player for the hold
     * time. To leave at once, send the game's logout packet first.
     */
    public void close() {
        synchronized (pending) {
            if (closing) {
                return;
            }
            closing = true;
        }
        link.closeChannel(this);
    }

    void received(byte[] data) {
        lock.lock();
        try {
            if (!eof && data.length > 0) {
                chunks.add(data);
                readable.signalAll();
            }
        } finally {
            lock.unlock();
        }
    }

    void end(End why) {
        lock.lock();
        try {
            eof = true;
            readable.signalAll();
        } finally {
            lock.unlock();
        }
        ended.complete(why);
    }

    /** The bytes written since the last take, cleared; empty when none. */
    byte[] takePending() {
        synchronized (pending) {
            if (pending.size() == 0) {
                return new byte[0];
            }
            byte[] b = pending.toByteArray();
            pending.reset();
            return b;
        }
    }

    private final class In extends InputStream {
        @Override
        public int read() throws IOException {
            byte[] one = new byte[1];
            int n = read(one, 0, 1);
            return n < 0 ? -1 : one[0] & 0xFF;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            if (len == 0) {
                return 0;
            }
            lock.lock();
            try {
                int timeout = readTimeoutMs;
                long deadline = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(timeout);
                while (chunks.isEmpty()) {
                    if (eof) {
                        return -1;
                    }
                    if (timeout <= 0) {
                        readable.await();
                    } else {
                        long left = deadline - System.nanoTime();
                        if (left <= 0) {
                            throw new SocketTimeoutException("no bytes on channel " + id + " in " + timeout + " ms");
                        }
                        readable.awaitNanos(left);
                    }
                }
                byte[] head = chunks.peek();
                int n = Math.min(len, head.length - chunkAt);
                System.arraycopy(head, chunkAt, b, off, n);
                chunkAt += n;
                if (chunkAt == head.length) {
                    chunks.poll();
                    chunkAt = 0;
                }
                return n;
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new java.io.InterruptedIOException("interrupted");
            } finally {
                lock.unlock();
            }
        }

        @Override
        public int available() {
            lock.lock();
            try {
                int n = 0;
                for (byte[] c : chunks) {
                    n += c.length;
                }
                return n - chunkAt;
            } finally {
                lock.unlock();
            }
        }
    }

    private final class Out extends OutputStream {
        @Override
        public void write(int b) throws IOException {
            write(new byte[] {(byte) b}, 0, 1);
        }

        @Override
        public void write(byte[] b, int off, int len) throws IOException {
            synchronized (pending) {
                refuseIfClosed();
                pending.write(b, off, len);
            }
        }

        @Override
        public void flush() throws IOException {
            synchronized (pending) {
                refuseIfClosed();
            }
            link.dirty(Channel.this);
        }

        /** Bytes after CLOSE would reach the server on an id it has let go, which it answers by ending the link. */
        private void refuseIfClosed() throws IOException {
            if (ended.isDone()) {
                throw new IOException("channel " + id + " (" + username + ") ended: " + ended.getNow(null));
            }
            if (closing) {
                throw new IOException("channel " + id + " (" + username + ") closed");
            }
        }

        @Override
        public void close() {
            Channel.this.close();
        }
    }
}
