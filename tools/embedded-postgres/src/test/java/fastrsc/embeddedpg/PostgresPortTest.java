package fastrsc.embeddedpg;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** A server that answers on a port from another data directory than the one started there is refused. */
class PostgresPortTest {

    @Test
    void a_server_answering_from_another_data_directory_is_refused(@TempDir Path dir) throws Exception {
        try (PostgresPort port = PostgresPort.take();
                EmbeddedPostgres first = port.start(EmbeddedPostgres.builder(), dir.resolve("first"), "first")) {
            // As two JVMs given one port were: the second's server cannot bind it, and the first's answers.
            IllegalStateException refused = assertThrows(IllegalStateException.class,
                    () -> port.start(EmbeddedPostgres.builder(), dir.resolve("second"), "second"));
            assertTrue(refused.getMessage().contains("another server holds the port"), refused.getMessage());
            assertEquals(port.number(), first.getPort());
        }
    }
}
