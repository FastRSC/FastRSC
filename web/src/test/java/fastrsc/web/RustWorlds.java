package fastrsc.web;

import fastrsc.server.feed.OwnTaps;
import fastrsc.server.net.MapLinks;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Base64;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;

/**
 * The game process a test's Rust site reads ({@link RustSite}): rust/daemon's {@code fastrsc-map-endpoint} ({@code
 * -Dfastrsc.web.rustMapEndpoint=<the binary>}), a process serving on one port on loopback both its fake worlds' map
 * endpoints ({@code /ws/<name>}, each as {@code MapEndpoint} serves one) and the game process's own routes, the world
 * list, the realms' cards and the memory asks ({@link #PREFIXES}), over those worlds, once it is told the game
 * process's settings ({@link #site}). Each command goes in a line on its input and is answered with {@code ok} or
 * {@code error <why>}; its log goes to the test's output, each line marked. What stays the test's comes back as lines
 * of their own: the memory asks ({@link #memory}), the players a world's viewers inspect ({@link #askWith}), and what
 * the links ask of a world's owner taps ({@link #tap}), whose bytes go back to each link.
 */
final class RustWorlds implements AutoCloseable {

    /** The binary; none, a test of the Rust site cannot start. */
    static final String BINARY = "fastrsc.web.rustMapEndpoint";
    /** The paths the game process serves of the website's (rust/realm-http's {@code PREFIXES}). */
    static final List<String> PREFIXES = List.of("/api/worlds", "/api/realms/");

    private static final Pattern LISTENING = Pattern.compile("^listening on (\\d+)$");
    private static final Pattern ASK = Pattern.compile("^ask (\\d+) (.*)$");
    private static final Pattern ASKED = Pattern.compile("^asked (\\S+) (\\d+) (.*)$");
    private static final Pattern TAP = Pattern.compile("^tap (\\S+) (\\d+) (\\d+) ([01]) (.*)$");
    private static final long START_MS = 30_000;
    private static final long ANSWER_MS = 30_000;
    /** The processes running, by their worlds' origin, for a fixture whose website reads one. */
    private static final Map<String, RustWorlds> BY_ORIGIN = new ConcurrentHashMap<>();

    private final Process process;
    private final OutputStream in;
    private final int port;
    private final BlockingQueue<String> answers = new LinkedBlockingQueue<>();
    /** Each command and its answer, one at a time. */
    private final Object commands = new Object();
    private volatile MapLinks.@Nullable Memory memory;
    /** What takes each world's players asked for, by its endpoint's name and its number. */
    private final Map<String, Consumer<Set<Long>>> asked = new ConcurrentHashMap<>();
    /** Each world's owner taps, by its endpoint's name and its number; and the viewers of them, by those and their id. */
    private final Map<String, OwnTaps> taps = new ConcurrentHashMap<>();
    private final Map<String, OwnTaps.Viewer> viewers = new ConcurrentHashMap<>();
    private volatile boolean sited;

    /** Whether {@code path} is the game process's to serve. */
    static boolean served(String path) {
        return PREFIXES.stream().anyMatch(path::startsWith);
    }

    /** The process serving the worlds at the link origin {@code origin}; none where none does. */
    static @Nullable RustWorlds at(String origin) {
        return BY_ORIGIN.get(origin);
    }

    RustWorlds() throws Exception {
        String binary = System.getProperty(BINARY);
        if (binary == null || binary.isBlank() || !Files.isRegularFile(Path.of(binary))) {
            throw new IllegalStateException("the Rust site's game process needs -D" + BINARY + "=<fastrsc-map-endpoint>, not "
                    + binary);
        }
        process = new ProcessBuilder(binary).redirectError(ProcessBuilder.Redirect.PIPE).start();
        in = process.getOutputStream();
        Thread.ofPlatform().daemon().name("rust worlds log").start(() -> {
            try (BufferedReader r = process.errorReader(StandardCharsets.UTF_8)) {
                for (String line; (line = r.readLine()) != null; ) {
                    System.out.println("[rust worlds] " + line);
                }
            } catch (IOException e) {
                // the process ended
            }
        });
        Thread.ofPlatform().daemon().name("rust worlds out").start(this::read);
        String first = answers.poll(START_MS, TimeUnit.MILLISECONDS);
        Matcher m = first == null ? null : LISTENING.matcher(first);
        if (m == null || !m.matches()) {
            process.destroyForcibly().waitFor();
            throw new IllegalStateException("the Rust worlds did not start: " + first);
        }
        port = Integer.parseInt(m.group(1));
        BY_ORIGIN.put(origin(), this);
    }

    private void read() {
        try (BufferedReader r = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                Matcher ask = ASK.matcher(line);
                Matcher keys = ASKED.matcher(line);
                Matcher tap = TAP.matcher(line);
                if (ask.matches()) {
                    answer(ask.group(1), WebFixture.MAPPER.readTree(ask.group(2)));
                } else if (keys.matches()) {
                    Consumer<Set<Long>> to = asked.get(keys.group(1) + " " + keys.group(2));
                    if (to != null) {
                        Set<Long> want = new HashSet<>();
                        WebFixture.MAPPER.readTree(keys.group(3)).forEach(k -> want.add(k.asLong()));
                        to.accept(Set.copyOf(want));
                    }
                } else if (tap.matches()) {
                    tapped(tap.group(1) + " " + tap.group(2), Integer.parseInt(tap.group(2)), tap.group(3),
                            tap.group(4).equals("1"), WebFixture.MAPPER.readTree(tap.group(5)));
                } else {
                    answers.add(line);
                }
            }
        } catch (IOException e) {
            // the process ended
        }
        answers.add("error the process ended");
    }

    /** A memory ask, answered by the endpoint's {@link MapLinks.Memory} on a thread of its own. */
    private void answer(String id, JsonNode msg) {
        MapLinks.Memory m = memory;
        if (m == null) {
            return;
        }
        Thread.ofVirtual().start(() -> m.ask(msg, data -> {
            try {
                write("answer " + id + " " + data.replace('\n', ' '));
            } catch (IOException e) {
                // the process ended
            }
        }));
    }

    /**
     * A change of what viewer {@code id} of the world at {@code at} asks of its owner taps, made to its viewer here: its
     * names by slot, or none for a link gone or watching another world. What the taps hand it goes back on its link.
     */
    private void tapped(String at, int world, String id, boolean reseed, JsonNode names) {
        OwnTaps t = taps.get(at);
        if (t == null) {
            return;
        }
        String key = at + " " + id;
        if (names.isNull()) {
            OwnTaps.Viewer v = viewers.remove(key);
            if (v != null) {
                v.gone();
                t.due(v);
            }
            return;
        }
        OwnTaps.Viewer v = viewers.computeIfAbsent(key, k -> new OwnTaps.Viewer((w, slot, kind, payload) -> {
            try {
                write("own " + id + " " + w + " " + slot + " " + kind + " " + Base64.getEncoder().encodeToString(payload));
            } catch (IOException e) {
                // the process ended
            }
        }));
        String[] asked = new String[names.size()];
        for (int i = 0; i < asked.length; i++) {
            asked[i] = names.get(i).isNull() ? null : names.get(i).asString();
        }
        v.set(world, asked);
        if (reseed) {
            v.reseed();
        }
        t.due(v);
    }

    private void write(String line) throws IOException {
        synchronized (in) {
            in.write((line + "\n").getBytes(StandardCharsets.UTF_8));
            in.flush();
        }
    }

    int port() {
        return port;
    }

    /** The worlds' link origin, {@code map.link_origin} for a website reading them. */
    String origin() {
        return "ws://127.0.0.1:" + port;
    }

    /** The game process's own routes' origin, {@code map.game_origin}. */
    String gameOrigin() {
        return "http://127.0.0.1:" + port;
    }

    /** {@code line} done: what its {@code ok} carries, empty for nothing. */
    private String command(String line) throws Exception {
        synchronized (commands) {
            write(line);
            String answer = answers.poll(ANSWER_MS, TimeUnit.MILLISECONDS);
            if (answer == null || !(answer.equals("ok") || answer.startsWith("ok "))) {
                throw new IllegalStateException(line + ": " + answer);
            }
            return answer.substring(2).trim();
        }
    }

    /** The endpoint {@code /ws/<name>} of {@code realm}. */
    void endpoint(String name, String realm) throws Exception {
        command("endpoint " + name + " " + realm);
    }

    /** World {@code number} on the endpoint {@code name}, its rows as {@link #publish} gives them. */
    void world(String name, int number) throws Exception {
        command("world " + name + " " + number);
    }

    /** {@code frame}, a feed frame, applied to world {@code number} of the endpoint {@code name}. */
    void publish(String name, int number, JsonNode frame) throws Exception {
        command("publish " + name + " " + number + " " + WebFixture.MAPPER.writeValueAsString(frame));
    }

    /** World {@code number} of the endpoint {@code name} read from the JSON-lines feed on loopback's {@code port}. */
    void read(String name, int number, int port) throws Exception {
        command("read " + name + " " + number + " 127.0.0.1:" + port);
    }

    /** The key of world {@code number}'s player {@code player} as the endpoint {@code name} shows the world now; -1 for none. */
    long playerNamed(String name, int number, String player) throws Exception {
        return Long.parseLong(command("player " + name + " " + number + " " + player));
    }

    /** What answers the website's memory asks of the endpoint {@code name}'s worlds from now on, and of any other's given one. */
    void memory(String name, MapLinks.Memory m) throws Exception {
        memory = m;
        command("memory " + name);
    }

    /** Has {@code asker} take the players world {@code number}'s viewers on the endpoint {@code name} ask for, as they change. */
    void askWith(String name, int number, Consumer<Set<Long>> asker) throws Exception {
        asked.put(name + " " + number, asker);
        command("asks " + name + " " + number);
    }

    /** World {@code number}'s owner taps on the endpoint {@code name}, from now on what its links' INTERESTs ask. */
    void tap(String name, int number, OwnTaps t) throws Exception {
        taps.put(name + " " + number, t);
        command("tap " + name + " " + number);
    }

    /** The owners' watch of the realm of id {@code realm}'s bots on the endpoint {@code name}, read from the database. */
    void owners(String name, short realm) throws Exception {
        command("owners " + name + " " + realm);
    }

    /** {@code bots}, a JSON list of {@code {name, world, state, why}}, watched on the endpoint {@code name}'s links. */
    void bots(String name, JsonNode bots) throws Exception {
        command("bots " + name + " " + WebFixture.MAPPER.writeValueAsString(bots));
    }

    /** Whether the game process's settings were given. */
    boolean sited() {
        return sited;
    }

    /**
     * The game process's routes, from its settings at {@code file}: its deployment's keys (realms, worlds, database) and
     * its {@code site.} keys.
     */
    void site(Path file) throws Exception {
        command("site " + file.toAbsolutePath());
        sited = true;
    }

    @Override
    public void close() {
        BY_ORIGIN.remove(origin(), this);
        try {
            in.close();
            if (!process.waitFor(10, TimeUnit.SECONDS)) {
                process.destroyForcibly().waitFor();
            }
        } catch (IOException e) {
            process.destroyForcibly();
        } catch (InterruptedException e) {
            process.destroyForcibly();
            Thread.currentThread().interrupt();
        }
    }
}
