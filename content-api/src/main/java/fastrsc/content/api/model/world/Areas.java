package fastrsc.content.api.model.world;

import java.util.HashMap;
import java.util.Map;

/** Upstream's {@code Areas} (com/openrsc/server/model/world/Areas.java:7-22): the named areas, by lower-cased name. */
public class Areas {

    private static final Map<String, Area> areas = new HashMap<>();

    static {
        addArea(new Area(796, 799, 3467, 3471, "ibans_room"));
    }

    public static Area getArea(String name) {
        return areas.get(name.toLowerCase());
    }

    private static void addArea(Area area) {
        areas.put(area.getName().toLowerCase(), area);
    }
}
