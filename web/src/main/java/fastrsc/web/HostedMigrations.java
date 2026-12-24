package fastrsc.web;

import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.HostedRefused;
import fastrsc.backbone.admin.ScriptFiles;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The stored scripts brought to the bot API this build's engine runs ({@link HostedBots#API}) as a deploy raises it
 * (docs/hosted-engine.md §12.4), from the website's start until done, the database waited for: each user's files of an
 * earlier API migrated, as the lab's page migrates the files it keeps, their texts before the migration kept, a
 * file the migrations cannot rewrite left as it was with why; then each bot whose program is of an earlier API
 * compiled again from its own sources migrated, or stopped and faulted with why, which its owner sees. Each write is
 * made only on the row as it was read, and a row brought to the API is not read again, so a second run, or two at
 * once, does nothing more; a stuck one is tried again at each start.
 */
final class HostedMigrations {

    private static final Logger LOG = LoggerFactory.getLogger(HostedMigrations.class);
    /** How long a run waits for the database before it tries again. */
    static final long RETRY_MS = TimeUnit.SECONDS.toMillis(5);

    /** What a run did. */
    record Done(int files, int filesStuck, int bots, int botsStuck) {}

    private final Backend backend;
    private final BotCompiler compiler;
    /** The start's run, done: what it did, null for none run or one given up. */
    private final CompletableFuture<Done> started = new CompletableFuture<>();

    HostedMigrations(Backend backend, BotCompiler compiler) {
        this.backend = backend;
        this.compiler = compiler;
    }

    /** A run started on a thread of its own, tried again while the database cannot be reached. */
    void start(boolean compiles) {
        if (!compiles) {
            started.complete(null);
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
                if (d.files() + d.filesStuck() + d.bots() + d.botsStuck() > 0) {
                    LOG.info("stored scripts brought to bot API {}: {} files migrated, {} stuck; {} bots compiled again, {} stuck",
                            HostedBots.API, d.files(), d.filesStuck(), d.bots(), d.botsStuck());
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (HostedRefused e) {
                LOG.warn("stored scripts not brought to bot API {}: {}", HostedBots.API, e.getMessage());
            } finally {
                started.complete(d);
            }
        });
    }

    CompletableFuture<Done> started() {
        return started;
    }

    /** Every stored script of an earlier bot API brought to {@link HostedBots#API}, or left with why. */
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
        for (HostedBots.Behind b : backend.call(op -> op.accounts().hosted().behind())) {
            Map<String, Integer> api = new HashMap<>();
            b.sources().keySet().forEach(p -> api.put(p, b.api()));
            HostedBots.Compiled compiled;
            try {
                BotCompiler.Compiled c = compiler.recompile(b.sources(), api, b.entry());
                Map<String, String> sources = new LinkedHashMap<>();
                for (String f : c.files()) {
                    String text = c.migrated().getOrDefault(f, b.sources().get(f));
                    if (text != null) {
                        sources.put(f, text);
                    }
                }
                compiled = new HostedBots.Compiled(c.ir(), HostedEndpoints.sha256(c.ir()), c.interests(), Map.of(), sources);
            } catch (HostedRefused e) {
                if (!HostedRefused.COMPILE.equals(e.error())) {
                    throw e;
                }
                String why = e.getMessage() + firstError(e);
                backend.call(op -> {
                    op.accounts().hosted().stuck(b, why);
                    return null;
                });
                botsStuck++;
                continue;
            }
            backend.call(op -> {
                op.accounts().hosted().migrated(b, compiled);
                return null;
            });
            bots++;
        }
        return new Done(files, filesStuck, bots, botsStuck);
    }

    /** A compile's first error, as {@code ": file: message"}; "" for none. */
    private static String firstError(HostedRefused e) {
        if (e.details().get("errors") instanceof List<?> errors && !errors.isEmpty()
                && errors.getFirst() instanceof Map<?, ?> first) {
            return ": " + first.get("file") + ": " + first.get("message");
        }
        return "";
    }
}
