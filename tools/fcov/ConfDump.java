import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.lang.reflect.RecordComponent;
import java.nio.file.Path;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;

/**
 * ConfDump <name>=<conf file>...: each conf as the world parses it ({@link ConfigParser}), every scalar setting under
 * its component's name lowercased without underscores (how the facade's {@code ServerConfiguration} matches upstream's
 * field names), as one JSON object per conf name. Run as {@code java -cp <world classes> ConfDump.java ...}.
 */
public final class ConfDump {

    public static void main(String[] args) throws Exception {
        StringBuilder out = new StringBuilder("{");
        for (int i = 0; i < args.length; i++) {
            String[] nf = args[i].split("=", 2);
            Path file = Path.of(nf[1]);
            ServerConfig c = ConfigParser.parse(ConfSettings.empty().read(file), file.getParent(), file.getFileName().toString());
            Map<String, Object> values = new TreeMap<>();
            collect(c, values);
            out.append(i == 0 ? "" : ",").append("\n\"").append(nf[0]).append("\": {");
            boolean first = true;
            for (Map.Entry<String, Object> e : values.entrySet()) {
                Object v = e.getValue();
                String json = v instanceof Boolean || v instanceof Number ? v.toString()
                        : v == null ? "null" : "\"" + v.toString().replace("\\", "\\\\").replace("\"", "\\\"") + "\"";
                out.append(first ? "" : ",").append("\n  \"").append(e.getKey()).append("\": ").append(json);
                first = false;
            }
            out.append("}");
        }
        System.out.println(out.append("\n}"));
    }

    private static void collect(Record r, Map<String, Object> out) throws ReflectiveOperationException {
        for (RecordComponent rc : r.getClass().getRecordComponents()) {
            Object v = rc.getAccessor().invoke(r);
            if (v instanceof Record nested) {
                collect(nested, out);
            } else if (v == null || v instanceof Boolean || v instanceof Number || v instanceof String || v instanceof Enum) {
                out.put(rc.getName().replace("_", "").toLowerCase(Locale.ROOT), v);
            }
        }
    }
}
