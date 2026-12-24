package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.replay.ReplayDriver;
import fastrsc.server.login.RsaKeys;
import fastrsc.testing.TestInputs;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * Hosted bots running the lab's shipped scripts on a deployment's world (docs/hosted-engine.md §9): the engine,
 * fastrsc-hosted, on the world's link as a host that steps the world carries it, runs each script that a fresh
 * character runs on three of them, of four users, a thousand ticks each in the world, then logs them out. No script faults, no bot misses
 * its deadline, every seat leaves by its logout, and the recording replays clean. An engine stopped by SIGTERM lets
 * every bot go with its memory, and a run started again takes them up where they stood, their memory as it was.
 * A deliberate deviation (design §2, D-hosted-engine).
 *
 * <p>It reads the engine's binary ({@code fastrsc.hostedEngine}), the realm's walker files ({@code fastrsc.hostedNav},
 * {@code radium/walk}, {@code cut}, {@code edges} and {@code sites} in it), the folder its table planner's files are
 * kept in and baked into where missing ({@code fastrsc.hostedTables}), what stands in the realm
 * ({@code fastrsc.hostedPlacement}, {@code radium.tsv} in it), and the lab's defs and scripts ({@code fastrsc.labDefs}, {@code fastrsc.labScripts}): the
 * harness's {@code hostedFleetTest} names them. {@code fastrsc.hostedFleet.bots} and {@code .ticks} change the fleet,
 * and {@code fastrsc.hostedFleet.threads} the engine's threads; the engine's time and the world's are printed.
 */
@Tag("hosted-fleet")
class HostedFleetTest {

    private static final String PASSWORD = "password1";
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;
    /**
     * The shipped scripts a fresh character runs: each finds or buys what it needs. Harvest (Crafting 10), processor
     * (uncut sapphires in the bank) and shopper (Shilo Village) need the lab's setup, and without it stand waiting until
     * the world's movement time-out closes them.
     */
    private static final List<String> SCRIPTS = List.of("fighter", "fishcook", "fisher", "lootrun", "miner", "oreminer",
            "powerchopper", "stallthief", "woodcutter");
    private static final int USERS = 4;
    private static final Pattern SUMMARY = Pattern.compile("^SUMMARY (.*)$", Pattern.MULTILINE);
    /** A script that counts its ticks in its bot's memory and its user's on the world. */
    private static final String COUNTS = """
            export const scriptConfig: ScriptConfig = {};

            export function onTick(): Action {
                bot.memory.ticks = (bot.memory.ticks ?? 0) + 1;
                bot.worldMemory.ticks = (bot.worldMemory.ticks ?? 0) + 1;
                return idle();
            }
            """;
    /** {@link #COUNTS}, which stops at its first tick unless both memories counted ten ticks or more before. */
    private static final String RESUMES = """
            export const scriptConfig: ScriptConfig = {};

            let first = true;

            export function onTick(): Action {
                if (first) {
                    first = false;
                    if ((bot.memory.ticks ?? 0) < 10 || (bot.worldMemory.ticks ?? 0) < 10) {
                        return bot.stop("its memory lost");
                    }
                }
                bot.memory.ticks = bot.memory.ticks + 1;
                bot.worldMemory.ticks = bot.worldMemory.ticks + 1;
                return idle();
            }
            """;

    @Test
    void bots_run_the_shipped_scripts_a_thousand_ticks_without_a_fault_or_a_late_tick_and_replay_clean() throws Exception {
        int bots = Integer.getInteger("fastrsc.hostedFleet.bots", 3 * SCRIPTS.size());
        int ticks = Integer.getInteger("fastrsc.hostedFleet.ticks", 1000);
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-fleet");
        try (LocalPostgres pg = LocalPostgres.start()) {
            Path recorded = work.resolve("recorded");
            Map<String, String> summary = record(pg, jar, dataRoot, work, recorded, bots, ticks);
            assertEquals("0", summary.get("faults"), "no script faulted: " + summary);
            assertEquals("0", summary.get("late"), "no bot missed its deadline: " + summary);
            assertEquals("false", summary.get("wrong"), "every seat left by its logout: " + summary);
            assertTrue(Long.parseLong(summary.get("ran")) >= (long) bots * ticks * 9 / 10,
                    "the bots ran their ticks: " + summary);
            DeploymentVerifier.Result r = DeploymentVerifier.verify(recorded.resolve(Manifest.FILE),
                    new DeploymentVerifier.Config(jar, dataRoot, work.resolve("replay"), work.resolve("logs-replay"), true,
                            ReplayDriver.Options.defaults()), pg.fresh("replay"), pg.user());
            assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), r.text());
            for (DeploymentVerifier.WorldResult w : r.worlds()) {
                assertTrue(w.outcome() instanceof ReplayDriver.Outcome.Clean, w.line());
            }
        } finally {
            if (System.getProperty("fastrsc.deployment.keep") == null) {
                delete(work);
            } else {
                System.out.println("kept " + work);
            }
        }
    }

    /** The fleet's run, recorded: the engine's summary of its world. */
    private static Map<String, String> record(LocalPostgres pg, Path jar, Path dataRoot, Path work, Path out, int bots, int ticks)
            throws Exception {
        Path scripts = Path.of(System.getProperty("fastrsc.labScripts"));
        List<String> names = new ArrayList<>();
        List<Path> each = new ArrayList<>();
        for (int i = 0; i < bots; i++) {
            names.add(String.format("fleet%04d", i));
            each.add(scripts.resolve(SCRIPTS.get(i % SCRIPTS.size()) + ".ts"));
        }
        Path listFile = list(work.resolve("bots.tsv"), names, each);
        try (Recorder rec = Recorder.start(jar, dataRoot, work.resolve("logs"), pg.fresh("record"), pg.user(), "memory",
                List.of("radium"), List.of(world()), out, "hosted-fleet")) {
            make(rec, RsaKeys.load(dataRoot), names);
            Map<String, String> summary = drive(rec, work, listFile, ticks, bots, -1);
            rec.finish();
            return summary;
        }
    }

    /** The engine's list of bots: each of {@code names} of user {@code i % USERS} on world 1, with its token and script. */
    private static Path list(Path file, List<String> names, List<Path> scripts) throws IOException {
        StringBuilder list = new StringBuilder();
        for (int i = 0; i < names.size(); i++) {
            list.append(String.join("\t", "1", "user" + i % USERS, names.get(i), token(i), scripts.get(i).toString())).append('\n');
        }
        return Files.writeString(file, list);
    }

    /** The characters {@code names}, each with its hosted token kept, none logged in. */
    private static void make(Recorder rec, RsaKeys keys, List<String> names) throws Exception {
        int bots = names.size();
        // Each character is made by a client's first login, as a player's is, then logged out. The world admits
        // five logins a tick and drops one that waited past 30 s: they come fifty at a time.
        List<Player> players = new ArrayList<>();
        for (int from = 0; from < bots; from += 50) {
            List<Player> some = new ArrayList<>();
            for (String name : names.subList(from, Math.min(bots, from + 50))) {
                Player p = new Player(name, rec.connect(1));
                p.login(PASSWORD, keys);
                some.add(p);
            }
            for (int i = 0; i < 40 && !some.stream().allMatch(Player::loggedIn); i++) {
                rec.step();
            }
            assertTrue(some.stream().allMatch(Player::loggedIn), "every character made");
            players.addAll(some);
        }
        // A logout is refused within ten seconds of the world's start.
        rec.steps(20);
        for (Player p : players) {
            p.logout();
        }
        for (int i = 0; i < 20 && !players.stream().allMatch(p -> p.conn.serverClosed()); i++) {
            rec.step();
        }
        assertTrue(players.stream().allMatch(p -> p.conn.serverClosed()), "every character logged out");
        // Their final saves free their sessions.
        rec.steps(20);
        for (int i = 0; i < bots; i++) {
            rec.hostedToken(1, names.get(i), token(i));
        }
    }

    @Test
    void a_sigterm_lets_every_bot_go_with_its_memory_and_a_run_started_again_takes_them_up_where_they_stood() throws Exception {
        int bots = 4;
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-fleet-term");
        try (LocalPostgres pg = LocalPostgres.start()) {
            String database = pg.fresh("record");
            List<String> names = new ArrayList<>();
            for (int i = 0; i < bots; i++) {
                names.add(String.format("sleeper%04d", i));
            }
            Path counts = Files.writeString(work.resolve("counts.ts"), COUNTS);
            Path resumes = Files.writeString(work.resolve("resumes.ts"), RESUMES);
            try (Recorder rec = Recorder.start(jar, dataRoot, work.resolve("logs"), database, pg.user(), "memory", List.of("radium"),
                    List.of(world()), work.resolve("recorded"), "hosted-fleet-term")) {
                make(rec, RsaKeys.load(dataRoot), names);
                Map<String, String> first = drive(rec, work, list(work.resolve("first.tsv"), names, java.util.Collections.nCopies(bots, counts)),
                        1000, bots, 60);
                assertEquals("0", first.get("faults"), "the first run: " + first);
                assertTrue(Long.parseLong(first.get("ran")) >= (long) bots * 10, "the bots ran before the SIGTERM: " + first);
                int ticks = 100;
                Map<String, String> second = drive(rec, work, list(work.resolve("second.tsv"), names,
                        java.util.Collections.nCopies(bots, resumes)), ticks, bots, -1);
                assertEquals("0", second.get("faults"), "the second run: " + second);
                assertEquals("false", second.get("wrong"), "every seat left by its logout: " + second);
                assertTrue(Long.parseLong(second.get("ran")) >= (long) bots * ticks * 9 / 10,
                        "no bot stopped at its first tick: each took up its memory: " + second);
                // Their logouts' saves.
                rec.steps(20);
                try (java.sql.Connection c = java.sql.DriverManager.getConnection(database, pg.user(), null);
                        java.sql.ResultSet rs = c.createStatement().executeQuery("SELECT (SELECT count(*) FROM hosted_memory),"
                                + " (SELECT count(*) FROM hosted_world_memory)")) {
                    assertTrue(rs.next());
                    assertEquals(bots, rs.getInt(1), "each bot's memory written with its character");
                    assertEquals(USERS, rs.getInt(2), "each user's on the world");
                }
                rec.finish();
            }
        } finally {
            delete(work);
        }
    }

    /** Asks trade0001 to trade, offers its tinderbox for what it offers, and accepts and confirms once it has. */
    private static final String SELLER = """
            export const scriptConfig: ScriptConfig = {};

            export function onTick(): Action {
                const w = bot.tradeWindow;
                if (w === undefined) {
                    if (bot.count(ItemId.TINDERBOX) == 0) return idle();
                    const p = bot.player("trade0001");
                    return p === undefined ? idle() : bot.tradeWith(p);
                }
                if (w.screen == "offer") {
                    if (w.ours.length == 0) return bot.offer(ItemId.TINDERBOX, 1);
                    if (w.theirs.length == 0 || w.accepted) return idle();
                    return bot.acceptTrade();
                }
                return w.accepted ? idle() : bot.acceptTrade();
            }
            """;
    /** Answers trade0000's request, offers its cooked meat, and accepts once trade0000 has. */
    private static final String BUYER = """
            export const scriptConfig: ScriptConfig = {};

            export function onTick(): Action {
                const w = bot.tradeWindow;
                if (w === undefined) {
                    if (bot.count(ItemId.COOKEDMEAT) == 0) return idle();
                    for (const r of bot.tradeRequests) {
                        for (const p of bot.players([r.name])) return bot.tradeWith(p);
                    }
                    return idle();
                }
                if (w.screen == "offer") {
                    if (w.ours.length == 0) return bot.offer(ItemId.COOKEDMEAT, 1);
                    if (!w.theyAccepted || w.accepted) return idle();
                    return bot.acceptTrade();
                }
                return w.accepted ? idle() : bot.acceptTrade();
            }
            """;

    @Test
    void two_hosted_seats_trade_each_other_their_items_moved_as_saved() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-fleet-trade");
        try (LocalPostgres pg = LocalPostgres.start()) {
            String database = pg.fresh("record");
            List<String> names = List.of("trade0000", "trade0001");
            Path seller = Files.writeString(work.resolve("seller.ts"), SELLER);
            Path buyer = Files.writeString(work.resolve("buyer.ts"), BUYER);
            try (Recorder rec = Recorder.start(jar, dataRoot, work.resolve("logs"), database, pg.user(), "memory", List.of("radium"),
                    List.of(world()), work.resolve("recorded"), "hosted-fleet-trade")) {
                make(rec, RsaKeys.load(dataRoot), names);
                try (java.sql.Connection c = java.sql.DriverManager.getConnection(database, pg.user(), null);
                        java.sql.PreparedStatement p = c.prepareStatement("UPDATE characters SET inv_item = ARRAY[?],"
                                + " inv_amount = '{1}', inv_noted = '{f}', inv_worn = '{f}'"
                                + " WHERE account_id = (SELECT id FROM accounts WHERE username = ?)")) {
                    for (Object[] each : new Object[][] {{TINDERBOX, "trade0000"}, {COOKEDMEAT, "trade0001"}}) {
                        p.setInt(1, (Integer) each[0]);
                        p.setString(2, (String) each[1]);
                        assertEquals(1, p.executeUpdate(), "the stored inventory of " + each[1]);
                    }
                }
                Map<String, String> run = drive(rec, work, list(work.resolve("trade.tsv"), names, List.of(seller, buyer)), 200, 2, -1);
                assertEquals("0", run.get("faults"), "no script faulted: " + run);
                assertEquals("false", run.get("wrong"), "every seat left by its logout: " + run);
                // Their logouts' saves.
                rec.steps(20);
                try (java.sql.Connection c = java.sql.DriverManager.getConnection(database, pg.user(), null);
                        java.sql.ResultSet rs = c.createStatement().executeQuery("SELECT a.username, ch.inv_item FROM characters ch"
                                + " JOIN accounts a ON a.id = ch.account_id ORDER BY a.username")) {
                    Map<String, List<Integer>> held = new TreeMap<>();
                    while (rs.next()) {
                        held.put(rs.getString(1), List.of((Integer[]) rs.getArray(2).getArray()));
                    }
                    assertEquals(Map.of("trade0000", List.of(COOKEDMEAT), "trade0001", List.of(TINDERBOX)), held,
                            "the tinderbox and the cooked meat changed hands");
                }
                rec.finish();
            }
        } finally {
            delete(work);
        }
    }

    private static final int TINDERBOX = 166;
    private static final int COOKEDMEAT = 132;

    /** A script that stands idle. */
    private static final String IDLES = """
            export const scriptConfig: ScriptConfig = {};

            export function onTick(): Action {
                return idle();
            }
            """;

    @Test
    void a_bot_its_row_wants_running_is_started_by_its_world_and_logs_out_once_its_row_wants_it_no_more() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-desired");
        try (LocalPostgres pg = LocalPostgres.start()) {
            String database = pg.fresh("record");
            String name = "desired0001";
            try (Recorder rec = Recorder.start(jar, dataRoot, work.resolve("logs"), database, pg.user(), "memory", List.of("radium"),
                    List.of(world()), work.resolve("recorded"), "hosted-desired");
                    java.sql.Connection db = java.sql.DriverManager.getConnection(database, pg.user(), null)) {
                db.setAutoCommit(true);
                make(rec, RsaKeys.load(dataRoot), List.of(name));
                wantRunning(db, name, IDLES);
                Engine e = Engine.start(rec, work, List.of());
                try {
                    e.until(() -> state(db).equals("running"), 200, "the world starts the bot its row wants: " + state(db));
                    assertEquals("2", one(db, "SELECT count(*) FROM session_tokens WHERE kind = 'hosted' AND account_id ="
                            + " (SELECT id FROM accounts WHERE username = '" + name + "')"), "the world minted the bot a token of its own");
                    try (java.sql.Statement st = db.createStatement()) {
                        st.executeUpdate("UPDATE hosted_bots SET desired = 'stopped'");
                    }
                    e.until(() -> state(db).equals("stopped"), 200, "the bot logs out once its row wants it no more: " + state(db));
                    assertEquals("stopped", one(db, "SELECT desired FROM hosted_bots"), "a stop wants it stopped");
                } finally {
                    e.end();
                }
                rec.finish();
            }
        } finally {
            delete(work);
        }
    }

    /** A script that counts its ticks, and logs out once at its thirtieth. */
    private static final String LEAVES = """
            export const scriptConfig: ScriptConfig = {};

            let ticks = 0;
            let asked = false;

            export function onTick(): Action {
                ticks += 1;
                if (ticks >= 30 && !asked) {
                    asked = true;
                    return bot.logout();
                }
                return idle();
            }
            """;

    @Test
    void a_bot_its_world_logs_out_stops_its_script_and_a_start_runs_it_afresh() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-logged-out");
        try (LocalPostgres pg = LocalPostgres.start()) {
            String database = pg.fresh("record");
            String name = "loggedout1";
            try (Recorder rec = Recorder.start(jar, dataRoot, work.resolve("logs"), database, pg.user(), "memory", List.of("radium"),
                    List.of(world()), work.resolve("recorded"), "hosted-logged-out");
                    java.sql.Connection db = java.sql.DriverManager.getConnection(database, pg.user(), null)) {
                db.setAutoCommit(true);
                make(rec, RsaKeys.load(dataRoot), List.of(name));
                wantRunning(db, name, LEAVES);
                Engine e = Engine.start(rec, work, List.of());
                try {
                    e.until(() -> state(db).equals("running"), 200, "the world starts the bot: " + state(db));
                    e.until(() -> state(db).equals("stopped"), 200, "the bot logs itself out: " + state(db));
                    assertEquals("Logged out", one(db, "SELECT reason FROM hosted_bots"), "stopped by its own logout");
                    assertEquals("stopped", one(db, "SELECT desired FROM hosted_bots"), "no login again unasked");
                    try (java.sql.Statement st = db.createStatement()) {
                        st.executeUpdate("UPDATE hosted_bots SET desired = 'running', generation = generation + 1, state = 'starting'");
                    }
                    e.until(() -> state(db).equals("running"), 200, "a start logs it in again: " + state(db));
                    // Its variables went with its logout: run afresh, it logs out again at its thirtieth tick.
                    e.until(() -> state(db).equals("stopped"), 200, "run afresh, it logs itself out again: " + state(db));
                    assertEquals("Logged out", one(db, "SELECT reason FROM hosted_bots"));
                } finally {
                    e.end();
                }
                rec.finish();
            }
        } finally {
            delete(work);
        }
    }

    /** {@code name}'s bot running {@code script}, wanted running. */
    private static void wantRunning(java.sql.Connection db, String name, String script) throws Exception {
        String[] compiled = compile(script);
        try (java.sql.PreparedStatement p = db.prepareStatement("INSERT INTO hosted_bots (character_id, user_id, realm, world,"
                + " entry, files, ir, ir_sha256, interests, desired, state, sources, api) SELECT ch.id, a.user_id, ch.realm, 1, 'main.ts',"
                + " '{}', ?, sha256(convert_to(?, 'UTF8')), ?, 'running', 'starting', '{}', ?"
                + " FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = ?")) {
            p.setString(1, compiled[0]);
            p.setString(2, compiled[0]);
            p.setInt(3, Integer.parseInt(compiled[1]));
            p.setInt(4, Integer.parseInt(compiled[2]));
            p.setString(5, name);
            assertEquals(1, p.executeUpdate());
        }
    }

    /** The bot's state as its row has it. */
    private static String state(java.sql.Connection db) {
        try {
            return one(db, "SELECT state FROM hosted_bots");
        } catch (java.sql.SQLException e) {
            throw new IllegalStateException(e);
        }
    }

    private static String one(java.sql.Connection db, String sql) throws java.sql.SQLException {
        try (java.sql.Statement s = db.createStatement(); java.sql.ResultSet r = s.executeQuery(sql)) {
            return r.next() ? r.getString(1) : "";
        }
    }

    /** {@code script} as main.ts, compiled by the bot-lang compiler the website runs: its IR and its interests. */
    private static String[] compile(String script) throws Exception {
        Process p = new ProcessBuilder(System.getProperty("fastrsc.botCompiler")).redirectError(ProcessBuilder.Redirect.INHERIT).start();
        var mapper = tools.jackson.databind.json.JsonMapper.builder().build();
        try (OutputStream in = p.getOutputStream()) {
            in.write(mapper.writeValueAsBytes(Map.of("files", Map.of("main.ts", script), "entry", "main.ts")));
        }
        var answer = mapper.readTree(p.getInputStream().readAllBytes());
        assertEquals(0, p.waitFor());
        assertTrue(answer.has("ir"), answer.toString());
        return new String[] {answer.get("ir").asString(), answer.get("interests").asString(), answer.get("api").asString()};
    }

    /** The engine running the worlds' own bots on the world's link (no list), its standard input and output the frames. */
    private static final class Engine {
        private final Recorder rec;
        private final Process p;
        private final Path log;
        private final Recorder.Conn link;
        private final DataInputStream from;
        private final OutputStream to;
        private int answers = 1;
        private int parsed;

        private Engine(Recorder rec, Process p, Path log) throws IOException {
            this.rec = rec;
            this.p = p;
            this.log = log;
            this.link = rec.engine(1);
            this.from = new DataInputStream(p.getInputStream());
            this.to = p.getOutputStream();
        }

        static Engine start(Recorder rec, Path work, List<String> more) throws IOException {
            Path log = work.resolve("engine.log");
            List<String> command = new ArrayList<>(List.of(System.getProperty("fastrsc.hostedEngine"), "run", "--stdio",
                    "--realm", radium(), "--tables", System.getProperty("fastrsc.hostedTables"), "--defs",
                    System.getProperty("fastrsc.labDefs")));
            command.addAll(more);
            Process p = new ProcessBuilder(command).redirectError(log.toFile()).start();
            return new Engine(rec, p, log);
        }

        /** One step: the engine's answers to the world, the world's tick, its frames to the engine. */
        void step() throws IOException {
            assertTrue(advance(), "the engine runs on:\n" + Files.readString(log));
        }

        /** {@link #step}; false, and no tick, once the engine ended. */
        private boolean advance() throws IOException {
            for (int k = 0; k < answers; k++) {
                byte[] f = next(from);
                if (f == null) {
                    return false;
                }
                link.write(f);
            }
            rec.step();
            byte[] b = link.received();
            answers = 0;
            int at = parsed;
            while (b.length - parsed >= 4) {
                int len = (b[parsed] & 0xff) << 24 | (b[parsed + 1] & 0xff) << 16 | (b[parsed + 2] & 0xff) << 8 | b[parsed + 3] & 0xff;
                if (b.length - parsed - 4 < len) {
                    break;
                }
                int type = b[parsed + 4] & 0xff;
                if (type == 1 || type == 2) {
                    answers++;
                }
                parsed += 4 + len;
            }
            to.write(b, at, parsed - at);
            to.flush();
            return true;
        }

        /** Steps until {@code done}, at most {@code most} steps. */
        void until(java.util.function.BooleanSupplier done, int most, String what) throws IOException {
            for (int i = 0; i < most; i++) {
                if (done.getAsBoolean()) {
                    return;
                }
                step();
            }
            assertTrue(done.getAsBoolean(), what + "\n" + Files.readString(log));
        }

        /**
         * SIGTERM, and what the engine wrote before it ended to the world: it lets its bots go at the world's next tick,
         * so the world steps on until the engine ends.
         */
        void end() throws Exception {
            try {
                p.toHandle().destroy();
                try {
                    for (int i = 0; i < 50 && advance(); i++) {}
                } catch (IOException e) {
                    // The engine ended as its frames were written to it.
                }
                for (byte[] f; (f = next(from)) != null; ) {
                    link.write(f);
                }
                p.waitFor();
                System.out.println(Files.readString(log, StandardCharsets.UTF_8));
                link.close();
                rec.steps(2);
            } finally {
                p.destroyForcibly();
            }
        }
    }

    /** Radium's realm as the engine takes it: its walker's files and its placement. */
    private static String radium() {
        return "radium:nav=" + Path.of(System.getProperty("fastrsc.hostedNav")).resolve("radium") + ",placement="
                + Path.of(System.getProperty("fastrsc.hostedPlacement")).resolve("radium.tsv");
    }

    /**
     * The engine on the world's link, its standard input and output carrying the frames: each step's frames to it, and
     * its answers, one a WELCOME or TICK frame, to the world before the next step.
     */
    private static Map<String, String> drive(Recorder rec, Path work, Path list, int ticks, int bots, int termAt) throws Exception {
        Path log = work.resolve(list.getFileName() + ".log");
        List<String> command = new ArrayList<>(List.of(System.getProperty("fastrsc.hostedEngine"), "run", "--stdio",
                "--bots", list.toString(), "--ticks", Integer.toString(ticks), "--stats", work.resolve("stats.tsv").toString(),
                "--realm", radium(), "--tables", System.getProperty("fastrsc.hostedTables"), "--defs",
                System.getProperty("fastrsc.labDefs")));
        String threads = System.getProperty("fastrsc.hostedFleet.threads");
        if (threads != null) {
            command.addAll(List.of("--threads", threads));
        }
        ProcessBuilder pb = new ProcessBuilder(command);
        pb.redirectError(log.toFile());
        Process p = pb.start();
        Recorder.Conn link = rec.engine(1);
        DataInputStream from = new DataInputStream(p.getInputStream());
        OutputStream to = p.getOutputStream();
        int answers = 1;
        int parsed = 0;
        int steps = 0;
        long[] stepNs = new long[ticks * 2 + bots + 400];
        try {
            while (true) {
                boolean ended = false;
                for (int k = 0; k < answers; k++) {
                    byte[] f = next(from);
                    if (f == null) {
                        ended = true;
                        break;
                    }
                    link.write(f);
                }
                if (ended) {
                    break;
                }
                assertTrue(steps < stepNs.length, "the engine ended within " + stepNs.length + " ticks");
                if (steps == termAt) {
                    // SIGTERM, the process's streams left open (Process.destroy closes them).
                    assertTrue(p.toHandle().destroy(), "SIGTERM sent");
                }
                long t0 = System.nanoTime();
                rec.step();
                stepNs[steps++] = System.nanoTime() - t0;
                byte[] b = link.received();
                answers = 0;
                int at = parsed;
                while (b.length - parsed >= 4) {
                    int len = (b[parsed] & 0xff) << 24 | (b[parsed + 1] & 0xff) << 16 | (b[parsed + 2] & 0xff) << 8
                            | b[parsed + 3] & 0xff;
                    if (b.length - parsed - 4 < len) {
                        break;
                    }
                    int type = b[parsed + 4] & 0xff;
                    if (type == 1 || type == 2) {
                        answers++;
                    }
                    parsed += 4 + len;
                }
                try {
                    to.write(b, at, parsed - at);
                    to.flush();
                } catch (IOException e) {
                    if (termAt < 0 || steps <= termAt) {
                        throw e;
                    }
                    // The engine ended at the SIGTERM: what it wrote before it did goes to the world.
                    for (byte[] f; (f = next(from)) != null; ) {
                        link.write(f);
                    }
                    rec.step();
                    break;
                }
            }
            int code = p.waitFor();
            String said = Files.readString(log, StandardCharsets.UTF_8);
            System.out.println(said);
            long[] s = Arrays.copyOf(stepNs, steps);
            Arrays.sort(s);
            System.out.printf("the world's steps: %d, p50 %.1f ms, p99 %.1f ms, max %.1f ms%n", steps, s[steps / 2] / 1e6,
                    s[(steps - 1) * 99 / 100] / 1e6, s[steps - 1] / 1e6);
            assertEquals(0, code, "the engine's exit:\n" + said);
            link.close();
            rec.steps(2);
            Matcher m = SUMMARY.matcher(said);
            assertTrue(m.find(), "the engine's summary:\n" + said);
            Map<String, String> summary = new TreeMap<>();
            for (String kv : m.group(1).split(" ")) {
                String[] two = kv.split("=", 2);
                summary.put(two[0], two[1]);
            }
            return summary;
        } finally {
            p.destroyForcibly();
        }
    }

    /** The engine's next frame, its length first; null once it ended. */
    private static byte[] next(DataInputStream from) throws IOException {
        try {
            int len = from.readInt();
            byte[] f = new byte[4 + len];
            f[0] = (byte) (len >>> 24);
            f[1] = (byte) (len >>> 16);
            f[2] = (byte) (len >>> 8);
            f[3] = (byte) len;
            from.readFully(f, 4, len);
            return f;
        } catch (EOFException e) {
            return null;
        }
    }

    /** Bot {@code i}'s hosted token: twenty characters, as a password is at most. */
    private static String token(int i) {
        return String.format("HostedFleetToken%04d", i);
    }

    private static Recorder.WorldSpec world() {
        Map<String, String> o = new TreeMap<>();
        o.put("server_name", "One");
        o.put("boot_seed", "11");
        o.put("clock_origin", Long.toString(CLOCK_ORIGIN));
        o.put("session_id_sender_timer", "0");
        o.put("auto_create_accounts", "true");
        o.put("auto_create_group_id", "10");
        return new Recorder.WorldSpec(1, "One", "radium", "uranium.conf", o, 4);
    }

    private static void delete(Path dir) throws IOException {
        if (!Files.exists(dir)) {
            return;
        }
        try (Stream<Path> s = Files.walk(dir)) {
            for (Path p : s.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(p);
            }
        }
    }
}
