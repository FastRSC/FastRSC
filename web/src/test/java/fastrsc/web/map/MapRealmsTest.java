package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.tools.realmbake.NavFiles;
import fastrsc.tools.realmbake.Rebake;
import java.io.ByteArrayInputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Properties;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Two realms served by one service, each its own bake under its own content-addressed root, how long each answer may
 * be kept, and who is sent the staff's 2D floors. The bakes are stand-ins with every file a bake holds: Uranium's with
 * the 3D world, Coleslaw's without.
 */
class MapRealmsTest {

    @TempDir
    static Path dir;

    private static @Nullable MapService service;
    private static final HttpClient HTTP = HttpClient.newHttpClient();
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** The route planner's files, which Uranium's bake holds as mapBake adds them. */
    private static final List<String> NAV =
            List.of(NavFiles.WASM, NavFiles.RUNTIME, NavFiles.SNAPSHOT, NavFiles.walkFile("uranium"));

    /** One staff member, {@code Kestrel}, and one player, {@code Wren}. */
    private static final FakeSessions ONE_STAFF =
            new FakeSessions().staff("Kestrel", 1, "Admin").player("Wren", List.of("Wren"));

    @BeforeAll
    static void start() throws Exception {
        bake(dir.resolve("bake-uranium"), "uranium", true);
        Map<String, Path> nav = new LinkedHashMap<>();
        for (String f : NAV) {
            nav.put(f, Files.writeString(dir.resolve(f.substring(f.lastIndexOf('/') + 1)), f + " of uranium"));
        }
        Rebake.add(dir.resolve("bake-uranium"), nav, null, s -> {});
        bake(dir.resolve("bake-coleslaw"), "coleslaw", false);
        Properties p = new Properties();
        p.setProperty("listen", "127.0.0.1:0");
        p.setProperty("link_origin", "ws://127.0.0.1:9");
        p.setProperty("realms", "uranium, coleslaw");
        p.setProperty("realm.uranium.name", "Uranium");
        p.setProperty("realm.uranium.bake_dir", "bake-uranium");
        // Worlds no JVM serves: they show offline.
        p.setProperty("realm.uranium.worlds", "1, 2");
        p.setProperty("realm.coleslaw.name", "Coleslaw");
        p.setProperty("realm.coleslaw.bake_dir", "bake-coleslaw");
        p.setProperty("realm.coleslaw.worlds", "1001");
        MapSettings settings = MapSettings.of(p, dir);
        List<MapService.RealmData> realms = new ArrayList<>();
        for (MapSettings.Realm r : settings.realms()) {
            realms.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
        }
        service = MapService.start(settings, realms, ONE_STAFF, TestLinks.none());
    }

    /**
     * A stand-in bake of {@code key} into {@code bakeDir}: each file a bake holds, its contents its path and the key,
     * and a gzipped copy of {@code api/items/defs}.
     */
    static BakedTree.Info bake(Path bakeDir, String key, boolean has3d) throws Exception {
        Path files = Files.createDirectories(bakeDir.resolve("staging"));
        for (String f : BakedTree.required(has3d)) {
            Path out = files.resolve(f);
            Files.createDirectories(out.getParent());
            Files.writeString(out, f + " of " + key);
        }
        if (has3d) {
            Path bundle =
                    Files.createDirectories(files.resolve("api/world3d/bundle")).resolve("f0_0.bin");
            Files.write(bundle, new byte[] {0x1f, (byte) 0x8b});
        }
        try (GZIPOutputStream gz = new GZIPOutputStream(Files.newOutputStream(files.resolve("api/items/defs.gz")))) {
            gz.write(("api/items/defs of " + key).getBytes(StandardCharsets.UTF_8));
        }
        String hash = BakedTree.hash(files);
        Files.move(files, bakeDir.resolve(hash));
        BakedTree.Info info =
                new BakedTree.Info(BakedTree.FORMAT, hash, key, key, null, "inputs", has3d, "2026-01-01T00:00:00Z");
        Files.write(bakeDir.resolve(BakedTree.INFO), MAPPER.writeValueAsBytes(info));
        return info;
    }

    @AfterAll
    static void stop() {
        if (service != null) {
            service.close();
        }
    }

    private static HttpResponse<byte[]> get(String path, String... headers) throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(
                URI.create("http://127.0.0.1:" + Objects.requireNonNull(service).port() + path));
        if (headers.length > 0) {
            b.headers(headers);
        }
        return HTTP.send(b.build(), HttpResponse.BodyHandlers.ofByteArray());
    }

    private static JsonNode realms() throws Exception {
        return MAPPER.readTree(get("/api/realms").body());
    }

    /** The root {@code realm}'s assets are served under. */
    private static String root(String realm) throws Exception {
        for (JsonNode r : realms()) {
            if (r.path("key").asString().equals(realm)) {
                return r.path("root").asString();
            }
        }
        throw new AssertionError("no realm " + realm);
    }

    private static String cacheControl(HttpResponse<?> r) {
        return r.headers().firstValue("Cache-Control").orElse("(none)");
    }

    private static void assertKept(String policy, int status, HttpResponse<?> r, String what) {
        assertEquals(status, r.statusCode(), what);
        assertEquals(policy, cacheControl(r), what);
    }

    private static String text(HttpResponse<byte[]> r) {
        return new String(r.body(), StandardCharsets.UTF_8);
    }

    @Test
    void theRealmsAreListedInTheSettingsOrderWithTheirNamesRootsAndWorlds() throws Exception {
        HttpResponse<byte[]> r = get("/api/realms");
        assertKept(CachePolicy.REVALIDATE, 200, r, "the roots' list");
        assertEquals("public, max-age=1", r.headers().firstValue("CDN-Cache-Control").orElse(""), "a shared cache's second");
        JsonNode realms = MAPPER.readTree(r.body());
        assertEquals(2, realms.size());
        assertEquals("uranium", realms.get(0).path("key").asString());
        assertEquals("Uranium", realms.get(0).path("name").asString());
        assertEquals(
                "/c/uranium/" + BakedTree.info(dir.resolve("bake-uranium")).hash(),
                realms.get(0).path("root").asString());
        assertTrue(realms.get(0).path("baked").asBoolean());
        assertEquals("[1,2]", realms.get(0).path("worlds").toString());
        assertEquals("Coleslaw", realms.get(1).path("name").asString());
        assertTrue(realms.get(1).path("root").asString().matches("/c/coleslaw/[0-9a-f]{16}"));
        assertFalse(realms.get(1).path("baked").asBoolean(), "a bake without the 3D world");
        assertEquals("[1001]", realms.get(1).path("worlds").toString());
    }

    @Test
    void eachRealmServesItsOwnBakeUnderItsRootForGood() throws Exception {
        for (String realm : List.of("uranium", "coleslaw")) {
            String root = root(realm);
            String hash = root.substring(root.lastIndexOf('/') + 1);
            for (String path : List.of(
                    "api/map/floors",
                    "api/map/floor/0.public.png",
                    "api/map/floor/3.public.geojson",
                    "api/world/scenery.json",
                    "api/items/defs-full")) {
                HttpResponse<byte[]> r = get(root + "/" + path);
                assertKept(CachePolicy.FOREVER, 200, r, realm + " " + path);
                assertEquals(path + " of " + realm, text(r), "the realm's own file");
                assertEquals("\"" + hash + "\"", r.headers().firstValue("ETag").orElse(""), "a strong ETag");
                assertEquals(
                        BakedTree.contentType(path),
                        r.headers().firstValue("Content-Type").orElse(""),
                        path);
            }
        }
        String manifest = root("uranium") + "/api/world3d/manifest.json";
        HttpResponse<byte[]> baked = get(manifest);
        assertKept(CachePolicy.FOREVER, 200, baked, "a baked realm's 3D world");
        String etag = baked.headers().firstValue("ETag").orElseThrow();
        assertKept(CachePolicy.FOREVER, 304, get(manifest, "If-None-Match", etag), "revalidated by its ETag");
        assertArrayEquals(
                new byte[] {0x1f, (byte) 0x8b},
                get(root("uranium") + "/api/world3d/bundle/f0_0.bin").body(),
                "a bundle as it is stored, gzipped, with no encoding");
        assertKept(CachePolicy.NEVER, 404, get(root("coleslaw") + "/api/world3d/manifest.json"), "a bake without it");
    }

    @Test
    void theRoutePlannersFilesAreServedUnderTheRealmsRootAsTheirTypes() throws Exception {
        Map<String, String> types = Map.of(
                NavFiles.WASM, "application/wasm",
                NavFiles.RUNTIME, "text/javascript",
                NavFiles.SNAPSHOT, "application/gzip",
                NavFiles.walkFile("uranium"), "application/octet-stream");
        for (String path : NAV) {
            HttpResponse<byte[]> r = get(root("uranium") + "/" + path);
            assertKept(CachePolicy.FOREVER, 200, r, path);
            assertEquals(types.get(path), r.headers().firstValue("Content-Type").orElse(""), path);
            assertFalse(r.headers().firstValue("Content-Encoding").isPresent(), path + " as it is stored");
            assertEquals(path + " of uranium", text(r));
        }
        assertKept(CachePolicy.NEVER, 404, get(root("coleslaw") + "/" + NavFiles.WASM), "a bake without them");
    }

    @Test
    void aFileWithAGzippedCopyIsSentGzippedToWhoTakesIt() throws Exception {
        String defs = root("uranium") + "/api/items/defs";
        HttpResponse<byte[]> gz = get(defs, "Accept-Encoding", "br, gzip");
        assertKept(CachePolicy.FOREVER, 200, gz, "the gzipped copy");
        assertEquals("gzip", gz.headers().firstValue("Content-Encoding").orElse(""));
        assertEquals("Accept-Encoding", gz.headers().firstValue("Vary").orElse(""));
        assertTrue(gz.headers().firstValue("ETag").orElse("").endsWith("-gz\""), "an ETag of its own");
        try (GZIPInputStream in = new GZIPInputStream(new ByteArrayInputStream(gz.body()))) {
            assertEquals("api/items/defs of uranium", new String(in.readAllBytes(), StandardCharsets.UTF_8));
        }
        HttpResponse<byte[]> plain = get(defs, "Accept-Encoding", "gzip;q=0");
        assertEquals("api/items/defs of uranium", text(plain), "refused gzip");
        assertFalse(plain.headers().firstValue("Content-Encoding").isPresent());
        assertEquals("Accept-Encoding", plain.headers().firstValue("Vary").orElse(""));
        assertKept(
                CachePolicy.FOREVER,
                304,
                get(defs, "If-None-Match", gz.headers().firstValue("ETag").orElseThrow()),
                "either encoding's ETag");
    }

    @Test
    void theStaffsFloorsAreSentToAStaffSessionAloneAndRevalidatedEachTime() throws Exception {
        String staffFloor = root("uranium") + "/api/map/floor/0.png";
        for (String path : List.of(
                "0.png",
                "1.walls-fill.png",
                "2.walls-lines.png",
                "3.geojson",
                "3.geojson.gz",
                "0.tiles/0/0_0.png",
                "2.walls-lines.tiles/0/0_0.png")) {
            assertKept(CachePolicy.NEVER, 403, get(root("uranium") + "/api/map/floor/" + path), "anyone: " + path);
        }
        String playerCookie = StaffAuth.COOKIE + "=" + ONE_STAFF.start("Wren", "").token();
        assertKept(CachePolicy.NEVER, 403, get(staffFloor, "Cookie", playerCookie), "a player's session");
        String cookie = StaffAuth.COOKIE + "=" + ONE_STAFF.start("Kestrel", "").token();
        HttpResponse<byte[]> staff = get(staffFloor, "Cookie", cookie);
        assertKept(CachePolicy.STAFF, 200, staff, "a staff session");
        assertEquals("api/map/floor/0.png of uranium", text(staff));
        String etag = staff.headers().firstValue("ETag").orElseThrow();
        assertKept(CachePolicy.STAFF, 304, get(staffFloor, "Cookie", cookie, "If-None-Match", etag), "");
        assertKept(CachePolicy.NEVER, 403, get(staffFloor, "If-None-Match", etag), "anyone, revalidating");
        assertKept(
                CachePolicy.FOREVER,
                200,
                get(root("uranium") + "/api/map/floor/0.public.png", "Cookie", cookie),
                "the public's floors, to staff too");
        assertKept(
                CachePolicy.FOREVER,
                200,
                get(root("uranium") + "/api/map/floor/1.walls-fill.public.tiles/0/0_0.png"),
                "the public's floor tiles, to anyone");
    }

    @Test
    void whatIsLiveOrPersonalIsNeverKept() throws Exception {
        assertKept(CachePolicy.NEVER, 200, get("/api/auth/status"), "the login's status");
        assertKept(CachePolicy.NEVER, 404, get("/c/uranium/0000000000000000/api/map/floors"), "another bake");
        assertKept(CachePolicy.NEVER, 404, get("/c/elsewhere/0000000000000000/api/map/floors"), "no such realm");
        assertKept(CachePolicy.NEVER, 404, get(root("uranium") + "/api/map/nothing.json"), "no such file");
        assertKept(CachePolicy.NEVER, 404, get(root("uranium") + "/api/../bake.json"), "outside the bake");
    }

    @Test
    void theServiceServesNothingOfTheMapOutsideTheRoots() throws Exception {
        for (String path : List.of(
                root("uranium") + "/api/map/floor/0.danger.png",
                root("uranium") + "/api/map/floor/0.components.bin",
                root("uranium") + "/api/auth/status",
                root("uranium") + "/index.html",
                "/api/map/floors",
                "/api/map/root",
                "/api/world3d/manifest.json",
                "/api/items/defs")) {
            HttpResponse<byte[]> r = get(path);
            assertEquals(4, r.statusCode() / 100, path);
            assertEquals(CachePolicy.NEVER, cacheControl(r), path);
        }
    }

    @Test
    void aBakeOfAnotherFormatOrChangedSinceIsRefused() throws Exception {
        Path bakeDir = dir.resolve("bake-refused");
        BakedTree.Info info = bake(bakeDir, "refused", false);
        BakedTree.open(bakeDir);
        Files.writeString(bakeDir.resolve(info.hash()).resolve("api/map/floors"), "changed");
        assertTrue(assertThrows(BakedTree.Unusable.class, () -> BakedTree.open(bakeDir))
                .getMessage()
                .contains("was changed after it was baked"));
        Files.write(
                bakeDir.resolve(BakedTree.INFO),
                MAPPER.writeValueAsBytes(new BakedTree.Info(
                        "0.0.0", info.hash(), "refused", "refused", null, "inputs", false, "2026-01-01T00:00:00Z")));
        assertTrue(assertThrows(BakedTree.Unusable.class, () -> BakedTree.open(bakeDir))
                .getMessage()
                .contains("of format 0.0.0"));
        Files.delete(bakeDir.resolve(info.hash()).resolve("api/map/floor/2.public.png"));
        Files.write(bakeDir.resolve(BakedTree.INFO), MAPPER.writeValueAsBytes(info));
        assertTrue(
                assertThrows(BakedTree.Unusable.class, () -> BakedTree.open(bakeDir))
                        .getMessage()
                        .contains("lacks api/map/floor/2.public.png"),
                "a bake without the public's floors");
        assertTrue(assertThrows(BakedTree.Unusable.class, () -> BakedTree.open(dir.resolve("no-bake")))
                .getMessage()
                .contains("no bake directory"));
    }
}
