package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfigException;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a world booted by a host that drives it (no {@link LiveCheck}) does with a setting this server does not support.
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class UnsupportedSettingsLiveTest {

    /** {@code monitor_ip} other than localhost, where upstream's offline monitor would probe it (Server.java:799-801): a boot line. */
    @Test
    void aMonitorAddressIsNamedUnsupportedAtBoot(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("monitor_ip", "192.0.2.1"))) {
            assertTrue(live.log().contains("monitor_ip is unsupported: this server has no offline monitor (Server.java:799-860) and never"
                    + " probes 192.0.2.1"), live.log());
        }
        try (LiveWorld live = LiveWorld.boot(dir.resolve("local"), "uranium.conf", Map.of())) {
            assertFalse(live.log().contains("monitor_ip"), live.log());
        }
    }

    /** {@code max_walking_speed} above 1 refuses any boot, with the line a live boot refuses it with. */
    @Test
    void aWalkingSpeedAboveOneRefusesTheBoot(@TempDir Path dir) {
        // Outside assertThrows, which would take the missing root's TestAbortedException for the wrong exception.
        TestWorld.dataRoot();
        ConfigException e = assertThrows(ConfigException.class, () -> LiveWorld.boot(dir, "uranium.conf", Map.of("max_walking_speed", "2")));
        assertEquals("max_walking_speed: 2 is unsupported: this server moves a player one tile a tick", e.getMessage());
    }
}
