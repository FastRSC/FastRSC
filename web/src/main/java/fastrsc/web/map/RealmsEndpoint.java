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
 * {@code [{"key", "name", "root", "baked", "worlds": [n, …], "client"}]}, {@code root} the path the realm's assets are
 * served under now ({@link RealmAddress}), {@code baked} whether its 3D world is there and {@code client} the conf's
 * flags the stock game GUI draws by ({@link ClientFlags}), absent where the settings name no conf. Revalidated at each read by a
 * browser: a bake's end changes a root. A shared cache keeps it {@link #SHARED_S} s ({@link SharedCache}).
 */
@RestController
class RealmsEndpoint {

    /** How long a shared cache keeps the list. */
    static final int SHARED_S = 1;

    private final MapSettings settings;
    private final RealmAddresses addresses;
    private final ClientFlags clientFlags = new ClientFlags();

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
            o.put("worlds", r.worlds());
            Map<String, Object> client = clientFlags.of(r);
            if (client != null) {
                o.put("client", client);
            }
            out.add(o);
        }
        return ResponseEntity.ok()
                .cacheControl(CacheControl.noCache())
                .header(SharedCache.HEADER, SharedCache.keep(SHARED_S))
                .body(out);
    }
}
