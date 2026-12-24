import fastrsc.backbone.embed.EmbeddedDeployment;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The Java side of rust/daemon/tests/embedded_deployment.rs: {@code EmbeddedRun.java <data root> <log dir> <steps>
 * key=value...} starts an {@link EmbeddedDeployment} on the spec the arguments give, takes {@code steps} of the bus's
 * exchange, each a line {@code exchange <n>} and a line a world in number order of what it posted (hex), then prints
 * {@code rows <json>} and closes it.
 */
public class EmbeddedRun {
    public static void main(String[] args) throws Exception {
        EmbeddedDeployment.init(args[0], args[1]);
        int steps = Integer.parseInt(args[2]);
        Map<String, String> spec = new TreeMap<>();
        for (int i = 3; i < args.length; i++) {
            int at = args[i].indexOf('=');
            spec.put(args[i].substring(0, at), args[i].substring(at + 1));
        }
        try (EmbeddedDeployment d = EmbeddedDeployment.start(spec)) {
            StringBuilder worlds = new StringBuilder("worlds");
            for (int n : d.worlds()) {
                worlds.append(' ').append(n);
            }
            System.out.println(worlds);
            for (int s = 0; s < steps; s++) {
                System.out.println("exchange " + s);
                List<byte[]> posted = d.exchange();
                for (byte[] p : posted) {
                    System.out.println(HexFormat.of().formatHex(p));
                }
            }
            System.out.println("rows " + d.rows());
        }
        System.out.flush();
        System.exit(0);
    }
}
