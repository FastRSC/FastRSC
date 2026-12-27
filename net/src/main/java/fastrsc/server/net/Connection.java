package fastrsc.server.net;

/**
 * One client connection, as the network threads and the game thread share it: the accept ordinal, the
 * bytes handled so far, whether it has closed, and the outbound path. The world's view of the
 * connection (its pre-login state, its player) lives on the game thread, not here.
 */
public interface Connection {

    /** The accept ordinal on this boot, from 0. */
    int ordinal();

    /** The client's port, which the harness names the connection by. */
    int clientPort();

    /** The client's IP address, as text ({@code InetAddress.getHostAddress}). */
    String hostAddress();

    /**
     * When its socket was accepted ({@link System#nanoTime}), before any PROXY header, TLS or WebSocket opening: when
     * upstream's channel becomes active (RSCConnectionHandler.java:37).
     */
    long acceptedNanos();

    /** Wire bytes of every packet decoded and queued to the world so far. */
    long bytesHandled();

    /** Whether the read side has ended and the world has been told. */
    boolean closed();

    /** Hands bytes to the writer, in order. Game thread. */
    void write(byte[] bytes);

    /**
     * Hands the first {@code length} bytes of {@code buf} to the writer, in order with every other write, and gives
     * {@code buf} to {@code sent} once they are written and it is no longer read; on any thread. Game thread.
     */
    default void write(byte[] buf, int length, java.util.function.Consumer<byte[]> sent) {
        write(java.util.Arrays.copyOf(buf, length));
        sent.accept(buf);
    }

    /** Bytes handed to the writer so far, read on the game thread or after it handed them. */
    long bytesWritten();

    /** Whether the server asked to close the connection, or it has ended. */
    boolean closing();

    /**
     * Upstream's {@code Channel.close()}: what was written before goes as far as the kernel takes it at once, the rest is
     * dropped, and the connection ends, as Netty 4.1.33's {@code AbstractChannel.AbstractUnsafe.close} fails what the
     * outbound buffer still holds. Game thread.
     */
    void close();

    /**
     * Closes once everything written before is out: the logout's {@code writeAndFlush(...).addListener(CLOSE)}
     * (ActionSender.java:1146), which waits on a peer however slow. Game thread.
     */
    void closeAfterWrites();

    /** Marks whether a player is in the world on this connection; a packet read from now on is a player's. */
    void joined(boolean joined);

    /** The player the connection now carries, which the transport names in what it logs of it. */
    default void named(String player) {}

    /**
     * An ISAAC family's player joins: its inbound frames are ISAAC-decoded from the next on, under the family's check
     * ({@link FrameDecoder#authentic}).
     */
    void authentic(fastrsc.server.protocol.Isaac in, FrameReader.OpcodeCheck check);

    /** A family without ISAAC joins: its inbound frames are its framing's from the next on ({@link FrameDecoder#plain}). */
    void plain(FrameReader.Framing framing);

    /** The decoder's {@code authenticClient} as it stands ({@link FrameDecoder#client}). */
    FrameDecoder.Client client();

    /**
     * Whether the connection is a channel of a bot transport link (docs/bot-transport.md): admitted with no per-IP
     * connection count or session id, logged in by a login token alone, its player counted against the host's bot cap
     * rather than {@code max_players_per_ip}, a deliberate deviation (design §2, D-bot-transport).
     */
    default boolean botChannel() {
        return false;
    }

    /**
     * Whether the connection is a channel of a browser link, one the website's browser token signed in (one character's):
     * a bot channel whose player is held to {@code max_players_per_ip} and counted in it, as a socket's.
     * A deliberate deviation (design §2, D-browser-link).
     */
    default boolean browserChannel() {
        return false;
    }

    /**
     * Whether the connection is a map control (docs/2026-11-24-world-map.md §7.8): a bot channel a map link's right opened,
     * the character played from the map, logged in with no credential of its own, its player held to {@code
     * max_players_per_ip} and counted in it, as a socket's. A deliberate deviation (design §2, D-map-control).
     */
    default boolean mapChannel() {
        return false;
    }

    /**
     * Whether the connection speaks the hosted protocol (docs/hosted-engine.md, docs/self-hosted-bots.md §3): its bytes are
     * typed records to an engine and typed commands from it, and its player is sent no client's view.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    default boolean hosted() {
        return false;
    }

    /**
     * Whether it is a hosted seat of a trusted link, our own engine's (docs/self-hosted-bots.md §3.4): a bot channel to the
     * login opened by a hosted token alone, held to no per-IP count and to no packet filter, whose engine makes its views.
     * A hosted-family channel of the launcher link is hosted and not trusted. D-hosted-engine.
     */
    default boolean trusted() {
        return false;
    }

    /**
     * A hosted seat's engine checks its player's views (docs/hosted-engine.md §6), asked before the player joined: the
     * server then keeps the whole view of it, as a socket player's. D-hosted-engine.
     */
    default boolean viewsChecked() {
        return false;
    }

    /**
     * What a hosted seat's bot cares about of the world (docs/hosted-engine.md §8), a bit each: the records of the rest
     * are not written to it. Every bit for any other connection. D-hosted-engine.
     */
    default int interests() {
        return 0xFF;
    }

    /**
     * A hosted seat's close that follows is for {@code code}, the CLOSED control's reason its engine is told
     * (docs/hosted-engine.md §2); nothing for any other connection. D-hosted-engine.
     */
    default void closingFor(int code) {}

    /** Whether the connection came over WebSocket. */
    default boolean webSocket() {
        return false;
    }

    /** What a WebSocket's opening said of the client ({@link Wire.Handshake}); null for TCP, or before it opened. */
    default Wire.Handshake handshake() {
        return null;
    }

    /** What its port's {@link SocketTransport.Opener} said of it; null for a port without one. */
    default Object opened() {
        return null;
    }
}
