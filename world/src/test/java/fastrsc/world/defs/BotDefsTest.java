package fastrsc.world.defs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Function;
import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.jupiter.api.Test;

/**
 * The bot language's defs, {@code web/frontend/src/lab/bots/gamedata/realms.json}, are what this loader gives each
 * realm's conf: Radium's the stock game's, Kimchi's the rows its conf changes and the custom defs past the stock ones.
 * When they are not, this test writes the current file to {@code build/realms.json}; copy it over
 * ({@code gh-check full --fetch world/build/realms.json :world:test --tests '*BotDefsTest'}) and run
 * {@code gamedata/make.ts} again.
 */
class BotDefsTest {

    private static final Path DEPLOY = Path.of("..", "deploy");
    private static final Path CHECKED_IN = Path.of("..", "web", "frontend", "src", "lab", "bots", "gamedata", "realms.json");
    /** The custom scenery starts with the runecraft altars (SceneryId.java:1205-1206); every wall is stock. */
    private static final int STOCK_SCENERY = 1190;

    private static Definitions load(Path server, String realm) throws Exception {
        ConfSettings settings = ConfSettings.empty().read(server.resolve("connections.conf")).read(DEPLOY.resolve(realm + ".conf"));
        ServerConfig config = ConfigParser.parse(settings, server, realm + ".conf");
        DefinitionLoader.Loaded loaded = DefinitionLoader.load(server.resolve("conf/server"), config);
        assertEquals(List.of(), loaded.problems(), realm);
        return loaded.definitions();
    }

    private static int stock(Path server, String file) throws Exception {
        String text = Files.readString(server.resolve("conf/server/defs").resolve(file));
        JSONObject o = new JSONObject(text);
        return o.getJSONArray(o.keys().next()).length();
    }

    private static String text(String s) {
        return s == null ? "" : s;
    }

    private static JSONArray item(ItemDef d) {
        JSONArray commands = new JSONArray();
        if (d.command() != null) {
            d.command().stream().filter(c -> c != null && !c.isBlank()).forEach(commands::put);
        }
        return new JSONArray(Arrays.asList(text(d.name()), commands, d.isStackable(), d.isMembersOnly(), d.isWearable(), d.defaultPrice(),
                d.requiredLevel(), d.requiredSkillIndex()));
    }

    private static JSONArray npc(NpcDef d) {
        return new JSONArray(Arrays.asList(text(d.name()), text(d.command1()), text(d.command2()), d.attack(), d.strength(), d.defense(),
                d.hits(), d.combatLevel(), d.attackable()));
    }

    private static JSONArray scenery(SceneryDef d) {
        return new JSONArray(Arrays.asList(text(d.name()), text(d.command1()), text(d.command2()), d.width(), d.height(), d.type(),
                text(d.description())));
    }

    private static JSONArray wall(BoundaryDef d) {
        return new JSONArray(Arrays.asList(text(d.name()), text(d.command1()), text(d.command2()), text(d.description())));
    }

    /** One kind's layers: Radium's first {@code stock} rows, then Kimchi's changed rows and its rows past them. */
    private static <T> void kind(StringBuilder out, String name, List<T> radium, List<T> kimchi, int stock,
            Function<T, JSONArray> row, List<String> differences) {
        out.append("  \"").append(name).append("\": {\n    \"radium\": [\n");
        List<String> lines = new ArrayList<>();
        for (int id = 0; id < stock; id++) {
            lines.add("      " + row.apply(radium.get(id)));
        }
        out.append(String.join(",\n", lines)).append("\n    ],\n    \"kimchi\": [\n");
        lines.clear();
        for (int id = 0; id < kimchi.size(); id++) {
            JSONArray k = row.apply(kimchi.get(id));
            if (id < stock) {
                JSONArray r = row.apply(radium.get(id));
                if (r.similar(k)) {
                    continue;
                }
                if (!r.getString(0).equals(k.getString(0))) {
                    differences.add(name + " " + id + ": " + r.getString(0) + " on Radium, " + k.getString(0) + " on Kimchi");
                }
            }
            lines.add("      [" + id + ", " + k + "]");
        }
        out.append(String.join(",\n", lines)).append("\n    ]\n  }");
    }

    @Test
    void the_languages_defs_are_each_realms() throws Exception {
        Path server = TestInputs.dir("world.upstreamServer");
        TestInputs.dir("world.upstreamServer", "conf/server");
        Definitions radium = load(server, "radium");
        Definitions kimchi = load(server, "kimchi");
        List<String> differences = new ArrayList<>();
        StringBuilder out = new StringBuilder("{\n");
        kind(out, "items", radium.items(), kimchi.items(), stock(server, "ItemDefs.json"), BotDefsTest::item, differences);
        out.append(",\n");
        kind(out, "npcs", radium.npcs(), kimchi.npcs(), stock(server, "NpcDefs.json"), BotDefsTest::npc, differences);
        out.append(",\n");
        kind(out, "scenery", radium.gameObjects(), kimchi.gameObjects(), STOCK_SCENERY, BotDefsTest::scenery, differences);
        out.append(",\n");
        kind(out, "walls", radium.doors(), kimchi.doors(), radium.doors().size(), BotDefsTest::wall, differences);
        out.append("\n}\n");
        assertEquals(List.of(), differences, "a stock def named apart by the realms: the language's constants name one id");
        String current = out.toString();
        boolean same = Files.isRegularFile(CHECKED_IN) && Files.readString(CHECKED_IN).equals(current);
        if (!same) {
            Files.createDirectories(Path.of("build"));
            Files.writeString(Path.of("build", "realms.json"), current);
        }
        assertTrue(same, "gamedata/realms.json is not the realms' defs: build/realms.json is");
    }
}
