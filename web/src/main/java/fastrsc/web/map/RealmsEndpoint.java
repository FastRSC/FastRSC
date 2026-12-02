package fastrsc.web.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.springframework.http.CacheControl;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * {@code GET /api/realms}: the realms the map shows, in the world picker's order, as
 * {@code [{"key", "name", "root", "baked", "worlds": [n, …]}]}, {@code root} the path the realm's assets are served
 * under now ({@link RealmAddress}) and {@code baked} whether its 3D world is there. Revalidated at each read: a bake's end
 * changes a root.
 */
@RestController
class RealmsEndpoint {

    private final MapSettings settings;
    private final RealmAddresses addresses;

    RealmsEndpoint(MapSettings settings, RealmAddresses addresses) {
        this.settings = settings;
        this.addresses = addresses;
    }

    @GetMapping("/api/realms")
    public ResponseEntity<List<Map<String, Object>>> realms() {
        List<Map<String, Object>> out = new ArrayList<>();
        for (MapSettings.Realm r : settings.realms()) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("key", r.key());
            o.put("name", r.name());
            RealmAddress a = addresses.of(r.key());
            o.put("root", a.root());
            o.put("baked", a.has3d());
            o.put(
                    "worlds",
                    r.worlds().stream().map(MapSettings.FeedAddress::world).toList());
            out.add(o);
        }
        return ResponseEntity.ok().cacheControl(CacheControl.noCache()).body(out);
    }
}
