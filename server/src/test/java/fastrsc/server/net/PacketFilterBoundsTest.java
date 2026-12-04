package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What the packet filter holds per connection and per host stays bounded by what is open and recent: a connection's
 * packet times go with it, and the hosts whose attempts aged out are forgotten, with every limit answering as before.
 */
class PacketFilterBoundsTest {

    private long now = 1_000_000;

    private PacketFilter filter(Path root) {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty(), root, "bounds");
        PacketFilter f = new PacketFilter(config, () -> now, () -> now, line -> {});
        f.load(root);
        return f;
    }

    static Connection connection(int ordinal) {
        return new Connection() {
            public int ordinal() {
                return ordinal;
            }

            public int clientPort() {
                return 40000 + ordinal;
            }

            public String hostAddress() {
                return "10.1." + (ordinal >> 8 & 0xFF) + "." + (ordinal & 0xFF);
            }

            @Override
            public long acceptedNanos() {
                return 0;
            }

            public long bytesHandled() {
                return 0;
            }

            public boolean closed() {
                return false;
            }

            public void write(byte[] bytes) {}

            public long bytesWritten() {
                return 0;
            }

            public boolean closing() {
                return false;
            }

            public void close() {}

            public void closeAfterWrites() {}

            public void joined(boolean joined) {}

            public void authentic(fastrsc.server.protocol.Isaac in, fastrsc.server.net.FrameReader.OpcodeCheck check) {}

            public void plain(fastrsc.server.net.FrameReader.Framing framing) {}

            public FrameDecoder.Client client() {
                return FrameDecoder.Client.UNKNOWN;
            }
        };
    }

    /** A config request's connection, closed: its packet time is not kept (upstream keeps it, RSCPacketFilter.java:449-458). */
    @Test
    void a_closed_connections_packet_times_go_with_it(@TempDir Path root) {
        PacketFilter f = filter(root);
        for (int i = 0; i < 1000; i++) {
            Connection c = connection(i);
            assertTrue(f.admit(c, c.hostAddress()));
            assertTrue(f.shouldAllowPacket(c, c.hostAddress(), false));
            f.removeConnection(c, c.hostAddress());
        }
        assertEquals(0, f.connectionsHeld());
    }

    @Test
    void hosts_whose_attempts_aged_out_are_forgotten_and_the_limits_answer_as_before(@TempDir Path root) {
        PacketFilter f = filter(root);
        for (int i = 0; i < 1000; i++) {
            Connection c = connection(i);
            f.admit(c, c.hostAddress());
            f.shouldAllowLogin(c.hostAddress(), true);
            f.removeConnection(c, c.hostAddress());
        }
        f.addPasswordAttempt("10.2.0.1");
        f.addLoggedInPlayer("10.2.0.2", 7L);
        f.removeLoggedInPlayer("10.2.0.2", 7L);
        assertEquals(1002, f.hostsHeld());
        f.sweep();
        assertEquals(1002 - 1, f.hostsHeld(), "within the second every attempt is held; the empty logged-in set is not");
        now += 1000;
        f.sweep();
        assertEquals(1, f.hostsHeld(), "the password guess is held for five minutes");
        assertEquals(1, f.passwordAttempts("10.2.0.1"));
        now += 5 * 60 * 1000;
        f.sweep();
        assertEquals(0, f.hostsHeld());
        assertEquals(0, f.connectionsPerSecond("10.1.0.1"));
        assertEquals(0, f.passwordAttempts("10.2.0.1"));
        assertEquals(0, f.playersCount("10.2.0.2"));
        assertTrue(f.shouldAllowLogin("10.1.0.1", true));
        assertFalse(f.isHostIpBanned("10.1.0.1"));
    }
}
