package fastrsc.server.feed;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;

/**
 * A world's feed of its whole state ({@link WorldFeed}), read in the world's JVM by the map (docs/2026-11-24-world-map.md
 * §7.3). It runs where the JVM serves the fastrsc WebSocket endpoint ({@code fastrsc_websocket}), or where {@code
 * world_feed} is {@code on}.
 *
 * @param on {@code world_feed}: {@code on} runs the feed though nothing in the JVM may read it, as a replay does to show
 *     that it changes no byte; {@code off}, the default, leaves it to {@code fastrsc_websocket}
 * @param interval {@code world_feed_interval}: a sample every this many ticks, 1 unless set
 * @param watch {@code world_feed_watch}: a reader in the JVM reads the feed throughout and watches the details of the
 *     players at indexes 0 to this less one ({@link WorldFeed#watchFirst}), as a replay does to show that copying them
 *     changes no byte; 0, the default, for none. At most {@link WorldFeed#WATCH_MAX}
 */
public record FeedSettings(boolean on, int interval, int watch) {

    /** The world's feed settings. */
    public static FeedSettings read(ConfSettings raw) {
        String feed = raw.get("world_feed").map(String::trim).orElse("off");
        if (raw.get("world_feed_token_file").map(String::trim).filter(v -> !v.isEmpty()).isPresent()) {
            throw new ConfigException("world_feed_token_file is gone: the map reads the world in its JVM"
                    + " (docs/2026-11-24-world-map.md §7.3); remove the key");
        }
        boolean on;
        if (feed.isEmpty() || feed.equalsIgnoreCase("off")) {
            on = false;
        } else if (feed.equalsIgnoreCase("on")) {
            on = true;
        } else {
            throw new ConfigException("world_feed is on or off, not " + feed + ": the feed listens on no port, the map reads"
                    + " the world in its JVM (docs/2026-11-24-world-map.md §7.3); remove the key");
        }
        int interval = raw.get("world_feed_interval").map(String::trim).map(Integer::parseInt).orElse(1);
        if (interval < 1) {
            throw new ConfigException("world_feed_interval is 1 or more, not " + interval);
        }
        int watch = raw.get("world_feed_watch").map(String::trim).map(Integer::parseInt).orElse(0);
        if (watch < 0 || watch > WorldFeed.WATCH_MAX) {
            throw new ConfigException("world_feed_watch is 0 to " + WorldFeed.WATCH_MAX + ", not " + watch);
        }
        return new FeedSettings(on, interval, watch);
    }
}
