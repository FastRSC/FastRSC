import fastrsc.server.Handoff;
import fastrsc.server.NotBuilt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.Handover;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;
import java.util.concurrent.CompletableFuture;

/**
 * Runs a script of saves, links and hand-overs against the Java server's own {@code Logins}, on a store that
 * answers as the script says, and writes what the store was asked and what became of each player, which
 * tests/saves.rs holds the Rust port to line by line: each pass's saves in the order asked, with its release, its
 * kind, its group and joint and the hand-over rows it carries; the world's log; and after each step each player's
 * joint, the rows it holds and its save flags.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/SaveVectors.java <data root>
 * rust/server/tests/vectors/saves-plain.script > rust/server/tests/vectors/saves-plain.txt}
 */
public final class SaveVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 8;
    static PrintStream out;
    static GameWorld world;
    static Logins logins;
    static Player[] players;
    /** What the store answers each player's next save with: null for written. */
    static String[] failing;
    /** The groups as the store was given them, numbered from 1 in the order first seen. */
    static List<Integer> groups;
    /** Each account's login data as the store answers it: its legacy salt, or {@code none} or {@code fail}. */
    static String[] data;
    /** The bank PIN requests asked and not yet seen processed, in the order asked, and whether a script asks any. */
    static List<fastrsc.server.login.GenericRequest> pins = new ArrayList<>();
    static List<Integer> asked = new ArrayList<>();
    static int askings;
    static boolean pinning;

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static RuntimeException failure(String kind) {
        return switch (kind) {
            case "refused" -> new IllegalStateException("refused");
            case "unreachable" -> new RuntimeException(new java.sql.SQLException("out of reach", "08006"));
            default -> throw new IllegalArgumentException(kind);
        };
    }

    static String cut(String line) {
        for (String mark : new String[] {"if this world dies: ", "once it answers (", "cannot be built: "}) {
            int at = line.indexOf(mark);
            if (at >= 0) {
                return line.substring(0, at + mark.length());
            }
        }
        return line;
    }

    static int index(Player p) {
        for (int k = 0; k < PLAYERS; k++) {
            if (players[k] == p) {
                return k;
            }
        }
        throw new IllegalStateException(p.username);
    }

    static final class Store implements CharacterStore {
        @Override
        public Asked saveAll(List<ToSave> rows) {
            List<CompletableFuture<Void>> saves = new ArrayList<>();
            List<CompletableFuture<Void>> durable = new ArrayList<>();
            out.println("saveAll " + rows.size());
            for (ToSave r : rows) {
                int k = (int) (r.row().id() - 100);
                String fail = failing[k];
                failing[k] = null;
                int group = 0;
                if (r.group() != 0) {
                    if (!groups.contains(r.group())) {
                        groups.add(r.group());
                    }
                    group = groups.indexOf(r.group()) + 1;
                }
                StringBuilder b = new StringBuilder("  ").append(r.row().username()).append(r.release() ? " release" : "")
                        .append(r.periodic() ? " periodic" : "").append(" group=").append(group).append(" joint=").append(r.joint())
                        .append(" x=").append(r.row().x()).append(" cache=").append(r.row().cache().keySet()).append(" rides=");
                for (Handover h : r.handovers()) {
                    b.append(h.pass()).append('/').append(h.pair() & 0xfffff).append('/').append(h.giver()).append('>').append(h.taker())
                            .append('/').append(h.item()).append(h.noted() ? "n" : "").append('*').append(h.amount()).append('/')
                            .append(h.cause()).append(' ');
                }
                b.append(fail == null ? "-> written" : "-> " + fail);
                out.println(b);
                CompletableFuture<Void> f = fail == null ? CompletableFuture.completedFuture(null) : CompletableFuture.failedFuture(failure(fail));
                saves.add(f);
                durable.add(f);
            }
            return new Asked(saves, durable);
        }

        @Override
        public CompletableFuture<java.util.Optional<LoginData>> loginData(String username) {
            for (int k = 0; k < PLAYERS; k++) {
                if (players[k] != null && players[k].username.equals(username)) {
                    String d = data[k] == null ? "" : data[k];
                    return switch (d) {
                        case "none" -> CompletableFuture.completedFuture(java.util.Optional.empty());
                        case "fail" -> CompletableFuture.failedFuture(failure("refused"));
                        default -> CompletableFuture.completedFuture(java.util.Optional.of(new LoginData("pw", d, 0)));
                    };
                }
            }
            throw new IllegalStateException(username);
        }

        @Override
        public void close() {}

        @Override
        public CompletableFuture<java.util.Optional<fastrsc.server.persist.CharacterRow>> load(String username) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<fastrsc.server.persist.CharacterRow> create(fastrsc.server.persist.NewCharacter c) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<String>> usernames() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> save(fastrsc.server.persist.CharacterRow row) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            throw new UnsupportedOperationException();
        }
    }

    static void build(Path dataRoot, String[] a) throws Exception {
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(a[1]));
        ServerConfig config = ConfigParser.parse(raw, dataRoot, a[1]);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        players = new Player[PLAYERS];
        failing = new String[PLAYERS];
        groups = new ArrayList<>();
        data = new String[PLAYERS];
        logins = new Logins(world, new Store(), Handoff.waiting(NotBuilt.STOPPING), SkillTable.of(config), false, 0, 0, 0,
                new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return false;
                    }

                    @Override
                    public int count() {
                        return 0;
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return false;
                    }
                });
        logins.log = line -> out.println("log " + cut(line));
        // GameServer.java:453, :518: the world's filter, which a bank PIN request's IP is counted in.
        logins.filter = new fastrsc.server.net.PacketFilter(config, world::gameTime, world::wallTime, line -> out.println("log " + cut(
                String.valueOf(line))));
        logins.onDeparture(p -> {
            p.membership.ended();
            p.loggedIn = false;
            p.removed = true;
        });
        world.link = logins::link;
        // GameServer.java:318: the world's SQL lane, its failures the server log's.
        world.sql = new fastrsc.server.SqlLane(Handoff.waiting(NotBuilt.STOPPING), new Store(), world.events, line -> out.println("log "
                + cut(line)));
    }

    /** A staff command's read of the store ({@code SqlLane.read}), answered with {@code text}: its answer logged. */
    static void read(String text) {
        world.sql.read(CompletableFuture.completedFuture(text), "the script's read", (v, e) -> world.log("read " + v + " " + e));
    }

    static Object field(Object o, String name) throws Exception {
        Field f = o.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static void dump() throws Exception {
        for (int k = 0; k < PLAYERS; k++) {
            Player p = players[k];
            if (p == null) {
                continue;
            }
            StringBuilder b = new StringBuilder(p.username).append(" joint=");
            // The joint of a player that has left, its final answered, is nothing's to read.
            if (p.joint == null || p.removed && !p.departing) {
                b.append('-');
            } else {
                TreeSet<String> names = new TreeSet<>();
                for (Object m : (java.util.Set<?>) field(p.joint, "members")) {
                    names.add(((Player) m).username);
                }
                b.append(String.join("+", names));
            }
            b.append(" hand=").append(p.handovers == null ? 0 : p.handovers.size()).append(p.saving ? " saving" : "")
                    .append(p.saveAgain ? " again" : "").append(p.durableSave ? " durable" : "").append(p.removed ? " removed" : "")
                    .append(p.departing ? " departing" : "").append(" committed=").append(p.committedPass).append(" x=").append(p.x)
                    .append(" cache=").append(new TreeSet<>(p.cache.keySet()));
            out.println(b);
        }
        out.println("pass " + world.savePass + " draws " + world.streams.draws());
        if (!pinning) {
            return;
        }
        // The bank PIN requests: those processed since, each player's attribute, PIN and what it was sent.
        StringBuilder done = new StringBuilder("processed");
        for (int i = 0; i < pins.size(); i++) {
            if (pins.get(i).processed()) {
                done.append(' ').append(asked.get(i));
                pins.remove(i);
                asked.remove(i--);
            }
        }
        out.println(done);
        for (int k = 0; k < PLAYERS; k++) {
            Player p = players[k];
            if (p == null) {
                continue;
            }
            byte[] sent = p.out.take();
            out.println("pins " + p.username + " bankpin=" + p.attributes.get("bankpin") + " pin="
                    + (p.cache.containsKey("bank_pin") ? p.cache.get("bank_pin") : "-") + " sent="
                    + (sent.length == 0 ? "-" : java.util.HexFormat.of().formatHex(sent)));
        }
    }

    static void exec(Path dataRoot, String line) throws Exception {
        String[] a = line.split(" ");
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "player" -> {
                int k = n(a[1]);
                Player q = new Player(a[2], Logins.usernameToHash(a[2]), SkillTable.of(world.config).count(),
                        world.image.definitions().prayers().size());
                q.index = k;
                q.databaseId = 100 + k;
                q.password = "pw";
                q.x = 120 + k;
                q.y = 648;
                q.membership.admitted();
                q.loggedIn = true;
                java.util.Arrays.fill(q.level, 50);
                java.util.Arrays.fill(q.maxLevel, 50);
                java.util.Arrays.fill(q.xp, 101333);
                players[k] = q;
                // Logins.loaded and GameServer.join: the account fenced, the player in the world.
                Object fence = field(logins, "fence");
                var loaded = fence.getClass().getDeclaredMethod("loaded", Player.class);
                loaded.setAccessible(true);
                loaded.invoke(fence, q);
                var admitted = fence.getClass().getDeclaredMethod("admitted", Player.class);
                admitted.setAccessible(true);
                admitted.invoke(fence, q);
            }
            case "together" -> logins.together(players[n(a[1])], players[n(a[2])]);
            case "link" -> world.link.accept(players[n(a[1])], players[n(a[2])]);
            case "hand" -> world.handedOver(players[n(a[1])].databaseId, players[n(a[2])], n(a[3]), false, n(a[4]), "test", world.audit.number());
            case "pass" -> world.passed(players[n(a[1])], players[n(a[2])], n(a[3]), false, n(a[4]), "test", world.audit.number());
            case "move" -> players[n(a[1])].x = n(a[2]);
            case "save" -> {
                // GameServer.autosave.
                Player p = players[n(a[1])];
                p.durableSave = true;
                if (p.saving) {
                    p.saveAgain = true;
                } else {
                    p.saving = true;
                    logins.queueSave(p, false);
                }
            }
            case "periodic" -> {
                Player p = players[n(a[1])];
                if (!p.saving) {
                    p.saving = true;
                    logins.queuePeriodicSave(p);
                }
            }
            case "logout" -> {
                Player p = players[n(a[1])];
                p.saving = true;
                logins.queueSave(p, true);
            }
            case "fail" -> failing[n(a[1])] = a[2];
            case "ip" -> players[n(a[1])].loginIp = a[2];
            case "data" -> data[n(a[1])] = a[2];
            case "pincache" -> {
                if (a[2].equals("-")) {
                    players[n(a[1])].cache.remove("bank_pin");
                } else {
                    players[n(a[1])].cache.put("bank_pin", a[2]);
                }
            }
            case "unpin" -> players[n(a[1])].attributes.remove("bankpin");
            case "sql" -> {
                // content's submitSql: a work that logs its text, or throws it.
                String text = a[2];
                world.sql.submit(switch (a[1]) {
                    case "log" -> () -> world.log(text);
                    case "throw" -> () -> {
                        throw new IllegalStateException(text);
                    };
                    case "error" -> () -> {
                        throw new AssertionError(text);
                    };
                    case "read" -> () -> read(text);
                    default -> throw new IllegalArgumentException(line);
                });
            }
            case "sqlread" -> read(a[1]);
            case "sqlrun" -> world.sql.runBetweenTicks();
            case "pin" -> {
                pinning = true;
                pins.add(logins.verifyBankPin(players[n(a[1])], a[2]));
                asked.add(++askings);
            }
            case "pinchange" -> {
                pinning = true;
                pins.add(logins.changeBankPin(players[n(a[1])], a[2].equals("-") ? null : a[2], a[3].equals("-") ? null : a[3]));
                asked.add(++askings);
            }
            case "ticks" -> {
                for (int i = 0; i < n(a[1]); i++) {
                    world.advanceTick();
                }
            }
            case "run" -> {
                try {
                    logins.runBetweenTicks();
                } catch (RuntimeException e) {
                    out.println("threw " + e.getClass().getSimpleName());
                }
            }
            case "savenow" -> {
                List<Player> all = new ArrayList<>();
                for (int i = 2; i < a.length; i++) {
                    all.add(players[n(a[i])]);
                }
                logins.saveNow(all, (p, e) -> out.println("not saved " + p.username));
            }
            default -> throw new IllegalArgumentException(line);
        }
        out.println("> " + line);
        if (world != null && !a[0].equals("world") && !a[0].equals("player")) {
            dump();
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        // The world's log (GameWorld.log writes it to stderr) as the logins' own lines, its "[name] tick n: " cut.
        System.setErr(new PrintStream(new java.io.OutputStream() {
            final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                if (at >= 0) {
                    String rest = text.substring(at);
                    text = (text.startsWith("ALERT ") ? "ALERT " : "") + rest.substring(rest.indexOf(": ") + 2);
                }
                out.println("log " + cut(text));
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[0]);
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            if (!line.isEmpty() && !line.startsWith("#")) {
                exec(dataRoot, line);
            }
        }
        out.flush();
    }
}
