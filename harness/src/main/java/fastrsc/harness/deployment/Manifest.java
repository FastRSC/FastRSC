package fastrsc.harness.deployment;

import fastrsc.harness.recording.Meta;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * A deployment's recording (record/replay §10.11): {@value #FILE}, beside one {@code .rrec} per world. The worlds step on
 * one tick axis in number order; each world's file is an ordinary recording of that world (its META boots it) with the
 * BUS records of what it posted, and the manifest holds what spans them: the bus, the realms, the worlds and their
 * files, and the deployment's rows once every world's SAVED was taken.
 *
 * @param rows table → {rows, sha256}, as the deployment contract's {@code rows()} gives them; empty before the end
 */
public record Manifest(String bus, List<String> realms, List<World> worlds, long ticks, Map<String, Table> rows, String label) {

    public static final String FILE = "deployment.json";
    public static final int FORMAT = 1;
    /** How every step runs, as the manifest states it for a reader. */
    public static final String ORDER = "per tick: every world's connects, inputs and closes, in world number order; every world's"
            + " tick, in number order; the bus: every world's flush in number order, then every world's catch-up in number order,"
            + " each on that world's game thread; every world's output and digest, in number order. Saved characters at the end,"
            + " world by world in number order, then the deployment's rows";

    /** One world: its number, name, realm and file (relative to the manifest), and its store's lanes. */
    public record World(int number, String name, String realm, String file, int storeLanes) {}

    public record Table(long rows, String sha256) {}

    public Manifest {
        realms = List.copyOf(realms);
        worlds = List.copyOf(worlds);
        rows = Map.copyOf(rows);
    }

    public static Manifest read(Path file) throws IOException {
        JsonNode j = Meta.JSON.readTree(Files.readString(file));
        if (j.path("format").asInt(-1) != FORMAT || !"fastrsc-deployment".equals(j.path("kind").asString(""))) {
            throw new IllegalArgumentException(file + " is not a deployment manifest of format " + FORMAT);
        }
        List<String> realms = new ArrayList<>();
        j.path("realms").values().forEach(r -> realms.add(r.asString()));
        List<World> worlds = new ArrayList<>();
        for (JsonNode w : j.path("worlds").values()) {
            worlds.add(new World(w.path("number").asInt(), w.path("name").asString(), w.path("realm").asString(),
                    w.path("file").asString(), w.path("storeLanes").asInt(4)));
        }
        return new Manifest(j.path("bus").asString("memory"), realms, worlds, j.path("ticks").asLong(), rows(j.path("rows")),
                j.path("label").asString(""));
    }

    /** {@code rows()}'s JSON, or a manifest's {@code rows}, by table. */
    public static Map<String, Table> rows(JsonNode rows) {
        Map<String, Table> out = new LinkedHashMap<>();
        for (Map.Entry<String, JsonNode> e : rows.properties()) {
            out.put(e.getKey(), new Table(e.getValue().path("rows").asLong(), e.getValue().path("sha256").asString()));
        }
        return out;
    }

    public static Map<String, Table> rows(String json) {
        return rows(Meta.JSON.readTree(json));
    }

    public void write(Path dir) throws IOException {
        ObjectNode j = Meta.JSON.createObjectNode();
        j.put("format", FORMAT);
        j.put("kind", "fastrsc-deployment");
        j.put("label", label);
        j.put("bus", bus);
        j.put("order", ORDER);
        ArrayNode rs = j.putArray("realms");
        realms.forEach(rs::add);
        ArrayNode ws = j.putArray("worlds");
        for (World w : worlds) {
            ObjectNode o = ws.addObject();
            o.put("number", w.number());
            o.put("name", w.name());
            o.put("realm", w.realm());
            o.put("file", w.file());
            o.put("storeLanes", w.storeLanes());
        }
        j.put("ticks", ticks);
        ObjectNode r = j.putObject("rows");
        for (Map.Entry<String, Table> e : new java.util.TreeMap<>(rows).entrySet()) {
            ObjectNode t = r.putObject(e.getKey());
            t.put("rows", e.getValue().rows());
            t.put("sha256", e.getValue().sha256());
        }
        Files.writeString(dir.resolve(FILE), Meta.JSON.writerWithDefaultPrettyPrinter().writeValueAsString(j));
    }

    /** The tables whose rows differ from {@code other}'s, as "table: n/m rows, sha a…/b…". */
    public static List<String> rowsDiffer(Map<String, Table> expected, Map<String, Table> actual) {
        List<String> out = new ArrayList<>();
        java.util.TreeSet<String> tables = new java.util.TreeSet<>(expected.keySet());
        tables.addAll(actual.keySet());
        for (String t : tables) {
            Table e = expected.get(t);
            Table a = actual.get(t);
            if (e == null || !e.equals(a)) {
                out.add(t + ": " + (e == null ? "absent" : e.rows() + " rows " + e.sha256().substring(0, 12)) + " / "
                        + (a == null ? "absent" : a.rows() + " rows " + a.sha256().substring(0, 12)));
            }
        }
        return out;
    }
}
