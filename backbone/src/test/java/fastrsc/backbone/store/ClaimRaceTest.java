package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.social.ChildWorld;
import fastrsc.server.persist.CharacterRow;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Logins of one identity at one moment get one session (design §8): on one world, on worlds in one JVM, on worlds in
 * two JVMs. Each round every contender claims at once and exactly one world is granted; the winner's logout save frees
 * the identity for the next round. The session's epoch counts the grants, so a second grant in any round would show.
 * Within one world too only one claim is granted (a deliberate deviation (design §2, U1)).
 */
class ClaimRaceTest {

    private static final int ROUNDS = 5;

    private String url;
    private Deployment deployment;
    private final List<WorldNode> nodes = new ArrayList<>();
    private final List<PgCharacterStore> stores = new ArrayList<>();

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "claim race", Endpoint.Mode.STEPPED);
    }

    @AfterEach
    void down() {
        stores.forEach(PgCharacterStore::close);
        nodes.forEach(WorldNode::close);
        deployment.close();
    }

    private PgCharacterStore world(int number) {
        WorldNode node = deployment.register(number, "W" + number, Fixtures.RADIUM, false);
        nodes.add(node);
        PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 2);
        stores.add(store);
        return store;
    }

    /**
     * Every contender's claim on its store, each on a thread of its own, all let go at once: every other one after a
     * login's read, whose claim takes the session in one statement, the rest after a load, whose claim is a transaction.
     */
    private static List<Optional<CharacterRow>> race(List<PgCharacterStore> contenders) throws InterruptedException {
        CountDownLatch go = new CountDownLatch(1);
        List<CompletableFuture<Optional<CharacterRow>>> claims = new ArrayList<>();
        for (int i = 0; i < contenders.size(); i++) {
            PgCharacterStore s = contenders.get(i);
            CharacterRow loaded = i % 2 == 0 ? s.loadForLogin("Alice").join().orElseThrow().row() : s.load("Alice").join().orElseThrow();
            claims.add(CompletableFuture.supplyAsync(() -> {
                try {
                    go.await();
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
                return s.claim(loaded).join();
            }, Thread::startVirtualThread));
        }
        Thread.sleep(20);
        go.countDown();
        return claims.stream().map(CompletableFuture::join).toList();
    }

    private void rounds(List<PgCharacterStore> contenders) throws InterruptedException {
        contenders.getFirst().create(Fixtures.registration("Alice", "pw")).join();
        for (int round = 1; round <= ROUNDS; round++) {
            List<Optional<CharacterRow>> got = race(contenders);
            PgCharacterStore winner = null;
            CharacterRow won = null;
            for (int i = 0; i < got.size(); i++) {
                if (got.get(i).isPresent()) {
                    assertTrue(winner == null || winner == contenders.get(i), "round " + round + ": two worlds granted");
                    winner = contenders.get(i);
                    won = got.get(i).orElseThrow();
                }
            }
            assertTrue(winner != null, "round " + round + ": no grant");
            assertEquals(1, got.stream().filter(Optional::isPresent).count(), "round " + round + ": one claim granted");
            assertEquals(round, Pg.one(url, "SELECT epoch FROM game_sessions"));
            winner.saveAndRelease(Fixtures.played(won, round)).join();
        }
    }

    @Test
    void on_one_world() throws InterruptedException {
        PgCharacterStore one = world(1);
        rounds(List.of(one, one, one, one, one, one));
    }

    @Test
    void on_three_worlds_in_one_jvm() throws InterruptedException {
        PgCharacterStore one = world(1);
        PgCharacterStore two = world(2);
        PgCharacterStore three = world(3);
        rounds(List.of(one, two, three, one, two, three));
    }

    /**
     * The parent's world and two child JVMs' claim at one wall-clock millisecond, each having loaded the row before it.
     */
    @Test
    void on_three_worlds_in_three_jvms(@TempDir Path dir) throws Exception {
        PgCharacterStore one = world(1);
        one.create(Fixtures.registration("Alice", "pw")).join();
        try (ChildWorld two = new ChildWorld(url, 2, "W2", Fixtures.RADIUM, dir.resolve("two.err"));
                ChildWorld three = new ChildWorld(url, 3, "W3", Fixtures.RADIUM, dir.resolve("three.err"))) {
            List<ChildWorld> children = List.of(two, three);
            for (int round = 1; round <= ROUNDS; round++) {
                CharacterRow loaded = one.load("Alice").join().orElseThrow();
                long at = System.currentTimeMillis() + 500;
                List<CompletableFuture<Boolean>> claims = new ArrayList<>();
                for (ChildWorld c : children) {
                    claims.add(CompletableFuture.supplyAsync(() -> c.call("claim Alice " + at).equals(List.of("granted")),
                            Thread::startVirtualThread));
                }
                Thread.sleep(Math.max(0, at - System.currentTimeMillis()));
                Optional<CharacterRow> mine = one.claim(loaded).join();
                List<Boolean> granted = new ArrayList<>(List.of(mine.isPresent()));
                claims.forEach(f -> granted.add(f.join()));
                assertEquals(1, granted.stream().filter(g -> g).count(), "round " + round + ": " + granted);
                assertEquals(round, Pg.one(url, "SELECT epoch FROM game_sessions"));
                if (mine.isPresent()) {
                    one.saveAndRelease(Fixtures.played(mine.get(), round)).join();
                } else {
                    children.get(granted.indexOf(true) - 1).call("release Alice");
                }
            }
        }
    }
}
