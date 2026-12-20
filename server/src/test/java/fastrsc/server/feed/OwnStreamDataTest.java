package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.protocol.JagWords;
import fastrsc.world.map.TileDirections;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What a client holds in its cache and the page needs to read an owner stream as that client does (docs/2026-11-24-world-map.md
 * §7.5), written from the data root into {@code web/frontend/src/world/own/data/}: the word list 115's chat is coded in
 * ({@link JagWords}, the list the 115 client codes its own chat with, which the server decodes it by), and the direction
 * each tile of the landscape turns the scenery on it ({@link TileDirections}), which an authentic client draws its scenery
 * by. A file that differs from what the data root gives is written afresh and the test fails, as the golden streams'.
 * A deliberate deviation (design §2, D-map-link).
 */
class OwnStreamDataTest {

    static final Path DATA = Path.of("..", "web", "frontend", "src", "world", "own", "data");
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    @Test
    void thePagesClientDataIsTheDataRoots() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        String[] words = JagWords.load(TestWorld.dataRoot()).good();
        assertTrue(words.length > 4000, "the 115 word list: " + words.length);
        int mapData = world.config.game().basedMapData();
        boolean members = world.config.game().memberWorld();
        TileDirections dirs = TileDirections.load(TestWorld.dataRoot(), mapData, members);
        assertTrue(dirs.tiles().length > 10_000, "the landscape's directions: " + dirs.tiles().length);

        List<String> stale = new ArrayList<>();
        write("words115.ts", "/** The 115 client's chat words (the server's JagWords, wordsJag.txt), by code. Written by OwnStreamDataTest. */\n"
                + "export const WORDS_115: readonly string[] = " + MAPPER.writeValueAsString(List.of(words)) + ";\n", stale);
        write("tileDirections.ts", "/**\n * The direction of each tile of the map data " + mapData + (members ? " landscape, members' sectors included" : " landscape")
                + ",\n * where not 0 (the server's TileDirections): each entry's key (x * 4096 + y) less the last's, times 8, plus the\n"
                + " * direction, as a LEB128 varint, in base64. Written by OwnStreamDataTest.\n */\n"
                + "export const MAP_DATA = " + mapData + ";\n"
                + "export const TILE_DIRECTIONS = \"" + encode(dirs) + "\";\n", stale);
        assertTrue(stale.isEmpty(), "stale client data, written afresh: " + stale
                + "; fetch it (tools/checks/gh-check full --fetch web/frontend/src/world/own/data :server:test --tests "
                + getClass().getName() + ")");
    }

    /** The landscape's directions, read again from the encoding: the tiles of a scenery the world boots with among them. */
    @Test
    void theEncodingReadsBack() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        TileDirections dirs = TileDirections.load(TestWorld.dataRoot(), world.config.game().basedMapData(),
                world.config.game().memberWorld());
        byte[] b = Base64.getDecoder().decode(encode(dirs));
        int at = 0;
        int key = 0;
        for (int i = 0; i < dirs.tiles().length; i++) {
            long v = 0;
            int shift = 0;
            int c;
            do {
                c = b[at++] & 0xFF;
                v |= (long) (c & 0x7F) << shift;
                shift += 7;
            } while (c >= 0x80);
            key += (int) (v >>> 3);
            assertEquals(dirs.tiles()[i], key);
            assertEquals(dirs.directions()[i], (int) (v & 7));
        }
        assertEquals(b.length, at);
    }

    static String encode(TileDirections dirs) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int last = 0;
        for (int i = 0; i < dirs.tiles().length; i++) {
            long v = (long) (dirs.tiles()[i] - last) * 8 + dirs.directions()[i];
            last = dirs.tiles()[i];
            while (v >= 0x80) {
                out.write((int) (v & 0x7F) | 0x80);
                v >>>= 7;
            }
            out.write((int) v);
        }
        return Base64.getEncoder().encodeToString(out.toByteArray());
    }

    private static void write(String name, String content, List<String> stale) throws IOException {
        Path file = DATA.resolve(name);
        String was = Files.exists(file) ? Files.readString(file) : null;
        if (!content.equals(was)) {
            Files.createDirectories(DATA);
            Files.writeString(file, content, StandardCharsets.UTF_8);
            stale.add(name);
        }
    }
}
