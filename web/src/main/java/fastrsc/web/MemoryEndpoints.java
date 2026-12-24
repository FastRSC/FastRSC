package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.HostedRefused;
import fastrsc.web.map.SiteWorlds;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.node.ObjectNode;

/**
 * The signed-in user's kept memory (docs/hosted-engine.md §10.1): their stores in a realm as the rows hold them, and
 * each read and edited by the realm's JVM, which the website asks over its own link ({@link SiteWorlds#ask}). Reads are
 * held to {@link #READS} a minute a user and edits to {@link #EDITS}, past which 429 {@code rate_limited}; an edit under
 * View as is refused. A deliberate deviation (design §2, D-hosted-engine).
 */
@RestController
class MemoryEndpoints {

    /** A user's reads of a store a minute. */
    static final int READS = 120;
    /** A user's edits a minute. */
    static final int EDITS = 30;
    /** How long the JVM has to answer. */
    static final long ANSWER_MS = 5_000;
    /** The most edits one request makes, and the most bytes of their JSON. */
    static final int EDITS_MOST = 256;

    static final int EDIT_BYTES = 60_000;

    private final Backend backend;
    private final StaffAuth auth;
    private final Accounts.MapPolicy policy;
    private final SiteWorlds worlds;
    private final ObjectMapper mapper = new ObjectMapper();
    private final HostedEndpoints.PerUser reads = new HostedEndpoints.PerUser(READS);
    private final HostedEndpoints.PerUser edits = new HostedEndpoints.PerUser(EDITS);

    MemoryEndpoints(Backend backend, StaffAuth auth, Accounts.MapPolicy policy, SiteWorlds worlds) {
        this.backend = backend;
        this.auth = auth;
        this.policy = policy;
        this.worlds = worlds;
    }

    /**
     * The user's stores in {@code realm}: {@code {"stores": [{"kind", "world"?, "character"?, "bytes", "savedMs"}],
     * "memoryMost", "sharedMost", "valueMost"}}, as {@link HostedBots#memory} lists them, and the caps.
     */
    @GetMapping("/api/me/memory/{realm}")
    ResponseEntity<Map<String, Object>> stores(@PathVariable String realm, HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        List<HostedBots.Store> stores = backend.call(op -> op.accounts().hosted().memory(s.userId(), realm));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("stores", stores.stream().map(MemoryEndpoints::store).toList());
        o.put("memoryMost", MEMORY_MOST);
        o.put("sharedMost", SHARED_MOST);
        o.put("valueMost", VALUE_MOST);
        return ok(o);
    }

    /** bot-lang's {@code MAX_MEMORY}, {@code MAX_SHARED} and {@code MAX_SHARED_VALUE} (api.rs). */
    static final int MEMORY_MOST = 64 << 10;

    static final int SHARED_MOST = 64 << 10;
    static final int VALUE_MOST = 16 << 10;

    private static Map<String, Object> store(HostedBots.Store st) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("kind", st.kind());
        if (st.world() != null) {
            o.put("world", st.world());
        }
        if (st.character() != null) {
            o.put("character", st.character());
        }
        o.put("bytes", st.bytes());
        o.put("savedMs", st.savedMs());
        return o;
    }

    /** A store read: {@code {"store": {"kind", "world"?, "character"?}}}; answers {@code {"version", "live", "kept", "cap", "tree"}}. */
    @PostMapping("/api/me/memory/{realm}/read")
    ResponseEntity<JsonNode> read(@PathVariable String realm, @RequestBody JsonNode body, HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        reads.take(s.userId());
        return ok(answer(ask(s.userId(), realm, body.path("store"), null)));
    }

    /**
     * A store edited: {@code {"store", "edits"}}, the edits as docs/hosted-engine.md §10.1 has them, made to the store as
     * it is when its owner takes them; answers the store after as {@link #read} does. 422 {@code refused}; 503 {@code
     * unavailable}; 504 for no answer.
     */
    @PostMapping("/api/me/memory/{realm}/edit")
    ResponseEntity<JsonNode> edit(@PathVariable String realm, @RequestBody JsonNode body, HttpServletRequest request) {
        Accounts.MapSession s = SiteEndpoints.notViewAs(session(request));
        JsonNode list = body.path("edits");
        if (!list.isArray() || list.isEmpty() || list.size() > EDITS_MOST) {
            throw new HostedRefused(400, HostedRefused.RULES, "edits is a list of 1 to " + EDITS_MOST + " edits");
        }
        if (mapper.writeValueAsString(list).getBytes(StandardCharsets.UTF_8).length > EDIT_BYTES) {
            throw new HostedRefused(413, HostedRefused.TOO_BIG, "edits of at most " + EDIT_BYTES + " bytes at once");
        }
        edits.take(s.userId());
        return ok(answer(ask(s.userId(), realm, body.path("store"), list)));
    }

    /** The JVM's answer to an ask of the store {@code store} of the user, an edit's where {@code edits} is given. */
    private JsonNode ask(long user, String realm, JsonNode store, @Nullable JsonNode list) {
        String kind = store.path("kind").asString("");
        ObjectNode msg = mapper.createObjectNode();
        msg.put("op", "memory");
        msg.put("user", user);
        msg.put("store", kind);
        int world = 0;
        switch (kind) {
            case "user" -> {}
            case "world" -> {
                world = store.path("world").asInt(0);
                int w = world;
                if (w <= 0 || !backend.call(op -> op.accounts().hosted().worldOf(realm, w))) {
                    throw new HostedRefused(404, HostedRefused.NOT_FOUND, "no world " + w + " in " + realm);
                }
            }
            case "bot" -> {
                String name = store.path("character").asString("");
                long id = backend.call(op -> op.accounts().hosted().characterId(user, realm, name));
                msg.put("characterId", id);
                msg.put("character", name);
            }
            default -> throw new HostedRefused(400, HostedRefused.RULES, "a store is {\"kind\": \"user\" | \"world\" | \"bot\"}");
        }
        msg.put("world", world);
        if (list != null) {
            msg.set("edits", list);
        }
        CompletableFuture<JsonNode> f = worlds.ask(realm, world, "memory", msg);
        if (f == null) {
            throw unavailable();
        }
        try {
            return f.get(ANSWER_MS, TimeUnit.MILLISECONDS);
        } catch (TimeoutException e) {
            f.cancel(false);
            throw new HostedRefused(504, "timeout", "no answer from " + realm + ": try again");
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw unavailable();
        } catch (ExecutionException e) {
            throw unavailable();
        }
    }

    private static HostedRefused unavailable() {
        return new HostedRefused(503, "unavailable", "memory cannot be reached now: try again shortly");
    }

    /** The store of an answer, {@code done}; else refused as its outcome says. */
    private JsonNode answer(JsonNode a) {
        String outcome = a.path("outcome").asString("");
        String why = a.path("why").asString("");
        return switch (outcome) {
            case "done" -> shown(a);
            case "refused" -> throw new HostedRefused(422, "refused", why.isEmpty() ? "refused" : why);
            case "unreadable" -> throw new HostedRefused(422, "unreadable", why.isEmpty() ? "it cannot be read" : why);
            default -> throw unavailable();
        };
    }

    /** What a page is shown of a store: its version, whether a running bot holds it, what it takes, its cap and its tree. */
    private JsonNode shown(JsonNode a) {
        ObjectNode o = mapper.createObjectNode();
        o.put("version", a.path("version").asString(""));
        o.put("live", a.path("live").asBoolean(false));
        o.put("kept", a.path("kept").asLong(0));
        o.put("cap", a.path("cap").asLong(0));
        o.set("tree", a.path("tree"));
        return o;
    }

    private Accounts.MapSession session(HttpServletRequest request) {
        String token = auth.token(request);
        if (token == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        Accounts.MapSession s = backend.call(op -> op.accounts().mapResolve(token, policy));
        if (s == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        return s;
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }
}
