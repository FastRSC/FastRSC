package openrsc.livemap.assets;

import jakarta.servlet.http.HttpServletRequest;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.concurrent.atomic.AtomicReferenceArray;
import java.util.zip.GZIPOutputStream;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.world.CollisionMap;
import openrsc.map.render.MapGeoJsonExporter;
import org.springframework.http.CacheControl;
import org.springframework.http.HttpHeaders;
import org.springframework.http.HttpStatus;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestHeader;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Serves what the 2D map draws of the application's own world rather than of its bake ({@link BakedWorld}), under
 * {@code /api/map}: the floors' dimensions, and each floor's features as GeoJSON with the transports among them that
 * {@link MapNav#transports} gives, each built once and kept. The pathfinder's own layers are
 * {@link NavLayersController}'s.
 */
@RestController
@RequestMapping("/api/map")
public class MapController {

    private static final ObjectMapper JSON = JsonMapper.builder().build();

    private final MapNav nav;
    private final ServerData env;
    private final AtomicReferenceArray<Floor> floorCache = new AtomicReferenceArray<>(CollisionMap.FLOOR_COUNT);

    /** A floor's GeoJSON as sent, plain and gzipped, and its tag. */
    private record Floor(byte[] json, byte[] gzipped, String etag) {}

    public MapController(MapNav nav) {
        this.nav = nav;
        this.env = nav.serverData();
    }

    @GetMapping("/floors")
    public Object floors() {
        List<Integer> floors = new ArrayList<>();
        for (int f = 0; f < CollisionMap.FLOOR_COUNT; f++) {
            floors.add(f);
        }
        return new Floors(floors, CollisionMap.WIDTH, CollisionMap.FLOOR_HEIGHT);
    }

    @GetMapping(value = "/floor/{floor}.geojson", produces = "application/geo+json")
    public ResponseEntity<byte[]> floor(
            @PathVariable("floor") int floor,
            @RequestHeader(value = HttpHeaders.IF_NONE_MATCH, required = false) @Nullable String asked,
            HttpServletRequest request)
            throws IOException {
        if (floor < 0 || floor >= CollisionMap.FLOOR_COUNT) {
            return ResponseEntity.notFound().build();
        }
        Floor f = floorCache.get(floor);
        if (f == null) {
            f = build(floor);
            floorCache.set(floor, f);
        }
        boolean gzip = BakedFiles.takesGzip(request);
        String etag = "\"" + f.etag() + (gzip ? "-gz" : "") + "\"";
        ResponseEntity.BodyBuilder ok = ResponseEntity.ok()
                .cacheControl(CacheControl.noCache())
                .eTag(etag)
                .varyBy(HttpHeaders.ACCEPT_ENCODING);
        if (BakedFiles.matches(asked, f.etag())) {
            return ResponseEntity.status(HttpStatus.NOT_MODIFIED)
                    .cacheControl(CacheControl.noCache())
                    .eTag(etag)
                    .varyBy(HttpHeaders.ACCEPT_ENCODING)
                    .build();
        }
        if (gzip) {
            ok.header(HttpHeaders.CONTENT_ENCODING, "gzip");
        }
        return ok.contentType(MediaType.parseMediaType("application/geo+json")).body(gzip ? f.gzipped() : f.json());
    }

    private Floor build(int floor) throws IOException {
        JsonNode fc = MapGeoJsonExporter.buildFloor(
                floor,
                env.boundaryLocs(),
                env.doorDefs(),
                env.sceneryLocs(),
                env.objectDefs(),
                nav.transports(),
                env.npcLocs(),
                env.npcDefs(),
                env);
        byte[] json = JSON.writeValueAsBytes(fc);
        ByteArrayOutputStream gz = new ByteArrayOutputStream(json.length / 8);
        try (GZIPOutputStream out = new GZIPOutputStream(gz)) {
            out.write(json);
        }
        MessageDigest d;
        try {
            d = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
        return new Floor(
                json, gz.toByteArray(), HexFormat.of().formatHex(d.digest(json)).substring(0, 16));
    }

    public record Floors(List<Integer> floors, int width, int floorHeight) {}
}
