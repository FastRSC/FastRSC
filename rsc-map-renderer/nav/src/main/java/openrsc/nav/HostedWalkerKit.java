package openrsc.nav;

import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerData;

/**
 * What a route follower needs from one {@link Pathfinder}: its planner, the transport registry its
 * routes name hops from, and the world it plans on. Built once per pathfinder and shared by every
 * follower on that world.
 *
 * @param transportsByName the registry by name, the first transport of a name where two share it
 */
public record HostedWalkerKit(
        Planner nav, List<Transport> registry, ServerData env, Map<String, Transport> transportsByName) {

    public HostedWalkerKit(Planner nav, List<Transport> registry, ServerData env) {
        this(nav, registry, env, byName(registry));
    }

    private static Map<String, Transport> byName(List<Transport> registry) {
        Map<String, Transport> byName = new HashMap<>();
        for (Transport t : registry) {
            byName.putIfAbsent(t.name(), t);
        }
        return Collections.unmodifiableMap(byName);
    }
}
