package openrsc.livemap.assets;

import java.util.concurrent.atomic.AtomicReferenceArray;
import openrsc.gamedata.world.CollisionMap;
import openrsc.gamedata.world.ComponentTiles;
import openrsc.map.render.DangerRenderer;
import openrsc.nav.probe.NavDangerExport;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * Serves the navigation's per-floor layers under {@code /api/map}: the collision map's walking components and the
 * danger the lowest-level account meets. Each is computed at its first ask and kept; the danger loads
 * {@link MapNav#pathfinder}.
 */
@RestController
@RequestMapping("/api/map")
public class NavLayersController {

    private final MapNav nav;
    private final AtomicReferenceArray<byte[]> componentsCache = new AtomicReferenceArray<>(CollisionMap.FLOOR_COUNT);
    private final AtomicReferenceArray<byte[]> dangerPngCache = new AtomicReferenceArray<>(CollisionMap.FLOOR_COUNT);
    private final AtomicReferenceArray<NavDangerExport.FloorTiles> dangerTilesCache =
            new AtomicReferenceArray<>(CollisionMap.FLOOR_COUNT);
    private volatile NavDangerExport danger;

    public NavLayersController(MapNav nav) {
        this.nav = nav;
    }

    @GetMapping(value = "/floor/{floor}.components.bin", produces = MediaType.APPLICATION_OCTET_STREAM_VALUE)
    public ResponseEntity<byte[]> floorComponents(@PathVariable("floor") int floor) {
        if (floor < 0 || floor >= CollisionMap.FLOOR_COUNT) {
            return ResponseEntity.notFound().build();
        }
        byte[] bin = componentsCache.get(floor);
        if (bin == null) {
            bin = ComponentTiles.encode(nav.serverData().collisionMap(), floor);
            componentsCache.set(floor, bin);
        }
        return ResponseEntity.ok()
                .contentType(MediaType.APPLICATION_OCTET_STREAM)
                .body(bin);
    }

    @GetMapping(value = "/floor/{floor}.danger.png", produces = MediaType.IMAGE_PNG_VALUE)
    public ResponseEntity<byte[]> floorDangerPng(@PathVariable("floor") int floor) {
        if (floor < 0 || floor >= CollisionMap.FLOOR_COUNT) {
            return ResponseEntity.notFound().build();
        }
        byte[] png = dangerPngCache.get(floor);
        if (png == null) {
            png = DangerRenderer.renderPng(floor, danger());
            dangerPngCache.set(floor, png);
        }
        return ResponseEntity.ok().contentType(MediaType.IMAGE_PNG).body(png);
    }

    @GetMapping(value = "/floor/{floor}.danger.json", produces = MediaType.APPLICATION_JSON_VALUE)
    public ResponseEntity<NavDangerExport.FloorTiles> floorDangerTiles(@PathVariable("floor") int floor) {
        if (floor < 0 || floor >= CollisionMap.FLOOR_COUNT) {
            return ResponseEntity.notFound().build();
        }
        NavDangerExport.FloorTiles tiles = dangerTilesCache.get(floor);
        if (tiles == null) {
            tiles = danger().tiles(floor);
            dangerTilesCache.set(floor, tiles);
        }
        return ResponseEntity.ok(tiles);
    }

    /** The danger map of a level-0 account, as every viewer is shown it. */
    private NavDangerExport danger() {
        NavDangerExport d = danger;
        if (d == null) {
            synchronized (this) {
                d = danger;
                if (d == null) {
                    d = NavDangerExport.build(nav.pathfinder(), 0);
                    danger = d;
                }
            }
        }
        return d;
    }
}
