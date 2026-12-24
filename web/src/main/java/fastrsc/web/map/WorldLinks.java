package fastrsc.web.map;

import java.net.URI;
import java.util.Map;
import java.util.function.LongSupplier;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/**
 * Each world's link: the URL of the WebSocket endpoint that serves it, {@code <link_origin>/ws/<name>}, the endpoint the
 * world published at its boot, {@code <name>} or {@code <name>:<port>} ({@code fastrsc_websocket_name}, the port it
 * listens on). Behind a proxy that routes each path to its port the origin is the proxy's; with {@code link_ports} the
 * origin's host is reached on each endpoint's own port, as published. Worlds of one endpoint share a URL, and a client
 * keeps one link a URL. The names are read again at most every {@link #FRESH_NANOS}, by the first caller after; a read that
 * fails keeps the names read before. Thread-safe.
 */
public final class WorldLinks {

    /** How long the names read are used before they are read again: a second, as long as a shared cache keeps the list. */
    static final long FRESH_NANOS = 1_000_000_000L;

    private final URI origin;
    private final boolean ports;
    private final Supplier<Map<Integer, String>> names;
    private final LongSupplier nanos;
    private volatile Map<Integer, String> read = Map.of();
    private volatile long readAt;
    private volatile boolean ever;

    /**
     * @param origin the {@code ws://} or {@code wss://} origin the endpoints are reached at ({@code link_origin})
     * @param names each world's endpoint name, by number, as the worlds published them; throws when they cannot be read
     */
    public WorldLinks(URI origin, Supplier<Map<Integer, String>> names, LongSupplier nanos) {
        this(origin, false, names, nanos);
    }

    /**
     * @param ports whether each endpoint is reached on the port it published, at the origin's host ({@code link_ports})
     */
    public WorldLinks(URI origin, boolean ports, Supplier<Map<Integer, String>> names, LongSupplier nanos) {
        this.origin = origin;
        this.ports = ports;
        this.names = names;
        this.nanos = nanos;
    }

    /** World {@code number}'s link URL; null for a world no endpoint serves. */
    public @Nullable String url(int number) {
        String published = names().get(number);
        if (published == null) {
            return null;
        }
        int colon = published.indexOf(':');
        String name = colon < 0 ? published : published.substring(0, colon);
        if (ports && colon >= 0) {
            return origin.getScheme() + "://" + origin.getRawAuthority().replaceFirst(":\\d+$", "") + ":"
                    + published.substring(colon + 1) + "/ws/" + name;
        }
        return origin + "/ws/" + name;
    }

    private Map<Integer, String> names() {
        long now = nanos.getAsLong();
        if (ever && now - readAt < FRESH_NANOS) {
            return read;
        }
        synchronized (this) {
            if (ever && nanos.getAsLong() - readAt < FRESH_NANOS) {
                return read;
            }
            try {
                read = Map.copyOf(names.get());
            } catch (RuntimeException e) {
                // the database out of reach: the names read before stand, and the next caller after a while tries again
            }
            readAt = nanos.getAsLong();
            ever = true;
            return read;
        }
    }
}
