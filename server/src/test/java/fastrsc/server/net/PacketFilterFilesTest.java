package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The packet filter's two files (RSCPacketFilter.java:89-343): made when missing, rewritten by bans and mutes for good. */
class PacketFilterFilesTest {

    private long now = 1_000_000;
    private final List<String> lines = new ArrayList<>();

    private PacketFilter filter(Path root) {
        PacketFilter f = new PacketFilter(null, () -> now, () -> now, lines::add);
        f.load(root);
        return f;
    }

    @Test
    void missing_files_are_made_and_nothing_is_read(@TempDir Path root) throws Exception {
        filter(root);
        assertEquals("", Files.readString(root.resolve("ipbans.txt")));
        assertEquals("", Files.readString(root.resolve("ipmutes.txt")));
        assertTrue(lines.getFirst().startsWith("Created new IP bans file at "), lines.toString());
    }

    @Test
    void a_ban_for_good_is_appended_and_a_lift_takes_it_out(@TempDir Path root) throws Exception {
        Files.writeString(root.resolve("ipbans.txt"), "10.0.0.1\n");
        PacketFilter f = filter(root);
        assertTrue(f.isHostIpBanned("10.0.0.1"));
        f.ipBanHost("10.0.0.2", -1, "by ipban command");
        assertEquals("10.0.0.1\n10.0.0.2\n", Files.readString(root.resolve("ipbans.txt")));
        assertTrue(f.isHostIpBanned("10.0.0.2"));
        f.ipBanHost("10.0.0.1", 0, "by ipban command");
        assertEquals("10.0.0.2\n", Files.readString(root.resolve("ipbans.txt")));
        assertFalse(f.isHostIpBanned("10.0.0.1"));
        assertFalse(Files.exists(root.resolve("ipbans.temp")));
    }

    @Test
    void a_ban_for_good_of_a_host_banned_for_a_while_is_appended_so_a_reload_holds_it(@TempDir Path root) throws Exception {
        PacketFilter f = filter(root);
        f.ipBanHost("10.0.0.3", now + 60_000, "packets per second limit");
        assertTrue(f.isHostIpBanned("10.0.0.3"));
        // Upstream writes a ban for good only for a host not banned or banned with 0 (RSCPacketFilter.java:212), so its
        // reload lifts this one; here it is appended unless the file has it: a deliberate deviation (design §2, D-sanction-reach).
        f.ipBanHost("10.0.0.3", -1, "by ipban command");
        assertEquals("10.0.0.3\n", Files.readString(root.resolve("ipbans.txt")));
        f.ipBanHost("10.0.0.3", now + 60_000, "by ipban command");
        f.ipBanHost("10.0.0.3", -1, "by ipban command");
        assertEquals("10.0.0.3\n", Files.readString(root.resolve("ipbans.txt")), "once");
        now += 120_000;
        f.ipBanHost("10.0.0.7", now + 60_000, "by ipban command");
        f.reloadIpBans();
        assertTrue(f.isHostIpBanned("10.0.0.3"), "held for good once the file is read again");
        // Upstream's reload forgets the timed ban too (RSCPacketFilter.java:142-147); here it holds to its end:
        // a deliberate deviation (design §2, D-sanction-reach).
        assertTrue(f.isHostIpBanned("10.0.0.7"));
        f.ipMuteHost("10.0.0.7", now + 60_000, "by ipmute command");
        f.reloadIpMutes();
        assertTrue(f.isHostIpMuted("10.0.0.7"));
        // A host the operator takes off the file is lifted at the reload, as upstream's is.
        Files.writeString(root.resolve("ipbans.txt"), "");
        f.reloadIpBans();
        assertFalse(f.isHostIpBanned("10.0.0.3"));
    }

    @Test
    void loopback_is_never_banned_or_muted_but_a_listed_one_is(@TempDir Path root) throws Exception {
        Files.writeString(root.resolve("ipmutes.txt"), "127.0.0.1\n");
        PacketFilter f = filter(root);
        f.ipBanHost("127.0.0.1", -1, "by ipban command");
        f.ipMuteHost("127.0.0.1", -1, "by ipmute command");
        assertFalse(f.isHostIpBanned("127.0.0.1"));
        assertTrue(f.isHostIpMuted("127.0.0.1"), "a line of the file is read as it stands");
        assertEquals("127.0.0.1\n", Files.readString(root.resolve("ipmutes.txt")));
        assertTrue(lines.contains("Won't IP ban Afman 127.0.0.1, would have been banned permanently for by ipban command"), lines.toString());
    }

    @Test
    void mutes_follow_the_same_rules(@TempDir Path root) throws Exception {
        PacketFilter f = filter(root);
        f.ipMuteHost("10.0.0.4", -1, "by ipmute command");
        f.ipMuteHost("10.0.0.5", now + 1000, "by ipmute command");
        assertEquals("10.0.0.4\n", Files.readString(root.resolve("ipmutes.txt")));
        assertEquals(-1L, f.ipMutes().get("10.0.0.4"));
        assertTrue(f.isHostIpMuted("10.0.0.5"));
        now += 1001;
        assertFalse(f.isHostIpMuted("10.0.0.5"));
        f.ipMuteHost("10.0.0.4", 0, "by ipmute command");
        assertEquals("", Files.readString(root.resolve("ipmutes.txt")));
        assertFalse(f.isHostIpMuted("10.0.0.4"));
        f.addAdminHost("10.0.0.6");
        f.ipMuteHost("10.0.0.6", -1, "by ipmute command");
        assertFalse(f.isHostIpMuted("10.0.0.6"));
    }

    /**
     * Under public_clients_only no address that is not public is IP banned or muted, as 127.0.0.1 never is: only an
     * operator-local account's session has one. A public one is, and a lift of a ban held from before still goes through.
     * A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void under_public_clients_only_no_address_but_a_public_one_is_ip_sanctioned(@TempDir Path root) throws Exception {
        Files.writeString(root.resolve("ipbans.txt"), "10.0.0.1\n");
        PacketFilter f = filter(root);
        f.publicOnly = true;
        for (String host : new String[] {"10.0.0.9", "192.168.1.5", "0:0:0:0:0:0:0:1", "fd00:0:0:0:0:0:0:0"}) {
            f.ipBanHost(host, -1, "by ipban command");
            f.ipMuteHost(host, now + 60_000, "by ipmute command");
            assertFalse(f.isHostIpBanned(host), host);
            assertFalse(f.isHostIpMuted(host), host);
        }
        assertTrue(lines.contains("Won't IP ban 10.0.0.9, not a public address (public_clients_only), for by ipban command"),
                lines.toString());
        assertEquals("10.0.0.1\n", Files.readString(root.resolve("ipbans.txt")));
        f.ipBanHost("10.0.0.1", 0, "by ipban command");
        assertFalse(f.isHostIpBanned("10.0.0.1"), "a lift goes through");
        f.ipBanHost("5.6.7.8", -1, "by ipban command");
        assertTrue(f.isHostIpBanned("5.6.7.8"));
        f.publicOnly = false;
        f.ipBanHost("10.0.0.9", -1, "by ipban command");
        assertTrue(f.isHostIpBanned("10.0.0.9"), "upstream's: any host but 127.0.0.1");
    }

    /**
     * A ban or mute of an IPv6 address holds its /56, whatever form it is given in, so a holder's other /64s are held
     * with it; the file keeps the key, and a line in any form is read as its key. A deliberate deviation (design §2, D-ipv6-sanction-prefix).
     * And an address that names no host, or does not read, is never held: a deliberate deviation (design §2, D-related-addresses).
     */
    @Test
    void an_ipv6_hold_covers_its_56_and_an_address_naming_no_host_is_never_held(@TempDir Path root) throws Exception {
        Files.writeString(root.resolve("ipmutes.txt"), "2001:0db8:0001:0203::/64\n");
        PacketFilter f = filter(root);
        f.ipBanHost("2a01:4f8:1:2a00::17", -1, "by ipban command");
        assertEquals("2a01:4f8:1:2a00:0:0:0:0\n", Files.readString(root.resolve("ipbans.txt")));
        for (String host : new String[] {"2a01:4f8:1:2a00:0:0:0:0", "2a01:4f8:1:2aff:0:0:0:0", "[2a01:4f8:1:2a17::1]:43594"}) {
            assertTrue(f.isHostIpBanned(host), host);
        }
        assertFalse(f.isHostIpBanned("2a01:4f8:1:2b00:0:0:0:0"), "the next /56");
        assertTrue(f.ipBans().containsKey("2a01:4f8:1:2a42::9"), "a typed form finds the hold, as ::viewipban looks it up");
        assertTrue(f.isHostIpMuted("2001:db8:1:2ff:0:0:0:0"), "a line read as its key");
        assertEquals(-1L, f.ipMuteOf("2001:db8:1:200:0:0:0:0"));
        f.ipBanHost("2a01:4f8:1:2a99::", 0, "by ipban command");
        assertFalse(f.isHostIpBanned("2a01:4f8:1:2a00:0:0:0:0"), "a lift of any of its /64s lifts it");
        assertEquals("", Files.readString(root.resolve("ipbans.txt")));
        for (String host : new String[] {"0.0.0.0", "0:0:0:0:0:0:0:0", "not an address"}) {
            f.ipBanHost(host, -1, "by ipban command");
            assertFalse(f.isHostIpBanned(host), host);
        }
        assertTrue(lines.contains("Won't IP ban 0.0.0.0, an address that names no host, for by ipban command"), lines.toString());
        assertEquals("", Files.readString(root.resolve("ipbans.txt")));
        f.ipBanHost("10.1.2.3:43594", now + 1000, "by ipban command");
        assertTrue(f.isHostIpBanned("10.1.2.3"), "an IPv4 address with a port is held as the address");
    }
}
