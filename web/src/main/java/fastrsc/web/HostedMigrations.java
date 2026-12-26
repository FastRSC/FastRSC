package fastrsc.web;

import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.HostedRefused;
import fastrsc.backbone.admin.ScriptFiles;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The stored scripts brought to the bot API this build's engine runs ({@link HostedBots#API}) and the bots to their
 * scripts as they stand (docs/hosted-engine.md §12.4), from the website's start until done, the database waited for:
 * each user's files of an earlier API migrated, as the lab's page migrates the files it keeps, their texts before the
 * migration kept, a file the migrations cannot rewrite left as it was with why; then each user's bots of an earlier API,
 * of an example or of files changed since brought up to date ({@link HostedUpdates#update}). Each write is made only on
 * the row as it was read, and a row brought up to date is not compiled again, so a second run, or two at once, does
 * nothing more; a stuck one, and one whose latest version does not compile, is tried again at each start. Once done,
 * the owners' writes are followed ({@link HostedUpdates#open}).
 */
final class HostedMigrations {

    private static final Logger LOG = LoggerFactory.getLogger(HostedMigrations.class);
    /** How long a run waits for the database before it tries again. */
    static final long RETRY_MS = TimeUnit.SECONDS.toMillis(5);

    /** What a run did. */
    record Done(int files, int filesStuck, int bots, int botsStuck, int botsKept) {}

    private final Backend backend;
    private final BotCompiler compiler;
    private final HostedUpdates updates;
    /** The start's run, done: what it did, null for none run or one given up. */
    private final CompletableFuture<Done> started = new CompletableFuture<>();

    HostedMigrations(Backend backend, BotCompiler compiler, HostedUpdates updates) {
        this.backend = backend;
        this.compiler = compiler;
        this.updates = updates;
    }

    /** A run started on a thread of its own, tried again while the database cannot be reached. */
    void start(boolean compiles) {
        if (!compiles) {
            started.complete(null);
            updates.open();
            return;
        }
        Thread.ofVirtual().name("hosted migrations").start(() -> {
            Done d = null;
            try {
                while (d == null) {
                    try {
                        d = run();
                    } catch (Backend.Unavailable e) {
                        Thread.sleep(RETRY_MS);
                    }
                }
                if (d.files() + d.filesStuck() + d.bots() + d.botsStuck() + d.botsKept() > 0) {
                    LOG.info("stored scripts brought to bot API {}: {} files migrated, {} stuck; {} bots compiled again, {} stuck,"
                            + " {} kept on the program they run", HostedBots.API, d.files(), d.filesStuck(), d.bots(), d.botsStuck(),
                            d.botsKept());
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (HostedRefused e) {
                LOG.warn("stored scripts not brought to bot API {}: {}", HostedBots.API, e.getMessage());
            } finally {
                started.complete(d);
                updates.open();
            }
        });
    }

    CompletableFuture<Done> started() {
        return started;
    }

    /**
     * Every stored script of an earlier bot API brought to {@link HostedBots#API}, or left with why, and every bot to its
     * script as it stands.
     */
    Done run() throws InterruptedException {
        int files = 0;
        int filesStuck = 0;
        for (long user : backend.call(op -> op.accounts().scripts().behind())) {
            Map<String, ScriptFiles.Text> behind = new LinkedHashMap<>();
            backend.call(op -> op.accounts().scripts().all(user)).forEach((p, t) -> {
                if (t.api() < HostedBots.API) {
                    behind.put(p, t);
                }
            });
            Map<String, String> texts = new LinkedHashMap<>();
            Map<String, Integer> api = new HashMap<>();
            behind.forEach((p, t) -> {
                texts.put(p, t.text());
                api.put(p, t.api());
            });
            BotCompiler.Migrated m = compiler.migrate(texts, api);
            Map<String, BotCompiler.Stuck> stuck = new HashMap<>();
            m.stuck().forEach(s -> stuck.put(s.file(), s));
            for (ScriptFiles.Text t : behind.values()) {
                BotCompiler.Stuck s = stuck.get(t.path());
                if (s != null) {
                    backend.call(op -> {
                        op.accounts().scripts().stuck(user, t, s.why());
                        return null;
                    });
                    filesStuck++;
                } else {
                    backend.call(op -> {
                        op.accounts().scripts().migrated(user, t, m.migrated().get(t.path()));
                        return null;
                    });
                    files++;
                }
            }
        }
        int bots = 0;
        int botsStuck = 0;
        int botsKept = 0;
        for (long user : backend.call(op -> op.accounts().hosted().stale())) {
            HostedUpdates.Updated u = updates.update(user, true);
            bots += u.bots();
            botsStuck += u.stuck();
            botsKept += u.kept();
        }
        return new Done(files, filesStuck, bots, botsStuck, botsKept);
    }
}
