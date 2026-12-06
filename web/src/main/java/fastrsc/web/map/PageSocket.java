package fastrsc.web.map;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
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
 * A page's one socket, {@code /api/ws} (docs/page-socket.md): everything live the page shows rides it as subscriptions
 * to {@link Topic}s. The page sends {@code {"op": "sub", "id": n, "topic": t, "args": {…}}}, {@code {"op": "unsub",
 * "id": n}} and {@code {"op": "msg", "id": n, "d": {…}}}, a payload for subscription {@code n}; each subscription's
 * frames carry its id ({@link SubOut}), and a refused or failed one ends alone with an {@code err} frame. A socket holds
 * at most {@value #MAX_SUBSCRIPTIONS} subscriptions, opened at most {@value #SUBSCRIBES_PER_SECOND} a second after a
 * burst of {@value #SUBSCRIBE_BURST}, and one of a {@link Topic#binary} topic.
 *
 * <p>Each socket joins as the session its handshake's cookie carried (staff, an owner of characters) or as the public.
 * Its first frame, {@code {"e": "session", "d": …}}, names the login it is served as, in the shape {@code
 * /api/auth/status} answers ({@link AuthEndpoints}), then {@code {"e": "build", "d": {page: v, …}}}, the version of
 * each page and the bakes the service serves ({@link PageBuild#versions}). The cookie's session is asked of the logins at each handshake,
 * so a socket opens in the scope the account has now; a session's sockets are closed when it ends, and when it is
 * answered in another scope they send {@code session} again and each subscription is authorised anew ({@link
 * Topic.Sub#rescope}). A socket whose cookie's session the logins cannot be asked about, with no answer of theirs held,
 * is served the public's view with {@code "unchecked": true} in its {@code session}, so the page says it cannot check
 * the login rather than showing itself logged out; it is closed (1012) at the first {@link #recheck} that can ask, to
 * be opened again in the scope the answer gives.
 *
 * <p>Sockets are capped: an address's anonymous ones at {@value #MAX_ANONYMOUS_PER_PEER}, an account's, over all its
 * sessions and addresses, at {@value #MAX_PER_ACCOUNT}; one over the cap is closed (1008) as it opens.
 */
public final class PageSocket extends TextWebSocketHandler {

    private static final Logger LOG = LoggerFactory.getLogger(PageSocket.class);

    static final String SESSION_ATTR = "worldmap.session";
    static final String PEER_ATTR = "worldmap.peer";
    static final String RECORDED_ATTR = "worldmap.recorded";
    static final String UNCHECKED_ATTR = "worldmap.unchecked";
    static final String RECHECKS_ATTR = "worldmap.rechecks";
    static final int MAX_ANONYMOUS_PER_PEER = 8;
    /** An account's sockets: a page each, a few windows, with room. */
    static final int MAX_PER_ACCOUNT = 16;

    static final int MAX_SUBSCRIPTIONS = 32;
    static final int SUBSCRIBE_BURST = 32;
    static final int SUBSCRIBES_PER_SECOND = 4;
    private static final CloseStatus TOO_MANY = CloseStatus.POLICY_VIOLATION.withReason("too many connections");
    private static final CloseStatus ENDED = CloseStatus.POLICY_VIOLATION.withReason("the session ended");
    private static final CloseStatus CHECKABLE =
            CloseStatus.SERVICE_RESTARTED.withReason("the login can be checked now");

    /** A socket: its session, or for one served the public's view while its cookie could not be checked, the token. */
    private static final class Conn {
        final StreamClient client;
        final StaffAuth.@Nullable Session session;
        final @Nullable String unchecked;
        final String peer;
        final String recorded;
        final Map<Integer, Open> subs = new LinkedHashMap<>();
        double tokens = SUBSCRIBE_BURST;
        long tokensAtNanos = System.nanoTime();
        boolean closed;
        /** How many times its session was rescoped: a subscription opened across one is rescoped as it is kept. */
        int rescopes;

        Conn(StreamClient client, StaffAuth.@Nullable Session session, @Nullable String unchecked, String peer,
                String recorded) {
            this.client = client;
            this.session = session;
            this.unchecked = unchecked;
            this.peer = peer;
            this.recorded = recorded;
        }

        Topic.Viewer viewer() {
            return new Topic.Viewer(
                    session != null ? session.login() : null, session != null ? session.token() : null, peer, recorded);
        }

        boolean takeToken() {
            long now = System.nanoTime();
            tokens = Math.min(SUBSCRIBE_BURST, tokens + (now - tokensAtNanos) / 1e9 * SUBSCRIBES_PER_SECOND);
            tokensAtNanos = now;
            if (tokens < 1) {
                return false;
            }
            tokens--;
            return true;
        }
    }

    /** A subscription open on a socket. */
    private record Open(Topic topic, SubOut out, Topic.Sub sub) {}

    private final StaffAuth auth;
    private final ObjectMapper mapper;
    private final ClientAddress addresses;
    private final Map<String, Topic> topics = new ConcurrentHashMap<>();
    private final Map<String, Conn> conns = new ConcurrentHashMap<>();
    private final AtomicLong rechecksDone = new AtomicLong();

    private final Map<String, String> builds;

    /** @param builds each page's version ({@link PageBuild#versions}), told every socket as it opens; empty for none */
    public PageSocket(StaffAuth auth, ObjectMapper mapper, ClientAddress addresses, Map<String, String> builds) {
        this.builds = Map.copyOf(builds);
        this.auth = auth;
        this.mapper = mapper;
        this.addresses = addresses;
    }

    /** Serves {@code topic} under {@code name} from now on. */
    public void register(String name, Topic topic) {
        if (topics.putIfAbsent(name, topic) != null) {
            throw new IllegalStateException("a topic " + name + " is served already");
        }
    }

    /** Records the handshake's session (its cookie's, when the logins hold it now) and the viewer's address. */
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
                    attributes.put(RECORDED_ATTR, addresses.recorded(servlet.getServletRequest()));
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
        String recorded = String.valueOf(socket.getAttributes().getOrDefault(RECORDED_ATTR, peer));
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
        if (!builds.isEmpty()) {
            client.offer(new TextMessage(mapper.writeValueAsString(Map.of("e", "build", "d", builds))));
        }
        if (s != null) {
            auth.opened(s);
        }
        conns.put(socket.getId(), new Conn(client, s, s == null ? unchecked : null, peer, recorded));
        if (s == null
                && unchecked != null
                && rechecksDone.get() != (Long) socket.getAttributes().getOrDefault(RECHECKS_ATTR, 0L)
                && !auth.check(unchecked).unknown()) {
            // A recheck ran while this socket opened, and may have missed it.
            drop(socket.getId(), CHECKABLE);
            return;
        }
        if (s != null && (!auth.live(s) || login == null || !StaffAuth.sameScope(login, s.login()))) {
            // The session ended, or was answered in another scope, between the read above and the registration: the
            // close or rescope that followed found no socket of this one's.
            if (!auth.live(s)) {
                close(s.token());
            } else {
                rescope(s.token());
            }
        }
        LOG.info(
                "page ws OPEN {} ({})",
                socket.getId(),
                s != null ? s.login().username() : unchecked != null ? "anonymous, login unchecked" : "anonymous");
    }

    /** The sockets open of {@code s}'s account, by its name, under any of its sessions. */
    private int ofAccount(StaffAuth.Session s) {
        String name = s.login().username();
        int n = 0;
        for (Conn c : conns.values()) {
            if (c.session != null && c.session.login().username().equalsIgnoreCase(name)) {
                n++;
            }
        }
        return n;
    }

    private int anonymousFrom(String peer) {
        int n = 0;
        for (Conn c : conns.values()) {
            if (c.session == null && c.peer.equals(peer)) {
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
        JsonNode msg;
        try {
            msg = mapper.readTree(message.getPayload());
        } catch (RuntimeException e) {
            LOG.debug("page ws {}: bad message: {}", socket.getId(), e.toString());
            return;
        }
        JsonNode idNode = msg.path("id");
        if (!idNode.isIntegralNumber() || idNode.asLong() <= 0 || idNode.asLong() > Integer.MAX_VALUE) {
            return;
        }
        int id = idNode.asInt();
        switch (msg.path("op").asString("")) {
            case "sub" -> subscribe(c, id, msg.path("topic").asString(""), msg.path("args"));
            case "unsub" -> {
                Open o;
                synchronized (c) {
                    o = c.subs.remove(id);
                }
                if (o != null) {
                    closeQuietly(o);
                }
            }
            case "msg" -> {
                Open o;
                synchronized (c) {
                    o = c.subs.get(id);
                }
                if (o != null) {
                    try {
                        o.sub().receive(msg.path("d"));
                    } catch (RuntimeException e) {
                        LOG.warn("page ws {}: subscription {} failed on a message", socket.getId(), id, e);
                        o.out().end(500, "the subscription failed");
                    }
                }
            }
            default -> {}
        }
    }

    private void subscribe(Conn c, int id, String name, JsonNode args) {
        Topic topic = topics.get(name);
        SubOut[] self = new SubOut[1];
        SubOut out = new SubOut(c.client, id, mapper, () -> {
            Open gone;
            synchronized (c) {
                gone = c.subs.get(id);
                if (gone != null && gone.out() == self[0]) {
                    c.subs.remove(id);
                } else {
                    gone = null;
                }
            }
            if (gone != null) {
                closeQuietly(gone);
            }
        });
        self[0] = out;
        Topic.Viewer viewer;
        int rescopes;
        synchronized (c) {
            if (c.closed) {
                return;
            }
            viewer = c.viewer();
            rescopes = c.rescopes;
            if (c.subs.containsKey(id)) {
                out.end(400, "subscription " + id + " is open");
                return;
            }
            if (topic == null) {
                out.end(404, "no topic " + name);
                return;
            }
            if (c.subs.size() >= MAX_SUBSCRIPTIONS || !c.takeToken()) {
                out.end(429, "too many subscriptions");
                return;
            }
            if (topic.binary() && c.subs.values().stream().anyMatch(o -> o.topic().binary())) {
                out.end(409, "a socket holds one " + name);
                return;
            }
        }
        Topic.Sub sub;
        try {
            sub = topic.open(viewer, args, out);
        } catch (Topic.Refused e) {
            out.end(e.code(), e.getMessage());
            return;
        } catch (RuntimeException e) {
            LOG.warn("page ws: a subscription to {} failed as it opened", name, e);
            out.end(500, "the subscription failed");
            return;
        }
        boolean keep;
        boolean rescoped;
        Open opened = new Open(topic, out, sub);
        synchronized (c) {
            keep = !c.closed && !out.ended() && !c.subs.containsKey(id);
            rescoped = c.rescopes != rescopes;
            if (keep) {
                c.subs.put(id, opened);
            }
        }
        if (!keep) {
            sub.close();
        } else if (rescoped) {
            rescope(opened, c.viewer());
        }
    }

    private static void closeQuietly(Open o) {
        try {
            o.sub().close();
        } catch (RuntimeException e) {
            LOG.warn("page ws: a subscription failed as it closed", e);
        }
    }

    @Override
    public void afterConnectionClosed(WebSocketSession socket, CloseStatus status) {
        Conn c = conns.remove(socket.getId());
        if (c != null) {
            closeAll(c);
            c.client.close();
            if (c.session != null) {
                auth.closed(c.session);
            }
            LOG.info("page ws CLOSED {} ({})", socket.getId(), status.getCode());
        }
    }

    private static void closeAll(Conn c) {
        List<Open> open;
        synchronized (c) {
            c.closed = true;
            open = new ArrayList<>(c.subs.values());
            c.subs.clear();
        }
        open.forEach(PageSocket::closeQuietly);
    }

    private void drop(String socketId, CloseStatus status) {
        Conn c = conns.remove(socketId);
        if (c != null) {
            closeAll(c);
            c.client.close(status);
            if (c.session != null) {
                auth.closed(c.session);
            }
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
        for (Map.Entry<String, Conn> e : List.copyOf(conns.entrySet())) {
            String token = e.getValue().unchecked;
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
                drop(e.getKey(), CHECKABLE);
            }
        }
    }

    /** Closes every socket of the session of {@code token}. */
    void close(String token) {
        for (Map.Entry<String, Conn> e : List.copyOf(conns.entrySet())) {
            Conn c = e.getValue();
            if (c.session != null && c.session.token().equals(token)) {
                drop(e.getKey(), CloseStatus.NORMAL);
            }
        }
    }

    /**
     * Serves each socket of the session of {@code token} in the scope the logins answered it in now: its {@code
     * session} again, and each subscription authorised anew ({@link Topic.Sub#rescope}).
     */
    void rescope(String token) {
        for (Conn c : List.copyOf(conns.values())) {
            if (c.session == null || !c.session.token().equals(token)) {
                continue;
            }
            StaffLogins.Login login = c.session.login();
            c.client.offer(new TextMessage(mapper.writeValueAsString(
                    Map.of("e", "session", "d", AuthEndpoints.answerFor(login, false)))));
            Topic.Viewer viewer = c.viewer();
            List<Open> open;
            synchronized (c) {
                c.rescopes++;
                open = new ArrayList<>(c.subs.values());
            }
            for (Open o : open) {
                rescope(o, viewer);
            }
        }
    }

    private static void rescope(Open o, Topic.Viewer viewer) {
        try {
            o.sub().rescope(viewer);
        } catch (RuntimeException e) {
            LOG.warn("page ws: a subscription failed as it was rescoped", e);
            o.out().end(500, "the subscription failed");
        }
    }
}
