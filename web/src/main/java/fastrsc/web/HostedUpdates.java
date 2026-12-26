package fastrsc.web;

import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.HostedRefused;
import fastrsc.backbone.admin.ScriptFiles;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Each hosted bot kept on its script as it stands now (docs/hosted-engine.md §12.4), so its owner never assigns it again
 * for a change of theirs or of a deploy's. A bot's script is compiled again from what it was compiled from as it is now:
 * the owner's files of the bot's entry and what it imports, each migrated first where it is of an earlier bot API, or,
 * for an example ({@code examples/…}), the example as this build ships it ({@link Examples}), never its stored copy. A
 * program that compiles is the bot's new one, a new generation where it changed, which a bot running takes up; one that
 * does not leaves the bot on the program it has, running as it was, its row saying why in its owner's words ({@code
 * update_error}) until a write of theirs after it compiles. A bot of an earlier bot API, which the realm's JVM does not
 * hand its engine, falls back on its own sources migrated, and is stopped, faulted with why, only where neither
 * compiles.
 *
 * <p>The website's start brings every bot up to date ({@link #update} for each user with one to, {@link
 * HostedMigrations}), then one thread of its own follows the owners' writes ({@link #saved}): a user waiting is taken in
 * turn, one compile of theirs at a time, then waits behind the others where they have more. Each write is made only on
 * the bot's row as it was read, so an assign between the read and the write wins.
 */
final class HostedUpdates {

    private static final Logger LOG = LoggerFactory.getLogger(HostedUpdates.class);
    /** The lab's examples' folder: a script there is a shipped one, which the user's files never hold. */
    static final String EXAMPLES = "examples/";
    /** Where the examples are among the website's resources, as {@code :web:processResources} puts them. */
    static final String EXAMPLES_DIR = "fastrsc/web/examples/";
    /** How long the thread waits for the database before it tries a user again. */
    static final long RETRY_MS = TimeUnit.SECONDS.toMillis(5);

    /** The lab's examples as this build ships them, by name: the website's resources. */
    static final class Examples {
        private final ClassLoader loader;

        Examples(ClassLoader loader) {
            this.loader = loader;
        }

        /** The text of the example {@code entry} ({@code examples/<name>}); null for none. */
        @Nullable String text(String entry) {
            if (!entry.startsWith(EXAMPLES)) {
                return null;
            }
            String name = entry.substring(EXAMPLES.length());
            if (name.isEmpty() || name.contains("/")) {
                return null;
            }
            try (InputStream in = loader.getResourceAsStream(EXAMPLES_DIR + name)) {
                return in == null ? null : new String(in.readAllBytes(), StandardCharsets.UTF_8);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }

    /**
     * What an update of a user's bots did: the bots given a new program (or their own sources migrated), those stopped
     * as neither compiles, those kept on the program they have; and whether more of theirs wait.
     */
    record Updated(int bots, int stuck, int kept, boolean more) {}

    /** A script compiled again: its program, or why it does not compile. */
    private record Now(HostedBots.@Nullable Compiled compiled, @Nullable String error) {}

    private final Backend backend;
    private final BotCompiler compiler;
    private final Examples examples;
    /** The users waiting, in turn. */
    private final ArrayDeque<Long> users = new ArrayDeque<>();
    /** Whether the start's run is done, after which the thread takes them. */
    private boolean open;
    /** Whether the thread is updating a user's bots. */
    private boolean busy;

    HostedUpdates(Backend backend, BotCompiler compiler, Examples examples) {
        this.backend = backend;
        this.compiler = compiler;
        this.examples = examples;
    }

    Examples examples() {
        return examples;
    }

    /** The thread that follows the owners' writes, started; it takes them once {@link #open}. */
    void start() {
        Thread.ofVirtual().name("hosted updates").start(this::follow);
    }

    /** The start's run done: the writes waiting since are taken. */
    synchronized void open() {
        open = true;
        notifyAll();
    }

    /** User {@code user} wrote a file of theirs: their bots compiled from one are brought up to date in turn. */
    synchronized void saved(long user) {
        if (!users.contains(user)) {
            users.addLast(user);
            notifyAll();
        }
    }

    /** Whether, within {@code timeoutMs}, the start's run is done and no user waits or is being updated. */
    synchronized boolean settled(long timeoutMs) throws InterruptedException {
        long until = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(timeoutMs);
        while (!(open && !busy && users.isEmpty())) {
            long left = TimeUnit.NANOSECONDS.toMillis(until - System.nanoTime());
            if (left <= 0) {
                return false;
            }
            wait(left);
        }
        return true;
    }

    private void follow() {
        try {
            while (true) {
                long user;
                synchronized (this) {
                    while (!open || users.isEmpty()) {
                        wait();
                    }
                    user = users.removeFirst();
                    busy = true;
                }
                boolean again = false;
                try {
                    again = update(user, false).more();
                } catch (Backend.Unavailable e) {
                    Thread.sleep(RETRY_MS);
                    again = true;
                } catch (RuntimeException e) {
                    LOG.warn("user {}'s bots not brought up to date: {}", user, e.getMessage());
                }
                synchronized (this) {
                    busy = false;
                    if (again && !users.contains(user)) {
                        users.addLast(user);
                    }
                    notifyAll();
                }
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /**
     * User {@code user}'s bots whose scripts changed since they were compiled brought up to date. At the start ({@code
     * start}) all of them, a bot of an earlier bot API and an example's whose shipped text changed among them, each
     * tried again whatever an earlier try found; else those of the first entry due, one compile, {@code more} saying
     * whether others are, a bot whose latest version did not compile tried again only after a write since.
     */
    Updated update(long user, boolean start) throws InterruptedException {
        Map<String, ScriptFiles.Text> files = new LinkedHashMap<>(backend.call(op -> op.accounts().scripts().all(user)));
        files.keySet().removeIf(p -> p.startsWith(EXAMPLES));
        long newest = files.values().stream().mapToLong(ScriptFiles.Text::version).max().orElse(0);
        Map<String, List<HostedBots.Assigned>> due = new LinkedHashMap<>();
        for (HostedBots.Assigned a : backend.call(op -> op.accounts().hosted().assigned(user))) {
            if (due(a, files, newest, start)) {
                due.computeIfAbsent(a.entry(), e -> new ArrayList<>()).add(a);
            }
        }
        int taken = start ? due.size() : Math.min(1, due.size());
        int[] done = new int[3];
        int n = 0;
        for (var e : due.entrySet()) {
            if (n++ == taken) {
                break;
            }
            Now now = compileNow(e.getKey(), files);
            for (HostedBots.Assigned a : e.getValue()) {
                bring(a, now, newest, done);
            }
        }
        return new Updated(done[0], done[1], done[2], due.size() > taken);
    }

    /**
     * Whether bot {@code a} is compiled again: one of an earlier bot API at the start alone (else its program is the
     * start's to decide), one whose files changed since, and at the start an example whose shipped text did; outside
     * the start, one whose latest version did not compile only after a write since.
     */
    private boolean due(HostedBots.Assigned a, Map<String, ScriptFiles.Text> files, long newest, boolean start) {
        if (a.api() < HostedBots.API) {
            return start;
        }
        boolean shipped = false;
        if (start && a.entry().startsWith(EXAMPLES)) {
            String t = examples.text(a.entry());
            shipped = t != null && !t.equals(a.sources().get(a.entry()));
        }
        boolean changed = a.files().entrySet().stream().anyMatch(f -> {
            ScriptFiles.Text t = files.get(f.getKey());
            return !f.getKey().startsWith(EXAMPLES) && (t == null || t.version() != f.getValue());
        });
        return shipped || changed && (start || a.tried() < newest);
    }

    /**
     * The script of {@code entry} compiled from what it is now: the user's {@code files}, each of its own bot API, and an
     * example as this build ships it; null where its entry is gone.
     */
    private @Nullable Now compileNow(String entry, Map<String, ScriptFiles.Text> files) throws InterruptedException {
        Map<String, ScriptFiles.Text> inputs = new LinkedHashMap<>(files);
        if (entry.startsWith(EXAMPLES)) {
            String text = examples.text(entry);
            if (text == null) {
                return null;
            }
            inputs.put(entry, new ScriptFiles.Text(entry, 0, text, HostedBots.API, "", null, null));
        }
        if (!inputs.containsKey(entry)) {
            return null;
        }
        Map<String, String> texts = new LinkedHashMap<>();
        Map<String, Integer> api = new LinkedHashMap<>();
        inputs.forEach((p, t) -> {
            texts.put(p, t.text());
            api.put(p, t.api());
        });
        BotCompiler.Compiled c;
        try {
            c = compiler.recompile(texts, api, entry);
        } catch (HostedRefused e) {
            if (!HostedRefused.COMPILE.equals(e.error()) && !HostedRefused.TOO_BIG.equals(e.error())) {
                throw e;
            }
            String first = firstError(e);
            return new Now(null, first.isEmpty() ? e.getMessage() : first.substring(2));
        }
        Map<String, Long> versions = new LinkedHashMap<>();
        Map<String, String> sources = new LinkedHashMap<>();
        for (String f : c.files()) {
            ScriptFiles.Text t = inputs.get(f);
            if (t != null) {
                versions.put(f, t.version());
                sources.put(f, c.migrated().getOrDefault(f, t.text()));
            }
        }
        return new Now(new HostedBots.Compiled(c.ir(), HostedEndpoints.sha256(c.ir()), c.interests(), versions, sources), null);
    }

    /** Bot {@code a} given what its script compiles to now, {@code now}, or, of an earlier bot API, its own sources migrated. */
    private void bring(HostedBots.Assigned a, @Nullable Now now, long newest, int[] done) throws InterruptedException {
        if (now != null && now.compiled() != null) {
            backend.call(op -> {
                op.accounts().hosted().updated(a, now.compiled());
                return null;
            });
            done[0]++;
            return;
        }
        String why = now == null ? null
                : "Your latest version of " + a.entry() + " does not compile, so it runs the one before: " + now.error();
        if (a.api() >= HostedBots.API) {
            if (why != null) {
                backend.call(op -> {
                    op.accounts().hosted().notUpdated(a, why, newest);
                    return null;
                });
                done[2]++;
            }
            return;
        }
        HostedBots.Behind behind = a.behind();
        HostedBots.Compiled own;
        try {
            own = migrateOwn(behind);
        } catch (HostedRefused e) {
            if (!HostedRefused.COMPILE.equals(e.error())) {
                throw e;
            }
            String stuck = now == null ? e.getMessage() + firstError(e)
                    : "Your latest version of " + a.entry() + " does not compile: " + now.error();
            backend.call(op -> {
                op.accounts().hosted().stuck(behind, stuck);
                return null;
            });
            done[1]++;
            return;
        }
        if (why != null) {
            backend.call(op -> {
                op.accounts().hosted().notUpdated(a, why, newest);
                return null;
            });
        }
        backend.call(op -> {
            op.accounts().hosted().migrated(behind, own);
            return null;
        });
        done[0]++;
    }

    /** Bot {@code b}'s own sources compiled again, migrated from its bot API; refused as {@code compile} where they do not compile so. */
    private HostedBots.Compiled migrateOwn(HostedBots.Behind b) throws InterruptedException {
        Map<String, Integer> api = new LinkedHashMap<>();
        b.sources().keySet().forEach(p -> api.put(p, b.api()));
        BotCompiler.Compiled c = compiler.recompile(b.sources(), api, b.entry());
        Map<String, String> sources = new LinkedHashMap<>();
        for (String f : c.files()) {
            String text = c.migrated().getOrDefault(f, b.sources().get(f));
            if (text != null) {
                sources.put(f, text);
            }
        }
        return new HostedBots.Compiled(c.ir(), HostedEndpoints.sha256(c.ir()), c.interests(), Map.of(), sources);
    }

    /** A compile's first error, as {@code ": file: message"}; "" for none. */
    static String firstError(HostedRefused e) {
        if (e.details().get("errors") instanceof List<?> errors && !errors.isEmpty()
                && errors.getFirst() instanceof Map<?, ?> first) {
            return ": " + first.get("file") + ": " + first.get("message");
        }
        return "";
    }
}
