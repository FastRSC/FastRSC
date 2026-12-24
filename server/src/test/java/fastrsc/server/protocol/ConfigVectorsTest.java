package fastrsc.server.protocol;

import fastrsc.server.TestWorld;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The vectors the Rust protocol layer's configs are held to ({@code rust/server/tests/protocol.rs}), in
 * {@code configs.tsv}: for each realm conf of the data root its client flags, whether its settings are authentic, its
 * steps a frame, and its server configs frame with and without the pride month, under {@link ProtocolVectors}' key.
 */
class ConfigVectorsTest {

    private static final HexFormat HEX = HexFormat.of();

    @Test
    void configs() throws IOException {
        Path root = TestWorld.dataRoot();
        StringBuilder out = new StringBuilder();
        for (String conf : new String[] {"default.conf", "uranium.conf", "rsccabbage.conf", "rsccoleslaw.conf", "authentic-live.conf"}) {
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(conf))
                    .override(Map.of()), root, conf);
            out.append("flags\t").append(conf).append('\t').append(ClientFlags.json(config)).append('\n');
            out.append("authentic\t").append(conf).append('\t').append(ClientFlags.authenticSettings(config)).append('\n');
            out.append("steps\t").append(conf).append('\t').append(ServerConfigs.stepsPerFrame(config)).append('\n');
            for (boolean pride : new boolean[] {false, true}) {
                out.append("frame\t").append(conf).append('\t').append(pride).append('\t')
                        .append(HEX.formatHex(ServerConfigs.frame(config, pride, ProtocolVectors.EXPONENT, ProtocolVectors.MODULUS))).append('\n');
            }
        }
        ProtocolVectors.check("configs.tsv", out);
    }
}
