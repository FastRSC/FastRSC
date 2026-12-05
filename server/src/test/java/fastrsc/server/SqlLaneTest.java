package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.event.EventStore;
import fastrsc.server.event.GameEvent;
import fastrsc.server.event.WorldEvent;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.NewCharacter;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import org.junit.jupiter.api.Test;

/**
 * {@code Server.submitSql}'s pool and the staff's IP lookups it runs ({@code ::check}, PlayerModerator.java:110-273): the
 * work waits for the boundary, its events reach the world's store in order once it is done, and the store answers
 * {@code queryPlayerIps} and {@code queryLinkedPlayers} (MySqlGameDatabase.java:2374-2435) over the realm's characters.
 */
class SqlLaneTest {

    @Test
    void work_runs_at_the_boundary_and_hands_its_events_over_in_order() throws Exception {
        Database.Config database = TestPostgres.scratch("sqllane");
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            CharacterStore store = offline.store();
            store.create(character("Webby", "127.0.0.1", "0.0.0.0")).join();
            store.create(character("Away", "10.1.2.3", "10.9.9.9")).join();
            store.create(character("Twin", "10.9.9.9", "10.4.4.4")).join();
            store.ban("Twin", -1).join();

            List<String> log = new ArrayList<>();
            EventStore events = new EventStore(log::add);
            SqlLane lane = new SqlLane(Handoff.waiting(NotBuilt.STOPPING), store, events, log::add);
            List<Object> seen = new ArrayList<>();
            GameEvent first = new WorldEvent("first", 0, () -> {});
            GameEvent second = new WorldEvent("second", 0, () -> {});
            lane.submit(() -> {
                seen.add(lane.playerIps("webby"));
                seen.add(lane.playerIps("nobody"));
                assertTrue(SqlLane.added(first));
                seen.add(lane.linkedPlayers(List.of("10.9.9.9", "10.1.2.3")));
                assertTrue(SqlLane.added(second));
            });
            assertTrue(seen.isEmpty(), "asked for, not run");
            assertFalse(SqlLane.added(first), "off the work, an event goes straight to the store");
            lane.runBetweenTicks();

            assertEquals(Optional.of(new CharacterStore.PlayerIps("0.0.0.0", "127.0.0.1")), seen.get(0), "by name, ignoring case");
            assertEquals(Optional.empty(), seen.get(1));
            @SuppressWarnings("unchecked")
            List<CharacterStore.LinkedPlayer> linked = (List<CharacterStore.LinkedPlayer>) seen.get(2);
            assertEquals(List.of("Away", "Twin"), linked.stream().map(CharacterStore.LinkedPlayer::username).toList());
            assertEquals(0, linked.get(0).banned());
            assertEquals(-1, linked.get(1).banned(), "banned for good");
            assertEquals(List.of(first, second), events.tracked(), "handed over in the order added");
            assertTrue(log.isEmpty(), log.toString());
        }
    }

    private static NewCharacter character(String name, String creationIp, String lastIp) {
        int[] levels = new int[18];
        java.util.Arrays.fill(levels, 1);
        return new NewCharacter(name, "x", creationIp, lastIp, 10, 120, 648, 0, 1, levels, new int[18]);
    }
}
