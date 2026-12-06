package fastrsc.web.map;

import java.util.Set;
import tools.jackson.databind.JsonNode;

/**
 * The world map's feed, topic {@code map}, args {@code {"world": n}} (absent, or a world the realm has not: its first):
 * the subscriber joins the {@link WorldHub} in the viewer's scope (staff's, {@link ViewScope#staff}; an owner of
 * characters', {@link WorldHub#joinOwner}; else the public's) and is sent its world. Its messages are {@code {"op":
 * "world", "world": n}} to watch another world, {@code {"op": "inspect", "key": k}} to be sent what the player it holds
 * under {@code k} holds, when its scope lets it ({@link WorldHub#inspect}; -1 for none), and {@code {"op": "peek",
 * "key": k}} for the player its pointer rests on ({@link WorldHub#peek}). Anyone may subscribe.
 */
final class MapTopic implements Topic {

    private final WorldHub hub;

    MapTopic(WorldHub hub) {
        this.hub = hub;
    }

    @Override
    public boolean binary() {
        return true;
    }

    @Override
    public Sub open(Viewer viewer, JsonNode args, SubOut out) {
        int world = args.path("world").canConvertToInt() ? args.path("world").asInt() : WorldHub.FIRST;
        WorldHub.Watcher w = join(viewer, out, world);
        return new Sub() {
            @Override
            public void receive(JsonNode d) {
                long key = d.path("key").isIntegralNumber() ? d.get("key").asLong() : -1;
                switch (d.path("op").asString("")) {
                    case "world" -> hub.watch(w, d.path("world").asInt(-1));
                    case "inspect" -> hub.inspect(w, key);
                    case "peek" -> hub.peek(w, key);
                    default -> {}
                }
            }

            @Override
            public void rescope(Viewer viewer) {
                // Seeded afresh in the new scope: the page subscribes again, and asks for what it holds open again.
                out.end(503, "the session's scope changed");
            }

            @Override
            public void close() {
                hub.leave(w);
            }
        };
    }

    private WorldHub.Watcher join(Viewer viewer, SubOut out, int world) {
        StaffLogins.Login login = viewer.login();
        if (login == null || viewer.token() == null) {
            return hub.join(out, null, world);
        }
        return login.staff()
                ? hub.join(out, viewer.token(), ViewScope.staff(login), world)
                : hub.joinOwner(out, viewer.token(), Set.copyOf(login.characters()), world);
    }
}
