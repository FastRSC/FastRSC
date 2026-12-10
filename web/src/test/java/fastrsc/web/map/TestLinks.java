package fastrsc.web.map;

import fastrsc.backbone.Deployment;
import java.net.URI;
import java.time.Instant;
import java.util.Map;
import java.util.function.Supplier;
import tools.jackson.databind.json.JsonMapper;

/** A map service's links in a test: the worlds' endpoint names as given, and tokens signed by {@link #KEY}. */
final class TestLinks {

    static final Deployment.MapTokenKey KEY = new Deployment.MapTokenKey(1, new byte[32], Instant.EPOCH);

    private TestLinks() {}

    /** No world served by any JVM. */
    static MapService.Links none() {
        return of(URI.create("ws://127.0.0.1:9"), Map::of);
    }

    static MapService.Links of(URI origin, Supplier<Map<Integer, String>> names) {
        return new MapService.Links(
                new WorldLinks(origin, names, System::nanoTime),
                new MapTokens(() -> KEY, JsonMapper.builder().build(), System::currentTimeMillis));
    }
}
