package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Two worlds in two JVMs against one Postgres: "already logged in" across processes, socials across them, a hop from
 * one process to the other, and the other process killed outright, its sessions expired and its players gone.
 */
class TwoJvmTest {

    @Test
    void two_worlds_in_two_jvms(@TempDir Path dir) throws Exception {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "parent", Endpoint.Mode.STEPPED)) {
            WorldNode n1 = d.register(1, "One", Fixtures.AUTHENTIC, false);
            SimWorld one = new SimWorld(n1);
            one.register("Alice").register("Bob");
            new Lockstep(List.of(one)).step();
            List<String> childLog;
            try (ChildWorld two = new ChildWorld(url, 2, "Two", Fixtures.AUTHENTIC, dir.resolve("child.err"))) {
                assertTrue(two.pid() != ProcessHandle.current().pid());
                Lockstep lockstep = new Lockstep(List.of(one, two));
                one.login("Alice");
                lockstep.step();
                // The same identity in the other process: already logged in.
                two.call("login Alice");
                two.call("login Bob");
                lockstep.step();
                one.addFriend("Alice", "Bob");
                lockstep.step();
                two.call("friend Bob Alice");
                lockstep.step();
                one.message("Alice", "Bob", "across processes");
                two.call("pm Bob Alice and back");
                lockstep.steps(2);
                // The hop: One's final save commits in its tick, before Two's claim in the same step.
                one.logout("Alice");
                two.call("login Alice");
                lockstep.step();
                one.login("Alice");
                lockstep.step();
                childLog = two.call("log");
                // The child is killed: no final save, no clean stop. Once its heartbeat is stale, One reaps it, and
                // the identities it held are free again, as they were last saved.
                two.kill();
            }
            Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 2");
            assertEquals(List.of(2), n1.heartbeat());
            Lockstep alone = new Lockstep(List.of(one));
            alone.step();
            one.login("Alice");
            one.login("Bob");
            alone.steps(2);
            assertEquals(String.join("\n", List.of(
                    "1 w1 Alice registered",
                    "1 w1 Bob registered",
                    "2 w1 Alice logged in",
                    "4 w1 Alice sees Bob online on 2 Two",
                    "4 w1 Alice sees Bob online on 2 Two",
                    "5 w1 Alice sees Bob online on 2 Two",
                    "6 w1 Alice sent Bob: across processes",
                    "6 w1 Alice got from Bob: and back",
                    "8 w1 Alice logged out",
                    "9 w1 Alice already logged in",
                    // Two is gone: both are free, as they were last saved. Alice's last save was One's at her logout;
                    // Bob never saved on Two, so the friend he added there is gone with it.
                    "11 w1 Alice logged in",
                    "11 w1 Alice sees Bob offline",
                    "11 w1 Bob logged in",
                    "11 w1 Alice sees Bob online here, 1 One")), String.join("\n", one.log()));
            // The child started a step after the parent, so its ticks run one behind.
            assertEquals(String.join("\n", List.of(
                    "2 w2 Alice already logged in",
                    "2 w2 Bob logged in",
                    "4 w2 Bob sees Alice online on 1 One",
                    "4 w2 Bob sees Alice online on 1 One",
                    "5 w2 Bob sent Alice: and back",
                    "5 w2 Bob got from Alice: across processes",
                    "7 w2 Alice logged in",
                    "7 w2 Bob sees Alice online here, 2 Two",
                    "7 w2 Alice sees Bob online here, 2 Two",
                    // One's logout notice arrives once she is here: Bob's world reads her as she is now.
                    "7 w2 Bob sees Alice online here, 2 Two")), String.join("\n", childLog));
        }
    }
}
