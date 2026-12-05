package fastrsc.backbone;

import fastrsc.server.WorldHost;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * The players logged in from each host across one realm's worlds in this JVM, which each world's
 * {@code max_players_per_ip} is checked against (the limit is the realm's, not each world's: docs/backbone.md).
 * Upstream's count is its server's (RSCPacketFilter.java's {@code getPlayersCount}, LoginRequest.java:248-252): here
 * every world adds its own changes, and its login check reads the sum, a
 * deliberate deviation (design §2, D-per-ip-realm). The realm's worlds share one limit, the first world's; a world booting with another is refused.
 */
final class RealmPlayersPerIp {

    private final String realm;
    private final Map<String, Integer> total = new ConcurrentHashMap<>();
    private Integer limit;

    RealmPlayersPerIp(String realm) {
        this.realm = realm;
    }

    /** A world of the realm whose limit is {@code worldLimit}. */
    synchronized WorldHost.PlayersPerIp join(int worldLimit) {
        if (limit != null && limit != worldLimit) {
            throw new IllegalArgumentException("max_players_per_ip is the realm's: realm " + realm + "'s worlds in this JVM count "
                    + limit + ", and this one " + worldLimit + "; set it in the realm's conf, not one world's overrides");
        }
        limit = worldLimit;
        return new World();
    }

    private final class World implements WorldHost.PlayersPerIp {
        /** This world's own players by host. Its game thread, then whoever closes it after the game thread has stopped. */
        private final Map<String, Integer> mine = new HashMap<>();

        @Override
        public void changed(String host, int delta) {
            mine.merge(host, delta, (a, b) -> a + b == 0 ? null : a + b);
            total.merge(host, delta, (a, b) -> a + b == 0 ? null : a + b);
        }

        @Override
        public int count(String host) {
            return total.getOrDefault(host, 0);
        }

        @Override
        public void close() {
            mine.forEach((host, n) -> total.merge(host, -n, (a, b) -> a + b == 0 ? null : a + b));
            mine.clear();
        }
    }
}
