package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Rows;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.audit.AuditLog;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore.ToSave;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A commit waits for its saves' audit lines (docs/item-integrity.md §14.6). The audit log's writer is held at its disk
 * after the T lines of a save and of a group of two are handed over, just before the saves are asked for, as the save
 * pass does: no commit reaches the database while the lines are held, and every one does once they are in the file.
 */
class AuditBarrierTest {

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private PgCharacterStore store;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "audit barrier test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        store = new PgCharacterStore(one, Fixtures.defaults(), 4);
    }

    @AfterEach
    void down() {
        store.close();
        one.close();
        deployment.close();
    }

    @Test
    void no_commit_is_sent_before_its_saves_t_lines_reach_the_operating_system(@TempDir Path dir) throws Exception {
        AuditLog audit = AuditLog.open(null, dir, "One", 1, false, line -> {});
        store.auditBarrier(audit);
        List<CharacterRow> claimed = new ArrayList<>();
        for (String name : List.of("Alice", "Bob", "Carol")) {
            claimed.add(store.claim(store.create(Fixtures.registration(name, "pw")).join()).join().orElseThrow());
        }
        CountDownLatch disk = new CountDownLatch(1);
        audit.writing = seq -> {
            try {
                disk.await();
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        };
        List<CharacterRow> played = new ArrayList<>();
        for (CharacterRow r : claimed) {
            played.add(Fixtures.played(r, 1));
            audit.text('T', 1, r.id() + "\t" + r.username() + "\tsave\t0\t");
        }
        audit.flush();
        List<CompletableFuture<Void>> saves = new ArrayList<>(store.saveAll(List.of(
                new ToSave(played.get(0), false, false, 0, List.of(), 0))).saves());
        saves.addAll(store.saveAll(List.of(new ToSave(played.get(1), false, false, 1, List.of(), 7),
                new ToSave(played.get(2), false, false, 1, List.of(), 7))).saves());
        Thread.sleep(1_500);
        for (int i = 0; i < 3; i++) {
            assertFalse(saves.get(i).isDone(), claimed.get(i).username() + "'s save answered while its T line is held");
            assertEquals(Rows.describe(claimed.get(i)), Rows.describe(store.load(claimed.get(i).username()).join().orElseThrow()),
                    claimed.get(i).username() + " as claimed while its T line is held");
        }
        assertFalse(contents(dir).contains("\tsave\t"));
        disk.countDown();
        saves.forEach(CompletableFuture::join);
        String lines = contents(dir);
        for (int i = 0; i < 3; i++) {
            assertTrue(lines.contains("\t" + claimed.get(i).id() + "\t" + claimed.get(i).username() + "\tsave\t"), lines);
            assertEquals(Rows.describe(played.get(i)), Rows.describe(store.load(claimed.get(i).username()).join().orElseThrow()));
        }
        audit.close();
    }

    private static String contents(Path dir) throws Exception {
        List<Path> files = new ArrayList<>();
        try (var in = Files.newDirectoryStream(dir, "*.audit")) {
            in.forEach(files::add);
        }
        files.sort(null);
        StringBuilder b = new StringBuilder();
        for (Path p : files) {
            b.append(Files.readString(p));
        }
        return b.toString();
    }
}
