package fastrsc.web.map;

import openrsc.livemap.stream.StreamClient;
import tools.jackson.databind.ObjectMapper;

/** A socket's one map subscription, for tests that join the hub directly rather than through {@link PageSocket}. */
final class Subs {

    private static final ObjectMapper MAPPER = new ObjectMapper();

    private Subs() {}

    /** Subscription 1 on {@code client}'s socket. */
    static SubOut of(StreamClient client) {
        return new SubOut(client, 1, MAPPER, () -> {});
    }
}
