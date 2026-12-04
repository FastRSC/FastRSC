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
import org.jetbrains.annotations.Nullable;

/**
 * One character on a link, from its OPENED OK on: the family's stream after the login answer, both ways. A stream
 * channel's input reads what the server sent, blocking, and ends (-1) when the channel ends; a raw channel hands it to
 * its {@link Receiver} instead, and has no input. What is written ({@link #out} then {@code flush}, or {@link #send}) is
 * held until the server's next batch arrives or a few ms later, then sent with the other channels'. Thread-safe.
 */
public final class Channel {

    /**
     * Where a raw channel's bytes go, on the link's reader thread, in order, as they arrive: pieces of the family's
     * stream, cut anywhere. It must not block: every channel of the link waits for it. The array is the receiver's.
     */
    @FunctionalInterface
    public interface Receiver {
        void data(byte[] b, int off, int n);
    }

    /** Why a channel ended. */
    public enum End {
        /** The server closed it: a logout, a kick, a refused packet. */
        CLOSED_BY_SERVER,
        /** This side closed it: the server answered its {@link #close}, or its link was closed. */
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
    private final @Nullable Receiver receiver;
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

    Channel(BotLink link, int id, String username, int code, @Nullable Receiver receiver) {
        this.link = link;
        this.id = id;
        this.username = username;
        this.code = code;
        this.receiver = receiver;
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

    /** @throws IllegalStateException on a raw channel, whose bytes go to its receiver */
    public InputStream in() {
        if (receiver != null) {
            throw new IllegalStateException("channel " + id + " is raw: its bytes go to its receiver");
        }
        return in;
    }

    /** Whether the server's bytes go to a {@link Receiver} rather than {@link #in}. */
    public boolean raw() {
        return receiver != null;
    }

    /**
     * Writes {@code n} bytes of {@code b} and flushes them, as {@code out().write} then {@code flush}.
     *
     * @throws IOException once the channel has ended or {@link #close} was called
     */
    public void send(byte[] b, int off, int n) throws IOException {
        synchronized (pending) {
            refuseIfClosed();
            pending.write(b, off, n);
        }
        link.dirty(this);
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
        if (markClosing()) {
            link.closeChannel(this);
        }
    }

    /** Marks the channel closing; false when it already was, its CLOSE sent. */
    boolean markClosing() {
        synchronized (pending) {
            if (closing) {
                return false;
            }
            closing = true;
            return true;
        }
    }

    void received(byte[] data) {
        Receiver r = receiver;
        if (r != null) {
            if (!ended.isDone() && data.length > 0) {
                r.data(data, 0, data.length);
            }
            return;
        }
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

    /** Bytes after CLOSE would reach the server on an id it has let go, which it answers by ending the link. */
    private void refuseIfClosed() throws IOException {
        if (ended.isDone()) {
            throw new IOException("channel " + id + " (" + username + ") ended: " + ended.getNow(null));
        }
        if (closing) {
            throw new IOException("channel " + id + " (" + username + ") closed");
        }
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

        @Override
        public void close() {
            Channel.this.close();
        }
    }
}
