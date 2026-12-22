package fastrsc.server.net;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

/**
 * Connections with no socket and no thread of their own, for a host that is every client itself: it connects, writes a
 * client's bytes, closes the client's end and takes what the world wrote, each call handing its events to the world on
 * the caller's thread, in order. A connection's bytes are framed and counted as {@link SocketTransport}'s reader frames
 * and counts them, and what the world writes waits for the host to {@link Memory#drain} it, a connection with more than
 * {@link SocketTransport#MAX_QUEUED} bytes waiting going as a socket's does (U7). It listens on no port: {@link #port}
 * is 0.
 */
public final class MemoryTransport implements Transport {

    private final Consumer<String> log;
    private Consumer<NetEvent> sink;
    private int nextOrdinal;
    private final Map<Integer, Memory> byClientPort = new LinkedHashMap<>();

    public MemoryTransport(Consumer<String> log) {
        this.log = log;
    }

    @Override
    public synchronized void start(int port, Consumer<NetEvent> sink) {
        if (this.sink != null) {
            throw new IllegalStateException("started already");
        }
        this.sink = sink;
    }

    @Override
    public int port() {
        return 0;
    }

    @Override
    public synchronized int takeOrdinal() {
        return nextOrdinal++;
    }

    /** A client's connection from {@code clientPort} and {@code host}, accepted now: the next accept ordinal. */
    public synchronized Memory connect(int clientPort, String host) {
        if (sink == null) {
            throw new IllegalStateException("not started");
        }
        if (byClientPort.containsKey(clientPort)) {
            throw new IllegalArgumentException("a connection from port " + clientPort + " is open");
        }
        Memory c = new Memory(nextOrdinal++, clientPort, host);
        byClientPort.put(clientPort, c);
        sink.accept(new NetEvent.Accepted(c));
        return c;
    }

    @Override
    public synchronized Connection connectionFrom(int listenPort, int clientPort) {
        return byClientPort.get(clientPort);
    }

    @Override
    public synchronized Collection<? extends Connection> hostConnections() {
        return new ArrayList<>(byClientPort.values());
    }

    @Override
    public synchronized Connection awaitAccepted(int listenPort, int clientPort, long timeoutMs) {
        return byClientPort.get(clientPort);
    }

    @Override
    public synchronized void forget(int listenPort, int clientPort) {
        byClientPort.remove(clientPort);
    }

    @Override
    public void close() {
        List<Memory> open;
        synchronized (this) {
            open = new ArrayList<>(byClientPort.values());
        }
        for (Memory c : open) {
            c.end();
        }
    }

    /** One client's connection. */
    public final class Memory implements Connection {
        private final int ordinal;
        private final int clientPort;
        private final String host;
        private final FrameDecoder decoder = new FrameDecoder();
        private final ByteArrayOutputStream out = new ByteArrayOutputStream();
        private long handled;
        private long written;
        private boolean joined;
        private boolean closing;
        private boolean closed;

        private Memory(int ordinal, int clientPort, String host) {
            this.ordinal = ordinal;
            this.clientPort = clientPort;
            this.host = host;
        }

        /** The client's bytes: each whole frame to the world, then its bytes counted. Nothing once the connection has ended. */
        public void receive(byte[] bytes) {
            synchronized (MemoryTransport.this) {
                if (closed) {
                    return;
                }
                decoder.feed(bytes, bytes.length, joined, f -> {
                    sink.accept(new NetEvent.Read(this, f));
                    handled += f.wireBytes();
                });
                if (decoder.broken()) {
                    // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
                    end();
                }
            }
        }

        /** The client closes its end: the connection ends. */
        public void clientClose() {
            end();
        }

        /** What the world wrote since the last drain. */
        public byte[] drain() {
            synchronized (MemoryTransport.this) {
                byte[] b = out.toByteArray();
                out.reset();
                return b;
            }
        }

        /** The world is told once, then the connection takes nothing more. */
        void end() {
            synchronized (MemoryTransport.this) {
                if (closed) {
                    return;
                }
                sink.accept(new NetEvent.Closed(this));
                closed = true;
            }
        }

        @Override
        public int ordinal() {
            return ordinal;
        }

        @Override
        public int clientPort() {
            return clientPort;
        }

        @Override
        public String hostAddress() {
            return host;
        }

        @Override
        public long acceptedNanos() {
            return 0;
        }

        @Override
        public long bytesHandled() {
            synchronized (MemoryTransport.this) {
                return handled;
            }
        }

        @Override
        public boolean closed() {
            synchronized (MemoryTransport.this) {
                return closed;
            }
        }

        @Override
        public void write(byte[] bytes) {
            write(bytes, bytes.length, b -> {});
        }

        @Override
        public void write(byte[] buf, int length, Consumer<byte[]> sent) {
            boolean overflowed = false;
            synchronized (MemoryTransport.this) {
                if (length > 0) {
                    written += length;
                    if (!closed) {
                        out.write(buf, 0, length);
                        overflowed = out.size() > SocketTransport.MAX_QUEUED;
                    }
                }
            }
            sent.accept(buf);
            if (overflowed) {
                log.accept("closing connection " + ordinal + " of " + host + ":" + clientPort + ": " + written + " bytes written, past "
                        + SocketTransport.MAX_QUEUED + " waiting");
                end();
            }
        }

        @Override
        public long bytesWritten() {
            synchronized (MemoryTransport.this) {
                return written;
            }
        }

        @Override
        public boolean closing() {
            synchronized (MemoryTransport.this) {
                return closing || closed;
            }
        }

        @Override
        public void close() {
            closeAfterWrites();
        }

        /** What was written is the host's already: the connection ends now. */
        @Override
        public void closeAfterWrites() {
            synchronized (MemoryTransport.this) {
                closing = true;
            }
            end();
        }

        @Override
        public void joined(boolean joined) {
            synchronized (MemoryTransport.this) {
                this.joined = joined;
            }
        }

        @Override
        public void authentic(fastrsc.server.protocol.Isaac in, FrameReader.OpcodeCheck check) {
            synchronized (MemoryTransport.this) {
                decoder.authentic(in, check);
            }
        }

        @Override
        public void plain(FrameReader.Framing framing) {
            synchronized (MemoryTransport.this) {
                decoder.plain(framing);
            }
        }

        @Override
        public FrameDecoder.Client client() {
            synchronized (MemoryTransport.this) {
                return decoder.client();
            }
        }

        @Override
        public String toString() {
            return "memory connection " + ordinal + " from " + host + ":" + clientPort;
        }
    }
}
