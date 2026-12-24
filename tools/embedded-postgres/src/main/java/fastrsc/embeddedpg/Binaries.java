package fastrsc.embeddedpg;

import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;

/**
 * Where the embedded Postgres's programs are on this machine, for a test that is no JVM and starts its own server from
 * them: one server is started, which unpacks them where every other one finds them, asked for its directory and stopped.
 */
public final class Binaries {

    private Binaries() {
    }

    /** Writes the directory of {@code initdb} and {@code postgres} to the file {@code args[0]} names. */
    public static void main(String[] args) throws Exception {
        Path out = Path.of(args[0]);
        Path data = Files.createTempDirectory("fastrsc-pg-binaries");
        String bin;
        try (PostgresPort port = PostgresPort.take();
                EmbeddedPostgres server = port.start(EmbeddedPostgres.builder(), data.resolve("data"), "binaries");
                Connection c = server.getPostgresDatabase().getConnection();
                Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SELECT setting FROM pg_config WHERE name = 'BINDIR'")) {
            rs.next();
            bin = rs.getString(1);
        } finally {
            Files.deleteIfExists(data);
        }
        if (!Files.isExecutable(Path.of(bin, "initdb")) || !Files.isExecutable(Path.of(bin, "postgres"))) {
            throw new IllegalStateException("no initdb and postgres in " + bin);
        }
        Files.createDirectories(out.toAbsolutePath().getParent());
        Files.writeString(out, bin, StandardCharsets.UTF_8);
    }
}
