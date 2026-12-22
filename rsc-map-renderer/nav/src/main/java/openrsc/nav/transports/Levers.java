package openrsc.nav.transports;

import static openrsc.nav.transports.spec.EveryPlacement.everyScenery;
import static openrsc.nav.transports.spec.ObjectTeleport.menuObject;
import static openrsc.nav.transports.spec.ObjectTeleport.object;

import java.util.ArrayList;
import java.util.List;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.Transport;
import openrsc.nav.transports.spec.TransportDef;
import openrsc.nav.transports.spec.TransportSpec;

/**
 * The teleport levers. The server matches each lever by its id alone and sends it to one fixed tile,
 * so each constant is every placement of its id, named by tile.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L115">Ladders.onObjectAction</a>
 */
public enum Levers implements TransportDef {
    // Refused on a non-members world.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L35
    LEVER_487(487, Point.of(567, 3330)),
    LEVER_488(488, Point.of(282, 3019)),
    LEVER_349(349, Point.of(621, 596)),

    // The warning menu is skipped once "don't show this message again" was picked, so that answer
    // comes first: one menu per account.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L138
    LEVER_348(
            348,
            Point.of(180, 128),
            "deep wilderness — confirm menu",
            new String[] {"don't show"},
            new String[] {"brave"}),
    ;

    /**
     * Ticks the lever's handler keeps the player busy after it lands them, waiting before its teleport bubble: a
     * packet read on any of them is dropped.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L115-L157">Ladders.onOpLoc, delay() after each teleport</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/player/ScriptContext.java#L397-L419">ScriptContext: busy from startScript to endScript</a>
     */
    public static final int BUSY_TICKS_AFTER_LANDING = 1;

    private static final int COST = 30;

    private final int landingX;

    private final int landingZ;

    @SuppressWarnings("ImmutableEnumChecker")
    private final TransportSpec spec;

    Levers(int objectId, Point landing) {
        this.landingX = landing.x();
        this.landingZ = landing.y();
        this.spec = everyScenery(
                objectId, p -> List.of(object(objectId, p.x(), p.z(), landing.x(), landing.y(), COST)));
    }

    Levers(int objectId, Point landing, String note, String[]... menu) {
        this.landingX = landing.x();
        this.landingZ = landing.y();
        this.spec = everyScenery(
                objectId,
                p -> List.of(menuObject(objectId, p.x(), p.z(), landing.x(), landing.y(), COST, note, menu)));
    }

    /** The tile the lever teleports the player to. */
    public Point landing() {
        return Point.of(landingX, landingZ);
    }

    @Override
    public TransportSpec spec() {
        return spec;
    }

    public static List<Transport> all(ServerData env) {
        List<Transport> out = new ArrayList<>();
        for (Levers l : values()) {
            out.addAll(l.expand(env));
        }
        return out;
    }
}
