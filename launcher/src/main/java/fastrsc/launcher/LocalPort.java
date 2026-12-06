package fastrsc.launcher;

import fastrsc.server.net.Connection;
import fastrsc.server.net.NetEvent;
import fastrsc.server.net.SocketTransport;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.util.Arrays;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * A realm's port on this machine alone, on 127.0.0.1 unless told otherwise (docs/launcher-tunnel.md §4, §7): the game of every family and the HTTP API,
 * told apart by the first bytes. An HTTP request opens with a method of capitals and a space, which no game client's
 * first frame does before its login: a one-byte length of 65 to 90, then two bytes and an opcode of no pre-login packet.
 * The port is the server's own transport ({@code :net}), its opener reading those bytes and answering HTTP before a
 * game connection is taken on.
 */
final class LocalPort implements AutoCloseable {

    /** How long the first byte is waited for before the connection is taken for a game client's that waits first. */
    static final int FIRST_BYTE_MS = 300;

    private final SocketTransport transport;
    private final String realm;
    private final GameSession.Backend game;
    private final HttpApi.Backend http;
    private final Map<Connection, GameSession> sessions = new ConcurrentHashMap<>();

    /** What the opener tells a game connection's session: the world {@code POST /play} named. */
    private record Opening(String chosen) {}

    private LocalPort(String realm, GameSession.Backend game, HttpApi.Backend http) {
        this.transport = new SocketTransport(false, game::log);
        this.realm = realm;
        this.game = game;
        this.http = http;
    }

    /** {@code realm}'s port bound on {@code address} and taking connections. */
    static LocalPort open(InetAddress address, int port, String realm, GameSession.Backend game, HttpApi.Backend http)
            throws IOException {
        LocalPort p = new LocalPort(realm, game, http);
        p.transport.bindTo(address);
        try {
            p.transport.start(port, p::event, p::open);
        } catch (IOException e) {
            p.transport.close();
            throw new IOException("port " + port + " is taken: " + e.getMessage(), e);
        }
        return p;
    }

    int port() {
        return transport.port();
    }

    String realm() {
        return realm;
    }

    /** The game connections open on the port now. */
    int games() {
        return sessions.size();
    }

    /** A connection before the game sees it: HTTP answered here, a {@code /play} upgrade's world kept for its login. */
    private SocketTransport.Opened open(Socket c) throws IOException {
        byte[] first = sniff(c);
        if (!http(first)) {
            return new SocketTransport.Opened(first, new Opening(null));
        }
        c.setSoTimeout(10_000);
        HttpApi.Response r = new HttpApi(http, realm, c.getLocalPort()).serve(new java.io.SequenceInputStream(new java.io.ByteArrayInputStream(first),
                c.getInputStream()), c.getOutputStream());
        if (r == null || r.status() != 101) {
            return null;
        }
        // The request was read to its last byte: what follows on the connection is the game's, as from its start.
        return new SocketTransport.Opened(new byte[0], new Opening(r.world()));
    }

    private void event(NetEvent e) {
        switch (e) {
            case NetEvent.Accepted a -> {
                Opening o = (Opening) a.connection().opened();
                // The session id's timer from the socket's accept, as the world's own port times it, the /play upgrade
                // inside it as the WebSocket opening is on the world's.
                GameSession s = new GameSession(game, realm, a.connection(), a.connection().acceptedNanos(), o.chosen());
                sessions.put(a.connection(), s);
                s.start();
            }
            case NetEvent.Read r -> {
                GameSession s = sessions.get(r.connection());
                if (s != null) {
                    s.read(r.frame());
                }
            }
            case NetEvent.SessionIdDecided _ -> {}
            case NetEvent.Closed c -> {
                GameSession s = sessions.remove(c.connection());
                if (s != null) {
                    s.end();
                }
            }
        }
    }

    /** The first bytes, as many as tell HTTP from the game; none when the client waits for us first. */
    static byte[] sniff(Socket c) throws IOException {
        c.setSoTimeout(FIRST_BYTE_MS);
        InputStream in = c.getInputStream();
        byte[] b = new byte[8];
        int n = 0;
        try {
            int x = in.read();
            if (x < 0) {
                throw new IOException("closed");
            }
            b[n++] = (byte) x;
            c.setSoTimeout(1000);
            while (n < b.length && x >= 'A' && x <= 'Z') {
                x = in.read();
                if (x < 0) {
                    break;
                }
                b[n++] = (byte) x;
            }
        } catch (SocketTimeoutException e) {
            // what came is all there is to go on
        }
        return Arrays.copyOf(b, n);
    }

    /** Whether {@code b} opens an HTTP request line: 3 to 7 capitals and a space. */
    static boolean http(byte[] b) {
        int i = 0;
        while (i < b.length && b[i] >= 'A' && b[i] <= 'Z') {
            i++;
        }
        return i >= 3 && i <= 7 && i < b.length && b[i] == ' ';
    }

    /** The port closed, and every client on it let go. */
    @Override
    public void close() {
        transport.close();
        for (GameSession s : sessions.values()) {
            s.end();
        }
        sessions.clear();
    }
}
