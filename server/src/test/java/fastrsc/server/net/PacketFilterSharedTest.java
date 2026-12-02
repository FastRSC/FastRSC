package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.persist.IpSanctionList;
import fastrsc.server.social.StaffOrder;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The packet filter of a deployment's world: what every world holds, as the store has it, in the two files' place, the
 * store's list under upstream's tests of when a ban for good is written and a lift taken out (RSCPacketFilter.java:212,
 * :228), and every ban and mute, a staff command's or the filter's own over a limit, handed on to the other worlds with
 * its end, which each holds as it is. A deliberate deviation (design §2, D-ip-sanctions-shared).
 */
class PacketFilterSharedTest {

    /** A world: its filter, its game clock, and what it hands the deployment. */
    private static final class World implements PacketFilter.Shared {
        long now;
        final List<StaffOrder> sent = new ArrayList<>();
        final List<String> lines = new ArrayList<>();
        final PacketFilter filter;

        World(ServerConfig config, long now, IpSanctionList.Held bans, IpSanctionList.Held mutes) {
            this.now = now;
            filter = new PacketFilter(config, () -> this.now, () -> this.now, lines::add);
            filter.loadShared(bans, mutes, this);
        }

        World(long now, List<String> bans, List<String> mutes) {
            this(null, now, forGood(bans), forGood(mutes));
        }

        @Override
        public void changed(StaffOrder.IpSanctioned o) {
            sent.add(o);
        }

        @Override
        public void told(StaffOrder o) {
            sent.add(o);
        }

        /** The store's holds, by kind and host ("ban 10.0.0.1"), which no world has been told of. */
        final Map<String, Long> store = new LinkedHashMap<>();

        @Override
        public java.util.concurrent.CompletableFuture<Long> stored(boolean mute, String host) {
            return java.util.concurrent.CompletableFuture.completedFuture(store.getOrDefault((mute ? "mute " : "ban ") + host, 0L));
        }

        /** Hands what this world sent to {@code other}, as its tick boundary applies it. */
        void deliver(World other) {
            for (StaffOrder o : sent) {
                switch (o) {
                    case StaffOrder.IpSanctioned i -> other.filter.sanctionedElsewhere(i);
                    case StaffOrder.IpSanctionsCleared c -> other.filter.clearedElsewhere(c);
                    case StaffOrder.IpSanctionsReloaded r -> other.filter.reloadedElsewhere(r);
                    default -> throw new AssertionError(o);
                }
            }
            sent.clear();
        }
    }

    /** The store's answer for hosts banned for good and listed. */
    private static IpSanctionList.Held forGood(List<String> hosts) {
        Map<String, Long> held = new LinkedHashMap<>();
        hosts.forEach(h -> held.put(h, -1L));
        return new IpSanctionList.Held(held, hosts, 0);
    }

    @Test
    void the_stores_list_is_read_in_the_files_place_and_every_staff_change_is_handed_on() {
        World one = new World(1_000_000, List.of("10.0.0.1"), List.of("10.0.0.9"));
        // Another world on the same wall clock, its tick started a little later.
        World two = new World(1_000_300, List.of("10.0.0.1"), List.of("10.0.0.9"));
        assertTrue(one.filter.isHostIpBanned("10.0.0.1"));
        assertTrue(one.filter.isHostIpMuted("10.0.0.9"));
        assertEquals(List.of("Loaded 1 banned IPs.", "Loaded 1 muted IPs."), one.lines);

        one.filter.ipBanHost("10.0.0.2", -1, "by ipban command");
        one.filter.ipBanHost("10.0.0.3", one.now + 60_000, "by ipban command");
        one.filter.ipMuteHost("10.0.0.4", -1, "by ipmute command");
        assertEquals(List.of(new StaffOrder.IpSanctioned(false, "10.0.0.2", -1, StaffOrder.Listed.ADDED, 0, 0),
                new StaffOrder.IpSanctioned(false, "10.0.0.3", 1_060_000, StaffOrder.Listed.UNTOUCHED, 0, 0),
                new StaffOrder.IpSanctioned(true, "10.0.0.4", -1, StaffOrder.Listed.ADDED, 0, 0)), one.sent);
        one.deliver(two);
        assertEquals(Map.of("10.0.0.1", -1L, "10.0.0.2", -1L, "10.0.0.3", 1_060_000L), two.filter.ipBans(),
                "a ban for a while ends on the other world when it ends on the world that made it");
        assertEquals(Map.of("10.0.0.9", -1L, "10.0.0.4", -1L), two.filter.ipMutes());

        // Upstream writes a ban for good only for a host not banned (RSCPacketFilter.java:212), so its reload lifts one
        // banned for a while first; here it is listed too, and held for good once the list is read again, on every world:
        // a deliberate deviation (design §2, D-sanction-reach).
        two.filter.ipBanHost("10.0.0.3", -1, "by ipban command");
        assertEquals(List.of(new StaffOrder.IpSanctioned(false, "10.0.0.3", -1, StaffOrder.Listed.ADDED, 0, 0)), two.sent);
        two.deliver(one);
        assertEquals(-1L, one.filter.ipBans().get("10.0.0.3"));
        one.filter.reloadIpBans();
        one.deliver(two);
        assertEquals(Map.of("10.0.0.1", -1L, "10.0.0.2", -1L, "10.0.0.3", -1L), one.filter.ipBans());
        assertEquals(one.filter.ipBans(), two.filter.ipBans());
        two.filter.ipBanHost("10.0.0.3", 0, "by ipban command");
        two.deliver(one);

        // A lift made on one world lifts it on the other, and leaves both copies of the list.
        two.filter.ipBanHost("10.0.0.1", 0, "by ipban command");
        assertEquals(List.of(new StaffOrder.IpSanctioned(false, "10.0.0.1", 0, StaffOrder.Listed.REMOVED, 0, 0)), two.sent);
        two.deliver(one);
        assertFalse(one.filter.isHostIpBanned("10.0.0.1"));
        one.filter.reloadIpBans();
        assertFalse(one.filter.isHostIpBanned("10.0.0.1"), "out of the list too");
        one.sent.clear();

        // clearAllIpBans forgets in memory on every world and leaves the list, which a reload reads again.
        assertEquals(1, one.filter.clearAllIpBans());
        one.deliver(two);
        assertEquals(Map.of(), two.filter.ipBans());
        two.filter.reloadIpBans();
        two.deliver(one);
        assertEquals(Map.of("10.0.0.2", -1L), one.filter.ipBans());
        assertEquals(2, two.filter.clearAllIpMutes());
        two.deliver(one);
        assertEquals(Map.of(), one.filter.ipMutes());
        one.filter.reloadIpMutes();
        one.deliver(two);
        assertEquals(Map.of("10.0.0.9", -1L, "10.0.0.4", -1L), two.filter.ipMutes());
    }

    @Test
    void a_booting_world_holds_what_the_store_holds_a_ban_for_a_while_until_its_end_and_a_reload_reads_the_list() {
        Map<String, Long> held = new LinkedHashMap<>();
        held.put("10.0.0.1", -1L);
        held.put("10.0.0.3", 7_090_000L);
        held.put("10.0.0.6", -1L);
        // 10.0.0.6 is held for good and off the list, as a store before V19 could hold one banned for good over a ban for
        // a while (RSCPacketFilter.java:212).
        World late = new World(null, 7_000_000, new IpSanctionList.Held(held, List.of("10.0.0.1"), 0),
                new IpSanctionList.Held(Map.of("10.0.0.4", 7_030_000L), List.of(), 0));
        assertEquals(Map.of("10.0.0.1", -1L, "10.0.0.3", 7_090_000L, "10.0.0.6", -1L), late.filter.ipBans());
        assertEquals(Map.of("10.0.0.4", 7_030_000L), late.filter.ipMutes());
        assertEquals(List.of("Loaded 3 banned IPs.", "Loaded 1 muted IPs."), late.lines);
        late.now += 90_000;
        assertTrue(late.filter.isHostIpBanned("10.0.0.3"), "to its last millisecond");
        late.now += 1;
        assertFalse(late.filter.isHostIpBanned("10.0.0.3"));
        // The holds for good made the list's, the timed one kept: a deliberate deviation (design §2, D-sanction-reach).
        late.filter.reloadIpBans();
        assertEquals(Map.of("10.0.0.1", -1L, "10.0.0.3", 7_090_000L), late.filter.ipBans());
    }

    /**
     * A staff command's reach reads the later of the world's hold and the store's: one the store has before the world is
     * told, and one the world made before the store has it, a deliberate deviation (design §2, D-sanction-reach).
     */
    @Test
    void the_reach_reads_the_later_of_the_worlds_hold_and_the_stores() {
        World one = new World(1_000_000, List.of(), List.of());
        one.store.put("ban 10.0.0.2", -1L);
        assertEquals(-1L, one.filter.heldForReach(false, "10.0.0.2").join());
        assertFalse(one.filter.isHostIpBanned("10.0.0.2"), "the world not told");
        one.filter.ipMuteHost("10.0.0.3", 1_000_000 + 60_000, "by ipmute command");
        one.store.put("mute 10.0.0.3", 1_000_000 + 30_000L);
        assertEquals(1_000_000 + 60_000L, one.filter.heldForReach(true, "10.0.0.3").join());
        assertEquals(0L, one.filter.heldForReach(true, "10.0.0.4").join());
    }

    /** A reload on one world keeps every world's timed holds, as the store keeps them: a deliberate deviation (design §2, D-sanction-reach). */
    @Test
    void a_reload_keeps_the_timed_holds_on_every_world() {
        World one = new World(1_000_000, List.of("10.0.0.1"), List.of("10.0.0.9"));
        World two = new World(1_000_300, List.of("10.0.0.1"), List.of("10.0.0.9"));
        one.filter.ipBanHost("10.0.0.2", one.now + 30L * 86_400_000L, "by ipban command");
        one.filter.ipMuteHost("10.0.0.3", one.now + 30L * 86_400_000L, "by ipmute command");
        one.deliver(two);
        two.filter.reloadIpBans();
        two.filter.reloadIpMutes();
        two.deliver(one);
        for (World w : List.of(one, two)) {
            assertEquals(Map.of("10.0.0.1", -1L, "10.0.0.2", 1_000_000 + 30L * 86_400_000L), w.filter.ipBans());
            assertEquals(Map.of("10.0.0.9", -1L, "10.0.0.3", 1_000_000 + 30L * 86_400_000L), w.filter.ipMutes());
        }
    }

    @Test
    void a_ban_of_the_filters_own_over_a_limit_is_handed_on_as_a_staff_commands_is(@TempDir Path root) {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty(), root, "shared");
        World one = new World(config, 1_000_000, forGood(List.of()), forGood(List.of()));
        World two = new World(config, 1_000_300, forGood(List.of()), forGood(List.of()));
        one.filter.maxConnectionsPerSecond = () -> 1;
        assertTrue(one.filter.shouldAllowConnection(PacketFilterBoundsTest.connection(1), "10.0.0.8", true));
        assertFalse(one.filter.shouldAllowConnection(PacketFilterBoundsTest.connection(2), "10.0.0.8", true));
        long flood = config.game().networkFloodIpBanMinutes() * 60_000L;
        assertEquals(List.of(new StaffOrder.IpSanctioned(false, "10.0.0.8", 1_000_000 + flood, StaffOrder.Listed.UNTOUCHED, 0, 0)), one.sent);
        one.deliver(two);
        assertEquals(Map.of("10.0.0.8", 1_000_000 + flood), two.filter.ipBans());
        assertFalse(two.filter.shouldAllowConnection(PacketFilterBoundsTest.connection(3), "10.0.0.8", true));
    }

    /**
     * The store's version of a kind orders its changes by their commits: a world takes a change, a clear or a reload only
     * past the last version of its kind it holds, from its load on, so every world ends at the kind's latest change,
     * whatever reached it first; the two kinds count apart, and an order with no version, an older jar's, is applied as
     * it comes. A deliberate deviation (design §2, D-ip-sanctions-shared).
     */
    @Test
    void a_world_takes_a_kinds_change_only_past_the_last_version_it_holds() {
        World w = new World(null, 1_000_000, new IpSanctionList.Held(Map.of(), List.of(), 5), new IpSanctionList.Held(Map.of(), List.of(), 0));
        PacketFilter f = w.filter;
        assertFalse(f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.1", -1, StaffOrder.Listed.ADDED, 5, 1)), "its load had it");
        assertEquals(Map.of(), f.ipBans());
        assertTrue(f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.1", -1, StaffOrder.Listed.ADDED, 6, 1)));
        assertFalse(f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.1", -1, StaffOrder.Listed.ADDED, 6, 1)), "twice");
        assertTrue(f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.1", 0, StaffOrder.Listed.REMOVED, 8, 2)));
        assertFalse(f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.1", 1_060_000, StaffOrder.Listed.UNTOUCHED, 7, 1)),
                "a ban committed before the lift, reaching this world after it");
        assertEquals(Map.of(), f.ipBans(), "the lift, the later commit, holds");

        f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.2", 1_060_000, StaffOrder.Listed.UNTOUCHED, 10, 1));
        f.clearedElsewhere(new StaffOrder.IpSanctionsCleared(false, 9));
        assertEquals(Map.of("10.0.0.2", 1_060_000L), f.ipBans(), "a clear committed before the ban leaves it");
        f.clearedElsewhere(new StaffOrder.IpSanctionsCleared(false, 11));
        assertEquals(Map.of(), f.ipBans(), "a clear committed after it clears it");
        f.reloadedElsewhere(new StaffOrder.IpSanctionsReloaded(false, 11));
        f.sanctionedElsewhere(new StaffOrder.IpSanctioned(false, "10.0.0.3", 1_060_000, StaffOrder.Listed.UNTOUCHED, 0, 0));
        assertEquals(Map.of("10.0.0.3", 1_060_000L), f.ipBans(), "an older jar's, with no version, as it comes");

        assertTrue(f.sanctionedElsewhere(new StaffOrder.IpSanctioned(true, "10.0.0.4", -1, StaffOrder.Listed.ADDED, 1, 2)), "mutes count apart");
        assertEquals(Map.of("10.0.0.4", -1L), f.ipMutes());
    }

    @Test
    void an_admins_host_and_loopback_are_refused_where_the_command_runs_and_nothing_is_handed_on() {
        World one = new World(1_000_000, List.of(), List.of());
        one.filter.addAdminHost("10.0.0.7");
        one.filter.ipBanHost("10.0.0.7", -1, "by ipban command");
        one.filter.ipMuteHost("127.0.0.1", -1, "by ipmute command");
        assertEquals(List.of(), one.sent);
        assertEquals(Map.of(), one.filter.ipBans());
    }
}
