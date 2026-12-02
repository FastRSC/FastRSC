package fastrsc.server.feed;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Optional;

/**
 * A world's feed of its whole state for the map service ({@link WorldFeed}), off unless its conf or overrides ask for one.
 *
 * @param listen {@code world_feed}: {@code host:port}, or a port alone on the loopback address
 * @param tokenFile {@code world_feed_token_file}: the file whose first line, 32 characters or more, every reader sends as
 *     {@code Authorization: Bearer <token>}
 * @param interval {@code world_feed_interval}: a sample every this many ticks, 1 unless set
 */
public record FeedSettings(InetSocketAddress listen, Path tokenFile, int interval) {

    /** The shortest token taken, as the admin API's secret ({@code AdminApi}). */
    static final int MIN_TOKEN = 32;

    /** The world's feed settings; empty for {@code world_feed} unset or {@code off}. */
    public static Optional<FeedSettings> read(ConfSettings raw) {
        String listen = raw.get("world_feed").map(String::trim).orElse("off");
        int interval = raw.get("world_feed_interval").map(String::trim).map(Integer::parseInt).orElse(1);
        if (interval < 1) {
            throw new ConfigException("world_feed_interval is 1 or more, not " + interval);
        }
        if (listen.isEmpty() || listen.equalsIgnoreCase("off")) {
            return Optional.empty();
        }
        String token = raw.get("world_feed_token_file").map(String::trim).filter(v -> !v.isEmpty())
                .orElseThrow(() -> new ConfigException("world_feed needs world_feed_token_file: every reader sends its token"));
        return Optional.of(new FeedSettings(address(listen), Path.of(token), interval));
    }

    /** {@code host:port}, or a port alone on the loopback address. */
    static InetSocketAddress address(String listen) {
        int colon = listen.lastIndexOf(':');
        try {
            if (colon < 0) {
                return new InetSocketAddress("127.0.0.1", Integer.parseInt(listen));
            }
            String host = listen.substring(0, colon);
            if (host.startsWith("[") && host.endsWith("]")) {
                host = host.substring(1, host.length() - 1);
            }
            return new InetSocketAddress(host, Integer.parseInt(listen.substring(colon + 1)));
        } catch (NumberFormatException e) {
            throw new ConfigException("world_feed is host:port, a port, or off; not " + listen);
        }
    }

    /** The token file's first line. */
    byte[] token() throws IOException {
        List<String> lines = Files.readAllLines(tokenFile, StandardCharsets.UTF_8);
        String token = lines.isEmpty() ? "" : lines.getFirst().trim();
        if (token.length() < MIN_TOKEN) {
            throw new IOException("world_feed_token_file " + tokenFile + ": its first line is the token, " + MIN_TOKEN
                    + " characters or more");
        }
        return token.getBytes(StandardCharsets.UTF_8);
    }
}
