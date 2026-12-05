package fastrsc.web.map;

import java.io.IOException;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import openrsc.livemap.stream.StreamClient;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.server.ServerHttpRequest;
import org.springframework.http.server.ServerHttpResponse;
import org.springframework.http.server.ServletServerHttpRequest;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.TextMessage;
import org.springframework.web.socket.WebSocketHandler;
import org.springframework.web.socket.WebSocketSession;
import org.springframework.web.socket.handler.TextWebSocketHandler;
import org.springframework.web.socket.server.HandshakeInterceptor;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;

/**
 * The map's stream socket, {@code /api/ws}: each viewer joins the {@link WorldHub} as its session when its handshake
 * carried a live session's cookie (staff, the session's characters its own ({@link ViewScope#staff}), or an owner of
 * characters, {@link WorldHub#joinOwner}), else anonymously, watching the world its URL names ({@code
 * /api/ws?world=n}) or the realm's first, and sends {@code {"op": "world", "world": n}} to watch another world and
 * {@code {"op": "inspect", "key": k}} to be sent what the player it holds under {@code k} holds, when its scope lets it
 * ({@link WorldHub#inspect}; -1 for none), and {@code {"op": "peek", "key": k}} for the player its pointer rests on,
 * watched ahead of a click ({@link WorldHub#peek}). The cookie's session is asked of the logins at each handshake,
 * so a socket opens in the scope the account has now; a session's sockets are closed when it ends.
 *
 * <p>A socket's first frame, {@code {"e": "session", "d": …}}, names the login it is served as, in the shape
 * {@code /api/auth/status} answers ({@link AuthEndpoints}): logged out for the public's view. The page shows itself
 * logged in as that says, so what it shows and what it is sent cannot differ. A socket whose cookie's session the
 * logins cannot be asked about, with no answer of theirs held, is served the public's view with {@code "unchecked":
 * true} in that event, so the page says it cannot check the login rather than showing itself logged out; the cookie
 * is left as it is, and the socket is closed (1012) at the first {@link #recheck} that can ask about it, to be opened
 * again in the scope the answer gives.
 *
 * <p>Sockets are capped: an address's anonymous ones at {@value #MAX_ANONYMOUS_PER_PEER}, an account's, over all its
 * sessions and addresses, at {@value #MAX_PER_ACCOUNT}; one over the cap is closed (1008) as it opens.
 */
public final class MapStream extends TextWebSocketHandler {

    private static final Logger LOG = LoggerFactory.getLogger(MapStream.class);

    static final String SESSION_ATTR = "worldmap.session";
    static final String PEER_ATTR = "worldmap.peer";
    static final String WORLD_ATTR = "worldmap.world";
    static final String UNCHECKED_ATTR = "worldmap.unchecked";
    static final String RECHECKS_ATTR = "worldmap.rechecks";
    static final int MAX_ANONYMOUS_PER_PEER = 8;
    /** An account's sockets: a tab a world, a few windows, with room. */
    static final int MAX_PER_ACCOUNT = 16;
    private static final CloseStatus TOO_MANY = CloseStatus.POLICY_VIOLATION.withReason("too many connections");
    private static final CloseStatus ENDED = CloseStatus.POLICY_VIOLATION.withReason("the session ended");
    private static final CloseStatus CHECKABLE =
            CloseStatus.SERVICE_RESTARTED.withReason("the login can be checked now");

    /** A socket: its session, or for one served the public's view while its cookie could not be checked, the token. */
    private record Conn(
            WorldHub.Watcher watcher,
            StaffAuth.@Nullable Session session,
            @Nullable String unchecked,
            String peer) {}

    private final WorldHub hub;
    private final StaffAuth auth;
    private final ObjectMapper mapper;
    private final ClientAddress addresses;
    private final Map<String, Conn> conns = new ConcurrentHashMap<>();
    private final AtomicLong rechecksDone = new AtomicLong();

    public MapStream(WorldHub hub, StaffAuth auth, ObjectMapper mapper, ClientAddress addresses) {
        this.hub = hub;
        this.auth = auth;
        this.mapper = mapper;
        this.addresses = addresses;
    }

    /**
     * Records the handshake's session (its cookie's, when the logins hold it now), the viewer's address and the
     * world its URL names for the socket.
     */
    HandshakeInterceptor handshake() {
        return new HandshakeInterceptor() {
            @Override
            public boolean beforeHandshake(
                    ServerHttpRequest request,
                    ServerHttpResponse response,
                    WebSocketHandler wsHandler,
                    Map<String, Object> attributes) {
                if (request instanceof ServletServerHttpRequest servlet) {
                    String token = auth.token(servlet.getServletRequest());
                    attributes.put(RECHECKS_ATTR, rechecksDone.get());
                    StaffAuth.Check c = auth.check(token);
                    StaffAuth.Session s = c.session();
                    if (s != null) {
                        attributes.put(SESSION_ATTR, s);
                    } else if (c.unknown() && token != null) {
                        attributes.put(UNCHECKED_ATTR, token);
                    }
                    attributes.put(PEER_ATTR, addresses.of(servlet.getServletRequest()));
                    attributes.put(WORLD_ATTR, world(servlet.getServletRequest().getParameter("world")));
                }
                return true;
            }

            @Override
            public void afterHandshake(
                    ServerHttpRequest request,
                    ServerHttpResponse response,
                    WebSocketHandler wsHandler,
                    @Nullable Exception exception) {}
        };
    }

    @Override
    public void afterConnectionEstablished(WebSocketSession socket) throws IOException {
        StaffAuth.Session s = (StaffAuth.Session) socket.getAttributes().get(SESSION_ATTR);
        String peer = String.valueOf(socket.getAttributes().getOrDefault(PEER_ATTR, "?"));
        String unchecked = (String) socket.getAttributes().get(UNCHECKED_ATTR);
        if (s == null ? anonymousFrom(peer) >= MAX_ANONYMOUS_PER_PEER : ofAccount(s) >= MAX_PER_ACCOUNT) {
            StreamClient.giveCloseFramesTime(socket);
            socket.close(TOO_MANY);
            return;
        }
        if (s != null && !auth.live(s)) {
            StreamClient.giveCloseFramesTime(socket);
            socket.close(ENDED);
            return;
        }
        StreamClient client = new StreamClient(socket, s != null, peer);
        // Read once: the session event names the very login the socket joins as, whatever a revalidation sets
        // meanwhile.
        StaffLogins.Login login = s != null ? s.login() : null;
        client.offer(new TextMessage(mapper.writeValueAsString(
                Map.of("e", "session", "d", AuthEndpoints.answerFor(login, unchecked != null)))));
        if (s != null) {
            auth.opened(s);
        }
        int world = (Integer) socket.getAttributes().getOrDefault(WORLD_ATTR, WorldHub.FIRST);
        WorldHub.Watcher w = s == null || login == null
                ? hub.join(client, null, world)
                : login.staff()
                        ? hub.join(client, s.token(), ViewScope.staff(login), world)
                        : hub.joinOwner(client, s.token(), Set.copyOf(login.characters()), world);
        conns.put(socket.getId(), new Conn(w, s, s == null ? unchecked : null, peer));
        if (s == null
                && unchecked != null
                && rechecksDone.get() != (Long) socket.getAttributes().getOrDefault(RECHECKS_ATTR, 0L)
                && !auth.check(unchecked).unknown()) {
            // A recheck ran while this socket joined, and may have missed it.
            hub.leave(w);
            client.close(CHECKABLE);
            return;
        }
        if (s != null && (!auth.live(s) || login == null || !StaffAuth.sameScope(login, s.login()))) {
            // The session ended, or was answered in another scope, between the read above and the join: the close that
            // followed found no socket of this one's to close.
            close(s.token());
        }
        LOG.info(
                "map ws OPEN {} ({})",
                socket.getId(),
                s != null ? s.login().username() : unchecked != null ? "anonymous, login unchecked" : "anonymous");
    }

    private static int world(@Nullable String param) {
        if (param == null) {
            return WorldHub.FIRST;
        }
        try {
            return Integer.parseInt(param.strip());
        } catch (NumberFormatException e) {
            return WorldHub.FIRST;
        }
    }

    /** The sockets open of {@code s}'s account, by its name, under any of its sessions. */
    private int ofAccount(StaffAuth.Session s) {
        String name = s.login().username();
        int n = 0;
        for (Conn c : conns.values()) {
            if (c.session() != null && c.session().login().username().equalsIgnoreCase(name)) {
                n++;
            }
        }
        return n;
    }

    private int anonymousFrom(String peer) {
        int n = 0;
        for (Conn c : conns.values()) {
            if (c.session() == null && c.peer().equals(peer)) {
                n++;
            }
        }
        return n;
    }

    @Override
    protected void handleTextMessage(WebSocketSession socket, TextMessage message) {
        Conn c = conns.get(socket.getId());
        if (c == null) {
            return;
        }
        try {
            JsonNode msg = mapper.readTree(message.getPayload());
            switch (msg.path("op").asString("")) {
                case "world" -> hub.watch(c.watcher(), msg.path("world").asInt(-1));
                case "inspect" ->
                    hub.inspect(
                            c.watcher(),
                            msg.path("key").isIntegralNumber() ? msg.get("key").asLong() : -1);
                case "peek" ->
                    hub.peek(
                            c.watcher(),
                            msg.path("key").isIntegralNumber() ? msg.get("key").asLong() : -1);
                default -> {}
            }
        } catch (RuntimeException e) {
            LOG.debug("map ws {}: bad message: {}", socket.getId(), e.toString());
        }
    }

    @Override
    public void afterConnectionClosed(WebSocketSession socket, CloseStatus status) {
        Conn c = conns.remove(socket.getId());
        if (c != null) {
            hub.leave(c.watcher());
            c.watcher().client().close();
            if (c.session() != null) {
                auth.closed(c.session());
            }
            LOG.info("map ws CLOSED {} ({})", socket.getId(), status.getCode());
        }
    }

    /**
     * Asks the logins again about the cookie of each socket served the public's view because it could not be checked,
     * closing those whose answer comes now so that they open again in its scope; once the logins cannot be asked, the
     * rest wait for the next. Now and then.
     */
    void recheck() {
        try {
            recheckOnce();
        } finally {
            rechecksDone.incrementAndGet();
        }
    }

    private void recheckOnce() {
        Map<String, Boolean> answered = new java.util.HashMap<>();
        for (Conn c : List.copyOf(conns.values())) {
            String token = c.unchecked();
            if (token == null) {
                continue;
            }
            Boolean known = answered.get(token);
            if (known == null) {
                known = !auth.check(token).unknown();
                answered.put(token, known);
                if (!known) {
                    return;
                }
            }
            if (known) {
                hub.leave(c.watcher());
                c.watcher().client().close(CHECKABLE);
            }
        }
    }

    /** Closes every socket of the session of {@code token}. */
    void close(String token) {
        for (WorldHub.Watcher w : hub.watchersOf(token)) {
            hub.leave(w);
            w.client().close();
        }
    }
}
