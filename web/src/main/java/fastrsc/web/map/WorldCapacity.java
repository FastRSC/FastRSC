package fastrsc.web.map;

import fastrsc.server.model.PidOrder;
import java.util.Map;

/**
 * How many players fill a world of each realm, for {@code /api/worlds}' {@code full}: its conf's {@code max_players},
 * by the realm's key, at most the world list's {@link PidOrder#SLOTS}, which a login is refused past whatever the conf
 * says (Logins.claim). A realm not named, and the map without the website, take the slots alone.
 */
public record WorldCapacity(Map<String, Integer> maxPlayers) {

    public static final WorldCapacity SLOTS_ONLY = new WorldCapacity(Map.of());

    public WorldCapacity {
        maxPlayers = Map.copyOf(maxPlayers);
    }

    /** The players at which a world of {@code realm} refuses a player's login as full. */
    public int fullAt(String realm) {
        return Math.min(maxPlayers.getOrDefault(realm, PidOrder.SLOTS), PidOrder.SLOTS);
    }
}
