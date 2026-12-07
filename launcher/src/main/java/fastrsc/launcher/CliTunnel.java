package fastrsc.launcher;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Writer;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.time.Duration;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/**
 * The window's tunnel: the native {@code fastrsc-cli tunnel --control} run as a child (docs/launcher-tunnel.md §10.2),
 * which signs in, reads the website, binds the realms' ports and carries every client; the window reads its state from
 * its control port and asks it to sign out, bind the ports again or stop. A child that ends without being asked is
 * started again, after 0.5 s doubling to 8 s, and its last line of error told to the window; it ends with the window.
 * A tunnel already running in the data folder (a headless {@code fastrsc-cli tunnel}, or another window's child) is
 * attached to instead, through its control port (§10.3): the window shows it and leaves it running; once it stops, the
 * window starts its own child.
 */
final class CliTunnel {

    /** The program's name on this system. */
    static String programName(String os) {
        return os.equals("windows") ? "fastrsc-cli.exe" : "fastrsc-cli";
    }

    /** The system property naming the native fastrsc-cli to run, for a test or a launcher run from its classes. */
    static final String PROGRAM_PROPERTY = "fastrsc.cli";

    /**
     * The native fastrsc-cli that came with this launcher, from {@code location}, its jar: {@value #PROGRAM_PROPERTY}
     * first; else, for a source build, the newest of the tree's cargo builds ({@code launcher-rs/target/debug} or {@code
     * release}, which {@code ./gradlew :launcher:jar} builds); else the package's, beside the window's program
     * (docs/launcher.md §7); null for none, a bare jar's.
     */
    static Path bundled(Path location, String os, boolean source) {
        String given = System.getProperty(PROGRAM_PROPERTY);
        if (given != null && !given.isBlank()) {
            return Path.of(given);
        }
        if (location == null || location.getParent() == null) {
            return null;
        }
        String name = programName(os);
        List<Path> candidates = new java.util.ArrayList<>();
        if (source) {
            for (Path up = location.getParent(); up != null; up = up.getParent()) {
                Path target = up.resolve("launcher-rs/target");
                if (Files.isDirectory(target)) {
                    candidates.add(target.resolve("debug").resolve(name));
                    candidates.add(target.resolve("release").resolve(name));
                    candidates.sort(java.util.Comparator.comparing(CliTunnel::modified).reversed());
                    break;
                }
            }
        } else if (location.getParent().getParent() != null) {
            Path app = location.getParent();
            Path up = app.getParent();
            switch (os) {
                case "windows" -> candidates.add(up.resolve(name));
                case "macos" -> candidates.add(up.resolve("MacOS").resolve(name));
                default -> {
                    if (up.getParent() != null) {
                        candidates.add(up.getParent().resolve("bin").resolve(name));
                    }
                }
            }
        }
        for (Path c : candidates) {
            if (Files.isRegularFile(c)) {
                return c;
            }
        }
        return null;
    }

    private static long modified(Path p) {
        try {
            return Files.getLastModifiedTime(p).toMillis();
        } catch (IOException e) {
            return 0;
        }
    }

    /** The jar this launcher's classes are in (or their folder); null when it cannot be told. */
    static Path ownLocation() {
        try {
            return Path.of(CliTunnel.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        } catch (java.net.URISyntaxException | RuntimeException e) {
            return null;
        }
    }

    /** What the window shows of the child: its control port's state, the website's last word in it. */
    record State(long version, boolean signedIn, String code, String signInFailure, boolean read, String siteFailure,
            Directory directory, Map<String, Integer> ports, Map<String, String> portFailures, String portFailure, int games) {

        static final State NONE = new State(-1, false, null, null, false, null, Directory.EMPTY, Map.of(), Map.of(), null, 0);

        /** {@code GET /control/state}'s answer. */
        static State parse(String json) {
            Map<String, Object> o = Json.object(json);
            Object me = o.get("me");
            @SuppressWarnings("unchecked")
            Directory d = new Directory(SiteApi.realms(o), SiteApi.worlds(o.get("worlds")),
                    me instanceof Map<?, ?> m ? SiteApi.me((Map<String, Object>) m) : null);
            Map<String, Integer> ports = new LinkedHashMap<>();
            Json.map(o, "ports").forEach((k, v) -> ports.put(k, ((Long) v).intValue()));
            Map<String, String> failures = new LinkedHashMap<>();
            Json.map(o, "portFailures").forEach((k, v) -> failures.put(k, String.valueOf(v)));
            return new State(Json.number(o, "version"), Boolean.TRUE.equals(o.get("signedIn")), Json.stringOr(o, "code", null),
                    Json.stringOr(o, "signInFailure", null), Boolean.TRUE.equals(o.get("read")),
                    Json.stringOr(o, "siteFailure", null), d, Map.copyOf(ports), Map.copyOf(failures),
                    Json.stringOr(o, "portFailure", null), (int) Json.number(o, "games"));
        }

        /** The port {@code realm} is on now; 0 for none. */
        int port(String realm) {
            return ports.getOrDefault(realm, 0);
        }

        /**
         * Whether the window can open on it: the website read, and signed in or the sign-in under way, its code or its
         * failure shown.
         */
        boolean started() {
            return read && (signedIn || code != null || signInFailure != null);
        }
    }

    /** What the window hears. */
    interface Listener {
        /** A new state, on the child's reading thread. */
        void state(State s);

        /** The child ended without being asked, and is started again: why, its last line of error. */
        void ended(String why);
    }

    static final long FIRST_BACKOFF_MS = 500;
    static final long MAX_BACKOFF_MS = 8_000;
    /** A child that ran this long before it ended starts again after the first backoff. */
    static final long STEADY_MS = 60_000;
    /** The longest the control port is waited for after the child's start. */
    static final Duration CONTROL_LINE = Duration.ofSeconds(20);

    private final List<String> command;
    private final Path data;
    private final Path log;
    private final Listener listener;
    /** The secret of this window's own child. */
    private final String secret;
    /** The tunnel attached to, a running one not this window's; null while none is. */
    private volatile Instance.Running attached;
    private final Object lock = new Object();
    private volatile State state = State.NONE;
    private volatile String lastError;
    private volatile boolean stopping;
    /** How many times the child ended unasked. */
    private volatile int ends;
    private Process process;
    private URI control;
    /** The secret {@link #control} takes. */
    private String controlSecret;

    /**
     * @param program the native fastrsc-cli
     * @param options the window's own {@code --site} and {@code --home}
     * @param data the data folder, where a running tunnel records itself
     * @param log the file the child's output goes to
     */
    CliTunnel(Path program, List<String> options, Path data, Path log, Listener listener) {
        this.command = new java.util.ArrayList<>(List.of(program.toString(), "tunnel", "--control"));
        this.command.addAll(options);
        this.data = data;
        this.log = log;
        this.listener = listener;
        this.secret = Instance.secret();
    }

    /** Whether the tunnel shown is one already running, not this window's child: closing the window leaves it running. */
    boolean attached() {
        return attached != null;
    }

    State state() {
        return state;
    }

    /** The child started and watched on a thread of its own; once. */
    void start() {
        Runtime.getRuntime().addShutdownHook(new Thread(this::stop, "fastrsc-cli stop"));
        Thread.ofPlatform().daemon().name("fastrsc-cli").start(this::supervise);
    }

    private void supervise() {
        long backoff = FIRST_BACKOFF_MS;
        while (!stopping) {
            Instance.Running running = Instance.find(data, Instance.TUNNEL);
            if (running != null) {
                try {
                    follow(running);
                } catch (InterruptedException e) {
                    return;
                }
                if (stopping) {
                    return;
                }
                listener.ended("pid " + running.pid() + " ended");
                continue;
            }
            long started = System.nanoTime();
            String why;
            try {
                why = runOnce();
            } catch (IOException | RuntimeException e) {
                why = String.valueOf(e.getMessage());
            } catch (InterruptedException e) {
                return;
            }
            if (stopping) {
                return;
            }
            if (Instance.find(data, Instance.TUNNEL) != null) {
                // Another tunnel claimed the data folder first: this child was refused, and that one is attached to.
                continue;
            }
            String last = lastError;
            ends++;
            listener.ended(last != null ? last : why);
            if (TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - started) > STEADY_MS) {
                backoff = FIRST_BACKOFF_MS;
            }
            try {
                Thread.sleep(backoff);
            } catch (InterruptedException e) {
                return;
            }
            backoff = Math.min(MAX_BACKOFF_MS, backoff * 2);
        }
    }

    /** One child, started and followed until it ends: why it did. */
    private String runOnce() throws IOException, InterruptedException {
        lastError = null;
        rotate();
        ProcessBuilder b = new ProcessBuilder(command);
        b.environment().put(Main.NO_UPDATE_ENV, "1");
        b.environment().put("FASTRSC_CONTROL_TOKEN", secret);
        b.environment().remove(Main.BIND_ENV);
        b.environment().remove(Updater.HANDED_OVER);
        b.environment().remove(Updater.SPLASH);
        b.environment().remove(Updater.SUCCEEDS);
        Process p;
        synchronized (lock) {
            if (stopping) {
                return "stopped";
            }
            p = b.start();
            process = p;
            control = null;
            controlSecret = secret;
        }
        CompletableFuture<Integer> port = new CompletableFuture<>();
        Thread.ofPlatform().daemon().name("fastrsc-cli out").start(() -> copy(p.getInputStream(), port, false));
        Thread.ofPlatform().daemon().name("fastrsc-cli err").start(() -> copy(p.getErrorStream(), null, true));
        int controlPort;
        try {
            controlPort = port.get(CONTROL_LINE.toSeconds(), TimeUnit.SECONDS);
        } catch (java.util.concurrent.ExecutionException | java.util.concurrent.TimeoutException e) {
            p.destroyForcibly();
            p.waitFor();
            return "fastrsc-cli gave no control port (exit " + p.exitValue() + ")";
        }
        synchronized (lock) {
            control = URI.create("http://127.0.0.1:" + controlPort);
        }
        long since = -1;
        while (p.isAlive()) {
            try {
                State s = State.parse(call("GET", "/control/state?since=" + since, Duration.ofSeconds(15)));
                since = s.version();
                state = s;
                listener.state(s);
            } catch (IOException | RuntimeException e) {
                if (!p.waitFor(1, TimeUnit.SECONDS)) {
                    continue;
                }
            }
        }
        return "fastrsc-cli ended (exit " + p.waitFor() + ")";
    }

    /**
     * The running tunnel {@code r} followed, its state the window's, until it stops: its pid gone, or its control port
     * not answering three times a second apart.
     */
    private void follow(Instance.Running r) throws InterruptedException {
        synchronized (lock) {
            control = URI.create("http://127.0.0.1:" + r.port());
            controlSecret = r.secret();
            attached = r;
        }
        try {
            long since = -1;
            int failures = 0;
            while (!stopping) {
                try {
                    State s = State.parse(call("GET", "/control/state?since=" + since, Duration.ofSeconds(15)));
                    since = s.version();
                    failures = 0;
                    state = s;
                    listener.state(s);
                } catch (IOException | RuntimeException e) {
                    if (!r.pidAlive() || ++failures >= 3) {
                        return;
                    }
                    Thread.sleep(1000);
                }
            }
        } finally {
            synchronized (lock) {
                control = null;
                attached = null;
            }
        }
    }

    /** The child's output to the log; its first line, the control port, to {@code port}; its errors' last line kept. */
    private void copy(InputStream in, CompletableFuture<Integer> port, boolean errors) {
        try (BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line = r.readLine(); line != null; line = r.readLine()) {
                if (port != null && !port.isDone()) {
                    if (line.startsWith("control 127.0.0.1:")) {
                        port.complete(Integer.parseInt(line.substring("control 127.0.0.1:".length()).strip()));
                        continue;
                    }
                }
                if (errors && !line.isBlank()) {
                    lastError = line;
                }
                append(line);
            }
        } catch (IOException | NumberFormatException e) {
            // the child's end, which the supervisor hears
        } finally {
            if (port != null) {
                port.completeExceptionally(new IOException("no control port"));
            }
        }
    }

    private synchronized void append(String line) {
        try (Writer w = Files.newBufferedWriter(log, StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND)) {
            w.write(line);
            w.write(System.lineSeparator());
        } catch (IOException e) {
            // the log is a convenience
        }
    }

    /** The log kept under 1 MiB: past it, the last start's moved aside. */
    private synchronized void rotate() {
        try {
            Files.createDirectories(log.getParent());
            if (Files.isRegularFile(log) && Files.size(log) > 1 << 20) {
                Files.move(log, log.resolveSibling(log.getFileName() + ".old"), StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException e) {
            // the log is a convenience
        }
    }

    /**
     * A call to the control port: its answer's body. A plain HTTP/1.1 request on a socket of its own, which the child
     * closes after its answer: no HTTP client, whose threads would cost the window more than the child does.
     */
    private String call(String method, String path, Duration timeout) throws IOException {
        URI base;
        String key;
        synchronized (lock) {
            base = control;
            key = controlSecret;
        }
        if (base == null) {
            throw new IOException("fastrsc-cli is not running");
        }
        Instance.Answer a = Instance.call(base.getPort(), key, method, path, timeout);
        if (a.status() != 200) {
            throw new IOException("fastrsc-cli answered " + a.status() + ": " + a.body().strip());
        }
        return a.body();
    }

    /** Signed out: the session ended on the website and forgotten; the next code follows in the state. */
    void signOut() throws IOException {
        call("POST", "/control/signout", Duration.ofSeconds(10));
    }

    /** Each realm's port bound again from the settings: the state after, what could not be bound in it. */
    State rebind() throws IOException {
        State s = State.parse(call("POST", "/control/ports", Duration.ofSeconds(10)));
        state = s;
        listener.state(s);
        return s;
    }

    /**
     * The child stopped, every client let go and the ports with them, and not started again ({@link #resume} starts it):
     * true once it has ended. A tunnel attached to is left running.
     */
    boolean stop() {
        Process p;
        synchronized (lock) {
            stopping = true;
            p = process;
        }
        if (p == null || !p.isAlive()) {
            return true;
        }
        try {
            call("POST", "/control/stop", Duration.ofSeconds(2));
        } catch (IOException e) {
            p.destroy();
        }
        try {
            if (!p.waitFor(10, TimeUnit.SECONDS)) {
                p.destroyForcibly();
                p.waitFor(5, TimeUnit.SECONDS);
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return !p.isAlive();
    }

    /** After {@link #stop}: the child started again, as at the start. */
    void resume() {
        synchronized (lock) {
            stopping = false;
        }
        Thread.ofPlatform().daemon().name("fastrsc-cli").start(this::supervise);
    }

    /**
     * The first state the window opens on ({@link State#started}), or one past {@code after} whose website read failed;
     * null when the child ended first, or nothing came {@code within}.
     */
    State awaitStart(long after, Duration within) throws InterruptedException {
        long end = System.nanoTime() + within.toNanos();
        int endsBefore = ends;
        while (System.nanoTime() < end && ends == endsBefore) {
            State s = state;
            if (s.started() || !s.read() && s.siteFailure() != null && s.version() > after) {
                return s;
            }
            Thread.sleep(20);
        }
        return null;
    }

    /** The child's control port; null while none runs. */
    URI control() {
        synchronized (lock) {
            return control;
        }
    }

    /** The last line the child wrote to its standard error; null for none. */
    String lastError() {
        return lastError;
    }
}
