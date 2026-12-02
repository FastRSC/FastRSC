package fastrsc.server.net;

import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.atomic.AtomicLong;

/**
 * One channel of a bot transport link (docs/bot-transport.md §2): a {@link Connection} of its own to the world, with its
 * own ordinal, frame decoder, session and player, which never sees the link. The custom client's stream runs inside it,
 * as on a socket after the login's answer: the login itself is the transport's OPEN, handed to the world as the custom
 * login packet its plain mode sends, and the answer byte the world writes back is turned into OPENED.
 *
 * <p>The channel outlives its link: a lost link leaves a joined channel's player in the world for the hold, writes to it
 * dropped, and an OPEN of the same account with the same token on any link of the world reattaches the channel there
 * (§3.10). A deliberate deviation (design §2, D-bot-reattach).
 */
final class BotChannel implements Connection {

    enum State {
        /** The login handed to the world, its answer not yet written. */
        LOGIN,
        /** Answered OK: the world's bytes go out as DATA. */
        OPEN,
        /** Its link lost or closed by the client, its player held: writes dropped. */
        DETACHED,
        /** Taken up by an OPEN on a link, the world asked to send the full login state: writes dropped until it has. */
        REATTACHING,
        /** Ended: the world told. */
        ENDED
    }

    private final BotTransport transport;
    private final int ordinal;
    final String host;
    final boolean tls;
    final String client;
    /** The account's name as the login sanitizes it, lower case: what a reattach is looked up by. */
    final String name;
    private final byte[] tokenHash;
    private final FrameDecoder decoder = new FrameDecoder();
    private final AtomicLong handled = new AtomicLong();
    private final AtomicLong written = new AtomicLong();

    /** Written under this; {@code id} and {@code state} read by the link's reader without it, so volatile. */
    BotLink link;
    volatile int id;
    volatile State state = State.LOGIN;
    private int successCode;
    private ScheduledFuture<?> hold;
    private boolean told;
    /**
     * What waits for the link {@code queuedOn} to write of this channel, in its batch {@code queuedBatch}: the DATA bytes,
     * the 4 MiB a socket may queue (U7) counted against them. Under that link's lock.
     */
    BotLink queuedOn;
    long queuedBatch;
    long queuedBytes;
    /** Whether the transport's count of the host's channels still holds this one. */
    final java.util.concurrent.atomic.AtomicBoolean counted = new java.util.concurrent.atomic.AtomicBoolean(true);

    private volatile boolean joined;
    private volatile boolean closing;
    private volatile boolean closed;
    private volatile String player;

    BotChannel(BotTransport transport, int ordinal, BotLink link, int id, String name, byte[] tokenHash) {
        this.transport = transport;
        this.ordinal = ordinal;
        this.link = link;
        this.id = id;
        this.host = link.host;
        this.tls = link.tls;
        this.client = link.client;
        this.name = name;
        this.tokenHash = tokenHash;
        decoder.markCustom();
    }

    /** The world told of the channel, then its login packet read. Link reader. */
    void start(byte[] loginFrame) {
        transport.sink.accept(new NetEvent.Accepted(this));
        feed(loginFrame, loginFrame.length);
    }

    /**
     * A DATA frame's bytes on {@code from}'s channel {@code channel}, the next of the channel's stream; false, and nothing
     * done, when the channel is still that one and not open. Link reader of {@code from}.
     */
    synchronized boolean received(BotLink from, int channel, byte[] b) {
        if (link != from || id != channel) {
            // Taken over by a reattach or closed by the server since the reader looked it up: bytes crossing its CLOSED.
            return true;
        }
        if (state != State.OPEN) {
            return false;
        }
        feed(b, b.length);
        return true;
    }

    private void feed(byte[] b, int n) {
        decoder.feed(b, n, joined, f -> {
            transport.sink.accept(new NetEvent.Read(this, f));
            handled.addAndGet(f.wireBytes());
        });
        if (decoder.broken()) {
            // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
            close();
        }
    }

    /**
     * An OPEN with the token {@code hash} as {@code to}'s channel {@code toId} takes the channel up, when its player has
     * joined and is not leaving and the token is the one it opened with: the old link, if still open, told it was taken
     * over; the world asked to send the login state, after which OPENED answers. False, and nothing done, otherwise.
     * Link reader of {@code to}.
     */
    boolean tryReattach(BotLink to, int toId, byte[] hash) {
        synchronized (this) {
            if (!joined || closing || !(state == State.OPEN || state == State.DETACHED)
                    || !java.security.MessageDigest.isEqual(hash, tokenHash)) {
                return false;
            }
            to.openSent();
            to.put(toId, this);
            if (hold != null) {
                hold.cancel(false);
                hold = null;
            }
            if (state == State.OPEN && link != null) {
                link.closeChannel(id, this, BotWire.TAKEN_OVER);
                transport.log.accept("bot link " + link.id + " channel " + id + " (" + player + ") taken over by link " + to.id);
            }
            state = State.REATTACHING;
            link = to;
            id = toId;
            decoder.discardPartial();
        }
        transport.hooks.reattach(this, ok -> reattached(to, toId, ok));
        return true;
    }

    /** The world's answer to a reattach, which always comes, and alone lets the open in flight go. Game thread. */
    private synchronized void reattached(BotLink to, int toId, boolean ok) {
        to.openAnswered();
        if (state != State.REATTACHING || link != to || id != toId) {
            return;
        }
        if (ok) {
            state = State.OPEN;
            to.opened(toId, BotWire.OK, successCode, 0);
            transport.log.accept("bot link " + to.id + " channel " + toId + " reattached " + player);
        } else {
            // The player is leaving or gone: the open is refused as already logged in, which the client retries, and the
            // channel ends as a lost connection.
            to.forget(toId, this);
            to.opened(toId, BotWire.REFUSED, 4, 0);
            end();
        }
    }

    /** The link the channel is on was lost, or the client closed the channel. Link reader. */
    synchronized void detach(BotLink from) {
        if (link != from) {
            return;
        }
        link = null;
        switch (state) {
            case LOGIN -> {
                from.openAnswered();
                end();
            }
            case OPEN -> {
                int seconds = transport.settings.holdSeconds();
                if (joined && !closing && seconds > 0) {
                    state = State.DETACHED;
                    hold = transport.timers.schedule(this::holdOver, seconds, java.util.concurrent.TimeUnit.SECONDS);
                } else {
                    end();
                }
            }
            case REATTACHING -> end();
            default -> {}
        }
    }

    private synchronized void holdOver() {
        if (state == State.DETACHED) {
            end();
        }
    }

    /** Ended: the world told its read side ended, once, and the transport's counts let go. */
    private void end() {
        state = State.ENDED;
        if (hold != null) {
            hold.cancel(false);
            hold = null;
        }
        transport.ended(this);
        if (!told) {
            told = true;
            transport.sink.accept(new NetEvent.Closed(this));
            closed = true;
        }
    }

    @Override
    public int ordinal() {
        return ordinal;
    }

    @Override
    public int clientPort() {
        return 0;
    }

    @Override
    public String hostAddress() {
        return host;
    }

    @Override
    public long bytesHandled() {
        return handled.get();
    }

    @Override
    public boolean closed() {
        return closed;
    }

    @Override
    public void write(byte[] bytes) {
        write(bytes, 0, bytes.length);
    }

    @Override
    public void write(byte[] buf, int length, java.util.function.Consumer<byte[]> sent) {
        write(buf, 0, length);
        sent.accept(buf);
    }

    private synchronized void write(byte[] b, int off, int len) {
        if (len <= 0) {
            return;
        }
        written.addAndGet(len);
        if (state == State.LOGIN) {
            answered(b[off] & 0xFF);
            off++;
            len--;
        }
        if (state == State.OPEN && len > 0) {
            link.data(this, id, b, off, len);
        }
    }

    /**
     * The custom login's answer byte (LoginPacketHandler.java:545-548): a code with 0x40 joins, any other is a refusal,
     * after which the world closes the connection.
     */
    private void answered(int code) {
        BotLink l = link;
        l.openAnswered();
        if ((code & 0x40) != 0) {
            successCode = code;
            state = State.OPEN;
            l.opened(id, BotWire.OK, code, 0);
            return;
        }
        int status = switch (code) {
            case 3 -> BotWire.TOKEN_REJECTED;
            case 7 -> BotWire.THROTTLED;
            case 5 -> BotWire.NOT_TAKEN;
            default -> BotWire.REFUSED;
        };
        l.forget(id, this);
        l.opened(id, status, code, status == BotWire.THROTTLED ? 1000 : 0);
        if (status != BotWire.THROTTLED) {
            transport.refund(host);
        }
        state = State.DETACHED;
        link = null;
    }

    @Override
    public long bytesWritten() {
        return written.get();
    }

    @Override
    public boolean closing() {
        return closing;
    }

    @Override
    public synchronized void close() {
        closing = true;
        switch (state) {
            case LOGIN -> {
                // Closed with its login unanswered, as the world closes a connection whose login it will not read: the
                // client retries.
                link.openAnswered();
                link.forget(id, this);
                link.opened(id, BotWire.THROTTLED, 7, 1000);
            }
            case OPEN -> link.closeChannel(id, this, BotWire.BY_SERVER);
            case REATTACHING -> {
                link.forget(id, this);
                link.opened(id, BotWire.REFUSED, 4, 0);
            }
            default -> {}
        }
        if (state != State.ENDED) {
            link = null;
            end();
        }
    }

    @Override
    public void closeAfterWrites() {
        close();
    }

    @Override
    public void joined(boolean joined) {
        this.joined = joined;
    }

    @Override
    public void named(String player) {
        this.player = player;
    }

    @Override
    public void authentic(fastrsc.server.protocol.Isaac in, fastrsc.server.protocol.Codecs.OpcodeCheck check) {
        throw new UnsupportedOperationException("a bot channel carries the custom family alone");
    }

    @Override
    public void plain(fastrsc.server.protocol.Codecs.Framing framing) {
        decoder.plain(framing);
    }

    @Override
    public FrameDecoder.Client client() {
        return decoder.client();
    }

    @Override
    public boolean botChannel() {
        return true;
    }

    @Override
    public Wire.Handshake handshake() {
        return new Wire.Handshake(tls, "fastrsc-bot " + client, null, null);
    }

    @Override
    public String toString() {
        return "bot channel " + ordinal + " (" + name + ")";
    }
}
