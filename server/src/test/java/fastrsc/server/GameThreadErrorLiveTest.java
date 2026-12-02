package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * An {@code Error} from work handed back to the game thread, here a store answer's completion: upstream's login executor
 * logs whatever its pass throws and runs the next pass (LoginExecutor.java:56-73), so the ticks go on and a stop still
 * saves. On a live Uranium world, whose completions come through the inbox; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class GameThreadErrorLiveTest {

    @Test
    void aCompletionsErrorLeavesTheTicksRunningAndTheStopSaving(@TempDir Path dir) throws Exception {
        LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("saved", 10, 120, 648));
        try (live; LiveWorld.Client client = live.logIn("saved")) {
            live.ticks(2);
            live.call(() -> {
                live.server.world().sql.writeThen(CompletableFuture.completedFuture(null), "nothing", () -> {
                    throw new StackOverflowError();
                });
                return null;
            });
            LiveWorld.waitFor(() -> live.log().contains("StackOverflowError"), "the completion run:\n" + live.log());
            live.ticks(3);
            live.of("saved", p -> {
                p.cache.put("after_the_error", 1);
                return null;
            });
            assertTrue(!live.log().contains("game thread died"), live.log());
        }
        assertEquals(1, live.one("SELECT count(*) FROM characters c JOIN cache_keys k ON k.id = ANY (c.cache_key) WHERE k.name = 'after_the_error'"),
                "saved at the stop");
    }
}
