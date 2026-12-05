package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** A live boot's overrides: files read as confs, then key=value arguments, the last to name a key winning. */
class MainTest {

    @Test
    void files_then_arguments_in_order(@TempDir Path dir) throws Exception {
        Path file = dir.resolve("live.conf");
        Files.writeString(file, "store_host: localhost:5432\nstore_database: live\nserver_port: 43594\nserver_port: 1 # the first line keeps it\n");
        Map<String, String> o = Main.overrides(List.of("--overrides", file.toString(), "server_port=43595", "world_number = 2"));
        assertEquals(Map.of("store_host", "localhost:5432", "store_database", "live", "server_port", "43595", "world_number", "2"), o);
    }

    @Test
    void an_argument_without_a_key_or_a_file_is_refused() {
        assertThrows(IllegalArgumentException.class, () -> Main.overrides(List.of("store_host")));
        assertThrows(IllegalArgumentException.class, () -> Main.overrides(List.of("=x")));
        assertThrows(IllegalArgumentException.class, () -> Main.overrides(List.of("--overrides")));
    }
}
