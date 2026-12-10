package fastrsc.web.map;

import fastrsc.backbone.Deployment;
import fastrsc.map.MapToken;
import java.util.List;
import java.util.function.LongSupplier;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.ObjectMapper;

/**
 * Mints map link tokens (docs/2026-11-24-world-map.md §7.2), signed by the deployment's key of the day ({@code
 * map_token_keys}), which it reads again each {@link #KEY_HELD_MS}. Thread-safe.
 */
public final class MapTokens {

    /** How long a key read is used before the deployment is asked again, which makes a new one each day. */
    static final long KEY_HELD_MS = 60 * 60_000;

    private final Supplier<Deployment.MapTokenKey> keys;
    private final ObjectMapper mapper;
    private final LongSupplier clockMs;
    private Deployment.@Nullable MapTokenKey key;
    private long keyReadMs;

    /** @param keys the key to sign with now, asked of the deployment; throws when it cannot be reached */
    public MapTokens(Supplier<Deployment.MapTokenKey> keys, ObjectMapper mapper, LongSupplier clockMs) {
        this.keys = keys;
        this.mapper = mapper;
        this.clockMs = clockMs;
    }

    /** A token of realm {@code realm} for {@code audience}, lapsing {@link MapToken#LIFETIME_S} from now. */
    public String mint(
            String realm,
            MapToken.Audience audience,
            @Nullable String login,
            List<String> characters,
            StaffLogins.@Nullable Reads reads,
            int group,
            List<String> follows) {
        long now = clockMs.getAsLong();
        StaffLogins.Reads r = reads == null ? StaffLogins.Reads.NONE : reads;
        MapToken t = new MapToken(realm, audience, login, characters, group, r.chat(), r.pms(), r.details(), follows,
                now / 1000 + MapToken.LIFETIME_S);
        Deployment.MapTokenKey k = key(now);
        return MapToken.sign(t, k.id(), k.secret(), mapper);
    }

    /** The website's own token for realm {@code realm}, held to no link cap ({@code site}). */
    public String site(String realm) {
        return mint(realm, MapToken.Audience.SITE, null, List.of(), null, -1, List.of());
    }

    private synchronized Deployment.MapTokenKey key(long now) {
        if (key == null || now - keyReadMs > KEY_HELD_MS) {
            key = keys.get();
            keyReadMs = now;
        }
        return key;
    }
}
