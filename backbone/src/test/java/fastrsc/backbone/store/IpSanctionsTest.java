package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.social.Wire;
import fastrsc.server.persist.IpSanctionList;
import fastrsc.server.social.StaffOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The deployment's IP bans and mutes in its store, where upstream keeps a world's in its memory and two files of its
 * working directory (RSCPacketFilter.java:94-140): a deliberate deviation (design §2, D-ip-sanctions-shared). What every
 * world holds, for good or until an end in game time, the list kept for good under upstream's two tests, the clear and
 * the reload, and each host of a data root's files taken into it once, the files left as they are. Every change of a kind
 * bumps the kind's version and goes to every world with it, so the worlds apply the kind's changes in their commits' order.
 */
class IpSanctionsTest {

    private static final int WORLD = 1;

    /** The orders every world has been sent since the last call, as {@code reader} receives them. */
    private static List<StaffOrder> sent(Endpoint reader) {
        List<StaffOrder> out = new ArrayList<>();
        for (Endpoint.Delivery d : reader.arrived()) {
            if (d instanceof Endpoint.Delivery.Received r && r.message().kind() == Wire.STAFF) {
                out.add(Wire.staff(r.message().body()).order());
            }
        }
        return out;
    }

    /** A game time, any: the store keeps ends as they are given, apart from its own clock. */
    private static final long NOW = 1_794_618_000_123L;

    private static StaffOrder.IpSanctioned ban(String host, long until, StaffOrder.Listed list) {
        return new StaffOrder.IpSanctioned(false, host, until, list, 0, 0);
    }

    @Test
    void the_store_holds_what_every_world_holds_and_keeps_the_list_for_the_reloads() throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = bus.join(2, 1);
        try (Database db = Pg.open(Pg.fresh(), "ip sanctions"); IpSanctions store = new IpSanctions(db, bus.join(WORLD, 1), WORLD)) {
            assertEquals(new IpSanctionList.Held(Map.of(), List.of(), 0), store.held(false, NOW));
            store.change(ban("10.0.0.2", -1, StaffOrder.Listed.ADDED));
            store.change(ban("10.0.0.1", -1, StaffOrder.Listed.ADDED));
            store.change(new StaffOrder.IpSanctioned(true, "10.0.0.1", -1, StaffOrder.Listed.ADDED, 0, 0));
            store.change(ban("10.0.0.9", -1, StaffOrder.Listed.ADDED));
            store.change(ban("10.0.0.9", 0, StaffOrder.Listed.REMOVED));
            store.change(ban("10.0.0.3", NOW + 60_000, StaffOrder.Listed.UNTOUCHED));
            // A ban for good of a host banned for a while is held for good and listed, where upstream leaves it off the file
            // (RSCPacketFilter.java:212), even where the world's copy of the list said it was listed already, and the order
            // sent says so: a deliberate deviation (design §2, D-sanction-reach).
            store.change(ban("10.0.0.4", NOW + 60_000, StaffOrder.Listed.UNTOUCHED));
            store.change(ban("10.0.0.4", -1, StaffOrder.Listed.UNTOUCHED)).join();
            IpSanctionList.Held bans = store.held(false, NOW);
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.4"), bans.list());
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4"), List.copyOf(bans.held().keySet()));
            assertEquals(-1L, bans.held().get("10.0.0.2"));
            assertEquals(-1L, bans.held().get("10.0.0.4"));
            assertEquals(NOW + 60_000, bans.held().get("10.0.0.3"), "its end to the millisecond");
            // The reach's read of one host, a deliberate deviation (design §2, D-sanction-reach).
            assertEquals(List.of(-1L, NOW + 60_000, 0L, -1L), List.of(store.stored(false, "10.0.0.2").join(), store.stored(false, "10.0.0.3").join(),
                    store.stored(false, "10.0.0.9").join(), store.stored(true, "10.0.0.1").join()));
            assertEquals(new IpSanctionList.Held(Map.of("10.0.0.1", -1L), List.of("10.0.0.1"), 1), store.held(true, NOW));
            assertEquals(7, bans.version(), "seven changes of the bans");
            List<StaffOrder> orders = sent(reader);
            assertEquals(new StaffOrder.IpSanctioned(false, "10.0.0.4", -1, StaffOrder.Listed.ADDED, 7, WORLD), orders.get(7), "listed by the store");
            assertEquals(new StaffOrder.IpSanctioned(false, "10.0.0.2", -1, StaffOrder.Listed.ADDED, 1, WORLD), orders.getFirst(),
                    "each change goes to every world with its version and its world");
            assertEquals(new StaffOrder.IpSanctioned(true, "10.0.0.1", -1, StaffOrder.Listed.ADDED, 1, WORLD), orders.get(2), "the mutes count apart");
            assertEquals(List.of(1L, 2L, 3L, 4L, 5L, 6L, 7L), orders.stream().filter(o -> !((StaffOrder.IpSanctioned) o).mute())
                    .map(o -> ((StaffOrder.IpSanctioned) o).version()).toList(), "in the order made");

            // A ban held to its end's millisecond, as the filter reads it, and dropped once past it as a world boots.
            assertEquals(NOW + 60_000, store.held(false, NOW + 60_000).held().get("10.0.0.3"));
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.4"), List.copyOf(store.held(false, NOW + 60_001).held().keySet()));
            assertEquals(List.of("0"), db.idempotent(c -> {
                try (Statement st = c.createStatement(); var rs = st.executeQuery("SELECT count(*) FROM ip_sanctions WHERE host = '10.0.0.3'")) {
                    rs.next();
                    return List.of(rs.getString(1));
                }
            }));

            // clearAllIpBans holds none and keeps the list; reloadIpBans holds the list for good and keeps the timed holds,
            // a listed host's made for good, the mutes untouched: a deliberate deviation (design §2, D-sanction-reach).
            store.cleared(false).join();
            assertEquals(new IpSanctionList.Held(Map.of(), List.of("10.0.0.1", "10.0.0.2", "10.0.0.4"), 8), store.held(false, NOW));
            store.change(ban("10.0.0.5", NOW + 30_000, StaffOrder.Listed.UNTOUCHED));
            store.change(ban("10.0.0.1", NOW + 30_000, StaffOrder.Listed.UNTOUCHED));
            store.reloaded(false).join();
            assertEquals(new IpSanctionList.Held(Map.of("10.0.0.1", -1L, "10.0.0.2", -1L, "10.0.0.4", -1L, "10.0.0.5", NOW + 30_000),
                    List.of("10.0.0.1", "10.0.0.2", "10.0.0.4"), 11),
                    store.held(false, NOW));
            assertEquals(new IpSanctionList.Held(Map.of("10.0.0.1", -1L), List.of("10.0.0.1"), 1), store.held(true, NOW));
            assertEquals(List.of(new StaffOrder.IpSanctionsCleared(false, 8),
                    new StaffOrder.IpSanctioned(false, "10.0.0.5", NOW + 30_000, StaffOrder.Listed.UNTOUCHED, 9, WORLD),
                    new StaffOrder.IpSanctioned(false, "10.0.0.1", NOW + 30_000, StaffOrder.Listed.UNTOUCHED, 10, WORLD),
                    new StaffOrder.IpSanctionsReloaded(false, 11)), sent(reader), "a clear and a reload take the kind's version too");
        }
    }

    /**
     * A change whose commit fails reaches no world: on a bus outside the database its order is posted once the commit is
     * answered ({@link Endpoint#postWithin}), not as the transaction writes it. The commit fails here on a check that
     * waits for it, as a deferred constraint does.
     */
    @Test
    void a_change_whose_commit_fails_reaches_no_world() throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = bus.join(2, 1);
        String url = Pg.fresh();
        try (Database db = Pg.open(url, "ip sanctions failing"); IpSanctions store = new IpSanctions(db, bus.join(WORLD, 1), WORLD)) {
            Pg.exec(url, "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$");
            Pg.exec(url, "CREATE CONSTRAINT TRIGGER refuse AFTER INSERT OR UPDATE ON ip_sanctions DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW EXECUTE FUNCTION refuse()");

            assertThrows(java.util.concurrent.CompletionException.class, store.change(ban("10.0.0.2", -1, StaffOrder.Listed.ADDED))::join);

            assertEquals(new IpSanctionList.Held(Map.of(), List.of(), 0), store.held(false, NOW), "nothing held");
            assertEquals(List.of(), sent(reader), "no world told");
        }
    }

    @Test
    void each_host_of_a_data_roots_files_is_taken_once_and_the_files_are_left(@TempDir Path root) throws Exception {
        MemoryBus bus = new MemoryBus(Endpoint.Mode.LIVE);
        Endpoint reader = bus.join(2, 1);
        try (Database db = Pg.open(Pg.fresh(), "ip sanctions"); IpSanctions store = new IpSanctions(db, bus.join(WORLD, 1), WORLD)) {
            store.change(ban("10.0.0.2", -1, StaffOrder.Listed.ADDED));
            store.change(ban("10.0.0.1", -1, StaffOrder.Listed.ADDED)).join();
            sent(reader);

            // No file, or an empty one: nothing taken, nothing said, nothing made.
            List<String> lines = new ArrayList<>();
            store.importFiles(root, lines::add);
            Files.writeString(root.resolve("ipmutes.txt"), "");
            store.importFiles(root, lines::add);
            assertEquals(List.of(), lines);
            assertEquals(List.of("ipmutes.txt"), Files.list(root).map(p -> p.getFileName().toString()).toList());

            String file = "10.0.0.2\n 10.0.0.3 \n\n10.0.0.4\n10.0.0.3\n";
            Files.writeString(root.resolve("ipbans.txt"), file);
            store.importFiles(root, lines::add);
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4"), store.held(false, NOW).list());
            assertEquals(Map.of("10.0.0.1", -1L, "10.0.0.2", -1L, "10.0.0.3", -1L, "10.0.0.4", -1L), store.held(false, NOW).held());
            assertEquals(1, lines.size(), lines.toString());
            assertTrue(lines.getFirst().startsWith("Took the 3 IP bans of ") && lines.getFirst().endsWith(" not taken before into the"
                    + " deployment's store, 2 of them new to it; the file is left as it is"), lines.toString());
            assertEquals(List.of(new StaffOrder.IpSanctioned(false, "10.0.0.3", -1, StaffOrder.Listed.ADDED, 3, WORLD),
                    new StaffOrder.IpSanctioned(false, "10.0.0.4", -1, StaffOrder.Listed.ADDED, 4, WORLD)), sent(reader),
                    "what every world is told, as changes of the kind");
            assertEquals(file, Files.readString(root.resolve("ipbans.txt")), "the operator's file is not rewritten");

            // A host lifted since stays lifted at the next boot, the file edited or not; a host new to the file is taken.
            store.change(ban("10.0.0.3", 0, StaffOrder.Listed.REMOVED)).join();
            store.importFiles(root, lines::add);
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.4"), store.held(false, NOW).list());
            assertEquals(1, lines.size(), lines.toString());
            Files.writeString(root.resolve("ipbans.txt"), file + "10.0.0.5\n");
            store.importFiles(root, lines::add);
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.4", "10.0.0.5"), store.held(false, NOW).list());
            assertEquals(List.of("10.0.0.1", "10.0.0.2", "10.0.0.4", "10.0.0.5"), List.copyOf(store.held(false, NOW).held().keySet()));
            assertEquals(2, lines.size(), lines.toString());
            assertTrue(lines.getLast().startsWith("Took the 1 IP ban of "), lines.toString());
            assertEquals(List.of(new StaffOrder.IpSanctioned(false, "10.0.0.3", 0, StaffOrder.Listed.REMOVED, 5, WORLD),
                    new StaffOrder.IpSanctioned(false, "10.0.0.5", -1, StaffOrder.Listed.ADDED, 6, WORLD)), sent(reader));
        }
    }
}
