package fastrsc.web;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.web.map.CharacterLive;
import fastrsc.web.map.FeedWorld;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.PageSocket;
import fastrsc.web.map.SubOut;
import fastrsc.web.map.Topic;
import fastrsc.web.map.WorldHub;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import tools.jackson.databind.JsonNode;

/**
 * The staff character page's live view of a character, topic {@code staff/character}, args {@code {"realm": key,
 * "name": account}}: a record topic whose records are {@link CharacterLive#now}'s fields, each under its own name, none
 * while no world of the realm shows the character to the viewer. Authorised as a staff read by the admin module, which
 * refuses it below {@code character} ({@code 403}) and for a character the realm has not ({@code 404}) and records it,
 * at the subscription, again at each change of the session's scope, and again each {@link #AUTHORISED_FOR_NANOS} while
 * it lasts (a change of what the viewer's group may do changes no scope); scoped as {@link CharacterLive} scopes it.
 */
final class CharacterTopic implements Topic {

    private static final Logger LOG = LoggerFactory.getLogger(CharacterTopic.class);

    static final String NAME = "staff/character";

    /** How long an authorising holds: the next frame after it asks again, the records going on meanwhile. */
    static final long AUTHORISED_FOR_NANOS = java.util.concurrent.TimeUnit.MINUTES.toNanos(30);

    /** Registers the topic on the page socket. */
    @Configuration(proxyBeanMethods = false)
    static class Wiring {
        @Bean
        CharacterTopic staffCharacterTopic(
                PageSocket socket, Backend backend, MapSettings map, Accounts.MapPolicy policy, WorldHub hub) {
            CharacterTopic t = new CharacterTopic(backend, map, policy, hub);
            socket.register(NAME, t);
            return t;
        }
    }

    /** {@link #AUTHORISED_FOR_NANOS}, which a test shortens. */
    volatile long authorisedForNanos = AUTHORISED_FOR_NANOS;

    private final Backend backend;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final WorldHub hub;

    CharacterTopic(Backend backend, MapSettings map, Accounts.MapPolicy policy, WorldHub hub) {
        this.backend = backend;
        this.map = map;
        this.policy = policy;
        this.hub = hub;
    }

    @Override
    public Sub open(Viewer viewer, JsonNode args, SubOut out) throws Refused {
        String realm = args.path("realm").asString("");
        String name = args.path("name").asString("");
        if (realm.isBlank() || name.isBlank()) {
            throw new Refused(400, "a realm and a name");
        }
        Set<Integer> worlds = new HashSet<>();
        for (MapSettings.Realm r : map.realms()) {
            if (r.key().equals(realm)) {
                r.worlds().forEach(w -> worlds.add(w.world()));
            }
        }
        if (worlds.isEmpty()) {
            throw new Refused(404, "no realm " + realm);
        }
        if (!viewer.staff()) {
            throw new Refused(403, "staff only");
        }
        Live live = new Live(realm, name, worlds, out);
        live.authorise(viewer, true);
        return live;
    }

    /** One subscription: silent until the admin module has authorised it, then its records as each frame changes them. */
    private final class Live implements Sub {
        private final String realm;
        private final String name;
        private final Set<Integer> worlds;
        private final SubOut out;
        private final Runnable unlisten;
        private @Nullable CharacterLive live;
        /** Each authorising's number: an answer for an earlier one is dropped. */
        private int asked;
        private @Nullable Map<String, Object> sent;
        private boolean closed;
        /** Who it was last authorised for, and when ({@link System#nanoTime}); asking again while {@code asking}. */
        private @Nullable Viewer viewer;
        private long authorisedAt;
        private boolean asking;

        Live(String realm, String name, Set<Integer> worlds, SubOut out) {
            this.realm = realm;
            this.name = name;
            this.worlds = worlds;
            this.out = out;
            this.unlisten = hub.listen(this::changed);
        }

        /** Asks the admin module; {@code afresh}, the records stop until it answers, else they go on meanwhile. */
        void authorise(Viewer viewer, boolean afresh) {
            int n;
            synchronized (this) {
                n = ++asked;
                this.viewer = viewer;
                asking = true;
                if (afresh && live != null) {
                    live.close();
                    live = null;
                }
            }
            String token = viewer.token();
            int group = Objects.requireNonNull(viewer.login()).group();
            Thread.ofVirtual().name("staff-character-" + name).start(() -> {
                try {
                    backend.call(op -> {
                        StaffActor a = op.accounts().staffActor(token, viewer.recorded(), policy);
                        return op.accounts().staffReads().characterOnline(a, name, realm);
                    });
                } catch (Accounts.Refused e) {
                    out.end(switch (e.kind()) {
                        case NOT_FOUND -> 404;
                        case DENIED, FORBIDDEN, STEP_UP -> 403;
                        default -> 400;
                    }, e.getMessage());
                    return;
                } catch (Backend.Unavailable e) {
                    out.end(503, "the database is out of reach");
                    return;
                } catch (Database.DatabaseException e) {
                    if (Database.connectionLost(e) || Database.poolTimeout(e)) {
                        out.end(503, "the database is out of reach");
                    } else {
                        LOG.warn("the live view of {} in {} could not be authorised", name, realm, e);
                        out.end(500, "the subscription failed");
                    }
                    return;
                } catch (RuntimeException e) {
                    LOG.warn("the live view of {} in {} could not be authorised", name, realm, e);
                    out.end(500, "the subscription failed");
                    return;
                }
                synchronized (this) {
                    if (closed || n != asked) {
                        return;
                    }
                    asking = false;
                    authorisedAt = System.nanoTime();
                    if (live == null) {
                        live = new CharacterLive(hub, worlds, name, group);
                        push();
                    }
                }
            });
        }

        private void changed(FeedWorld world) {
            Viewer again = null;
            synchronized (this) {
                if (live == null) {
                    return;
                }
                if (live.watches(world)) {
                    push();
                }
                if (!asking && System.nanoTime() - authorisedAt > authorisedForNanos) {
                    again = viewer;
                }
            }
            if (again != null) {
                authorise(again, false);
            }
        }

        /** Sends what changed since the last records, or all of them first. */
        private void push() {
            Map<String, Object> now = Objects.requireNonNull(live).now();
            Map<String, Object> fields = now == null ? Map.of() : now;
            if (sent == null) {
                out.records(fields);
            } else {
                Map<String, Object> changed = new LinkedHashMap<>();
                for (Map.Entry<String, Object> e : fields.entrySet()) {
                    if (!sent.containsKey(e.getKey()) || !Objects.equals(sent.get(e.getKey()), e.getValue())) {
                        changed.put(e.getKey(), e.getValue());
                    }
                }
                List<String> gone = new ArrayList<>();
                for (String k : sent.keySet()) {
                    if (!fields.containsKey(k)) {
                        gone.add(k);
                    }
                }
                out.changes(changed, gone);
            }
            sent = fields;
        }

        @Override
        public void rescope(Viewer viewer) {
            if (!viewer.staff()) {
                out.end(403, "staff only");
                return;
            }
            authorise(viewer, true);
        }

        @Override
        public void close() {
            unlisten.run();
            synchronized (this) {
                closed = true;
                if (live != null) {
                    live.close();
                    live = null;
                }
            }
        }
    }
}
