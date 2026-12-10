package fastrsc.server.net;

import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.channels.SelectionKey;
import java.nio.channels.Selector;
import java.nio.channels.SocketChannel;
import java.util.Arrays;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.Semaphore;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;

/**
 * A map link's WebSocket after its upgrade (docs/2026-11-24-world-map.md §7.1), on its socket's channel, non-blocking,
 * written by one of the transport's shards ({@link SocketTransport.Shard}) as the game port's connections are. What is
 * sent waits in its queue as whole WebSocket frames ({@link WebSocketWire#binary}), each array never changed once sent,
 * so that one frame of an audience is one array for all its links; the shard writes as many as wait in one gathering
 * write, as far as the kernel takes them, and one it holds back stays at the head until the kernel has all of it, the
 * shard writing the other links meanwhile. Nothing here blocks the sender.
 *
 * <p>Its reader is the link's own thread: it reads the channel until it is dry, then waits for its shard to see it
 * readable. The WebSocket's frames are read, and its pings and Close answered, as {@link WebSocketWire} reads any link's;
 * its answers go in the queue.
 */
public final class ChannelLink implements Wire.Link, SocketTransport.Member {

    /** The most a shard takes off the queue for one write. */
    static final int BATCH_FRAMES = 64;

    static final int BATCH_BYTES = 256 * 1024;
    /** In the queue: everything before it written, the channel closes. */
    private static final byte[] CLOSE = new byte[0];

    private final SocketChannel channel;
    private final SocketTransport.Shard shard;
    private final WebSocketWire.WebSocketLink ws;
    private final ConcurrentLinkedQueue<byte[]> out = new ConcurrentLinkedQueue<>();
    /** Bytes sent and not yet taken off the queue by the shard. */
    private final AtomicLong queued = new AtomicLong();
    private final AtomicBoolean listed = new AtomicBoolean();
    /** It waits in its shard's timed list ({@link #sendWithin}). */
    private final AtomicBoolean timed = new AtomicBoolean();
    private final AtomicBoolean ended = new AtomicBoolean();
    private volatile boolean aborted;
    /** The reader waits for the channel to be readable. */
    private volatile boolean wantRead;

    private final Semaphore readable = new Semaphore(0);
    private volatile Runnable drained = () -> {};
    // The shard's own: its key, and the frames of the write under way, from at to count.
    private SelectionKey key;
    private final ByteBuffer[] batch = new ByteBuffer[BATCH_FRAMES];
    private int at;
    private int count;
    private boolean closing;

    private ChannelLink(Socket socket, SocketChannel channel, SocketTransport.Shard shard, Wire.Handshake said,
            String subprotocol) {
        this.channel = channel;
        this.shard = shard;
        InputStream in = new BufferedInputStream(new InputStream() {
            @Override
            public int read() throws IOException {
                byte[] one = new byte[1];
                return read(one, 0, 1) < 0 ? -1 : one[0] & 0xFF;
            }

            @Override
            public int read(byte[] b, int off, int len) throws IOException {
                return readChannel(b, off, len);
            }
        }, 8 * 1024);
        OutputStream o = new OutputStream() {
            @Override
            public void write(int b) {
                send(new byte[] {(byte) b});
            }

            @Override
            public void write(byte[] b, int off, int len) {
                send(Arrays.copyOfRange(b, off, off + len));
            }
        };
        this.ws = WebSocketWire.uncompressed(socket, in, o, said, subprotocol);
    }

    /**
     * {@code socket}'s link, upgraded with {@code subprotocol}: its channel made non-blocking and given to a shard. Throws
     * for a socket with no channel, or once the shards have stopped.
     */
    static ChannelLink open(Socket socket, Wire.Handshake said, String subprotocol) throws IOException {
        SocketChannel ch = socket.getChannel();
        if (ch == null) {
            throw new IOException("a map link needs a socket channel");
        }
        ch.configureBlocking(false);
        ChannelLink l = new ChannelLink(socket, ch, SocketTransport.Shard.next(), said, subprotocol);
        if (!l.shard.join(l)) {
            l.end();
            throw new IOException("the transport has closed");
        }
        return l;
    }

    // ---- the link's side: any thread ----

    /**
     * Queues {@code frame}, a whole WebSocket frame, to be written after what came before it; false once the link has
     * ended. The array is the link's to write from now on and must not change.
     */
    public boolean send(byte[] frame) {
        if (aborted) {
            return false;
        }
        queued.addAndGet(frame.length);
        out.add(frame);
        shard.see(this);
        return true;
    }

    /**
     * Queues {@code frame} as {@link #send} does, written with what is sent next or within {@code nanos}, whichever is
     * first: frames that come a little before the link's next, so that both go in one write.
     */
    public boolean sendWithin(byte[] frame, long nanos) {
        if (aborted) {
            return false;
        }
        queued.addAndGet(frame.length);
        out.add(frame);
        if (timed.compareAndSet(false, true)) {
            shard.later(this, System.nanoTime() + nanos);
        }
        return true;
    }

    /** Bytes sent and not yet taken by the shard: the write under way left out. */
    public long queued() {
        return queued.get();
    }

    /** What waits is dropped, the write under way kept whole; a close asked for stays asked for. */
    public void drop() {
        boolean close = false;
        for (byte[] f; (f = out.poll()) != null; ) {
            queued.addAndGet(-f.length);
            close |= f == CLOSE;
        }
        if (close) {
            out.add(CLOSE);
        }
        shard.see(this);
    }

    /** {@code r} is run on the shard each time it has written everything sent, the queue empty. */
    public void onDrained(Runnable r) {
        drained = r;
    }

    /** Closes the channel once everything sent before has been written. */
    public void closeAfterWrites() {
        out.add(CLOSE);
        shard.see(this);
    }

    /** Closes the channel now; the reader's next read fails. */
    public void abort() {
        aborted = true;
        try {
            channel.close();
        } catch (IOException e) {
            // already closed
        }
        readable.release();
        shard.see(this);
    }

    // ---- the reader ----

    /** Stream bytes into {@code b}, the WebSocket's binary payloads; -1 at the end. */
    public int read(byte[] b, int off, int len) throws IOException {
        return ws.read(b, off, len);
    }

    @Override
    public int read(byte[] buf) throws IOException {
        return ws.read(buf, 0, buf.length);
    }

    private int readChannel(byte[] b, int off, int len) throws IOException {
        ByteBuffer into = ByteBuffer.wrap(b, off, len);
        while (true) {
            int n = channel.read(into);
            if (n != 0) {
                return n;
            }
            wantRead = true;
            shard.see(this);
            try {
                readable.acquire();
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted");
            }
            if (aborted) {
                throw new IOException("the link has ended");
            }
        }
    }

    @Override
    public Wire.Handshake handshake() {
        return ws.handshake();
    }

    @Override
    public String subprotocol() {
        return ws.subprotocol();
    }

    /** Held until {@link #flush}, then sent as one frame: a link's own message, as any WebSocket link's. */
    @Override
    public void write(byte[] b, int length) {
        ws.write(b, length);
    }

    @Override
    public void flush() throws IOException {
        ws.flush();
    }

    @Override
    public boolean close(int status) {
        return ws.close(status);
    }

    // ---- the shard's ----

    @Override
    public AtomicBoolean listed() {
        return listed;
    }

    @Override
    public void register(Selector selector) {
        try {
            key = channel.register(selector, 0, this);
        } catch (IOException | RuntimeException e) {
            end();
            return;
        }
        serve();
    }

    @Override
    public void serve() {
        if (aborted) {
            end();
            return;
        }
        // What waits for its time is written now; one sent from here asks again.
        timed.set(false);
        try {
            while (true) {
                if (at == count) {
                    if (closing) {
                        end();
                        return;
                    }
                    take();
                    if (at == count) {
                        interest(false);
                        if (closing) {
                            end();
                        } else {
                            drained.run();
                        }
                        return;
                    }
                }
                channel.write(batch, at, count - at);
                while (at < count && !batch[at].hasRemaining()) {
                    batch[at++] = null;
                }
                if (at < count) {
                    interest(true);
                    return;
                }
            }
        } catch (IOException | RuntimeException e) {
            end();
        }
    }

    /** The next write's frames off the queue, up to a close. */
    private void take() {
        at = 0;
        count = 0;
        long bytes = 0;
        for (byte[] f; count < BATCH_FRAMES && bytes < BATCH_BYTES && (f = out.poll()) != null; ) {
            queued.addAndGet(-f.length);
            if (f == CLOSE) {
                closing = true;
                return;
            }
            batch[count++] = ByteBuffer.wrap(f);
            bytes += f.length;
        }
    }

    private void interest(boolean write) {
        int ops = (wantRead ? SelectionKey.OP_READ : 0) | (write ? SelectionKey.OP_WRITE : 0);
        if (key != null && key.isValid() && key.interestOps() != ops) {
            key.interestOps(ops);
        }
    }

    @Override
    public void read(ByteBuffer b) {
        wantRead = false;
        interest(at < count);
        readable.release();
    }

    @Override
    public void end() {
        if (!ended.compareAndSet(false, true)) {
            return;
        }
        aborted = true;
        if (key != null) {
            key.cancel();
        }
        try {
            channel.close();
        } catch (IOException e) {
            // already closed
        }
        Arrays.fill(batch, null);
        at = count = 0;
        out.clear();
        readable.release();
    }
}
