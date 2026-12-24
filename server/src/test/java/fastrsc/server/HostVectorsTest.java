package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ops.Journal;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The parity vectors the Rust server's host is held to ({@code rust/server}'s {@code host} and {@code countdown}): the
 * update countdown's message and times, a log line's level and its line in the world's log file, an instant as the log
 * writes it, a live world's arguments, a data root's manifest and its differences, the settings a live world is refused
 * for, and the WebSocket path. Made here from fixed inputs, a line each, its fields tab-separated, text in hex, and held
 * to {@code rust/server/tests/vectors/host.txt}; what this makes is always written to {@code build/vectors-made}, to copy
 * over the file when it is meant to change.
 */
class HostVectorsTest {

    private static final Path FROZEN = Path.of("../rust/server/tests/vectors");
    private static final Path MADE = Path.of("build/vectors-made");
    private static final HexFormat HEX = HexFormat.of();

    private static String text(String s) {
        if (s == null) {
            return "-";
        }
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        return b.length == 0 ? "\"\"" : HEX.formatHex(b);
    }

    private static void line(StringBuilder out, String... fields) {
        out.append(String.join("\t", fields)).append('\n');
    }

    @Test
    void host(@TempDir Path dir) throws Exception {
        StringBuilder out = new StringBuilder();
        for (int seconds : new int[] {0, 1, 2, 59, 60, 61, 62, 119, 120, 121, 125, 3600, 3661, 86_399, -1, -61, Integer.MAX_VALUE}) {
            for (String reason : new String[] {null, "", "a new quest", ": % %"}) {
                line(out, "update", String.valueOf(seconds), text(reason), text(Countdown.updateMessage(seconds, reason)));
            }
            line(out, "time", String.valueOf(seconds), text(Countdown.formatTime(seconds)));
        }
        for (int time : new int[] {9, 10, 599, 600, 3599, 3600, 3609, 3660, 14_639, 36_000, 360_000}) {
            line(out, "time", String.valueOf(time), text(Countdown.formatTime(time)));
        }

        String[] lines = {"ERROR: the WebSocket listener on port 1 is not started", "game thread died: x", "exception in server tick: x",
                "Exception in Server run(): x", "Error executing login executor run(): x", "Errors", "could not start the stop's countdown: x",
                "let go", "letter", "fenced: another boot", "[w] tick 3: could not read", "world 1: could not reach the store",
                "the store refused the row", "refused the row", "the backbone: a beat failed", "NOT BUILT, contained: x", "UNREACHABLE, contained: x",
                "Tick 3 is late: slip 65ms, took 0ms", "Tick 3 1285ms behind. Skipping 2", "Packet 3 flood", "content: a plugin threw",
                "the store is out of reach", "the store beat again after 3 s", "the store is reached again", "the store answers again",
                "summary players=0 ticks=93", "Loaded 0 banned IPs.", "tick", "", " ERROR", "error", "WARNING public_clients_only is on",
                "ALERT stopping the world for a programming bug: x", "Server shutdown requested", "listening"};
        for (String l : lines) {
            Journal.Level level = Journal.level(l);
            line(out, "level", text(l), level.name(), level.prefix());
        }
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        ServerLog log = new ServerLog(dir.resolve("vectors.log"), sink, "Vectors", ServerLog.HELD);
        for (String l : lines) {
            log.line(l);
        }
        log.line("caf\u00e9 \u2603 \ud83d\ude00");
        log.close();
        for (String l : sink.toString(StandardCharsets.UTF_8).split(System.lineSeparator(), -1)) {
            if (!l.isEmpty()) {
                Instant.parse(l.substring(0, l.indexOf(' ')));
                line(out, "logged", text(l.substring(l.indexOf(' ') + 1)));
            }
        }
        for (String name : new String[] {"RuneScape", " My World ", "Open RSC  Cabbage", "\u00c9T\u00c9", "embedded1"}) {
            ServerLog named = new ServerLog(dir.resolve("logs"), name);
            line(out, "logfile", text(name), text(named.path().getFileName().toString()));
            named.close();
        }
        long[][] instants = {{0, 0}, {0, 1}, {0, 1_000}, {0, 1_000_000}, {0, 999_999_999}, {0, 120_000_000}, {0, 123_456_000},
                {1, 500_000}, {59, 0}, {86_399, 999_000_000}, {86_400, 0}, {951_782_400, 0}, {951_868_799, 5}, {1_709_164_800, 0},
                {1_709_251_199, 0}, {1_797_638_400, 123_456_789}, {4_102_444_800L, 0}, {253_402_300_799L, 0}, {253_402_300_800L, 0},
                {-1, 0}, {-1, 999_999_999}, {-86_400, 0}, {-2_208_988_800L, 0}, {-62_135_596_800L, 0}, {-62_135_596_801L, 0},
                {-62_167_219_200L, 0}, {-62_167_219_201L, 0}, {-93_692_592_000L, 0}, {32_503_680_000L, 10}, {1_000_000_000_000L, 0}};
        for (long[] i : instants) {
            line(out, "instant", String.valueOf(i[0]), String.valueOf(i[1]), Instant.ofEpochSecond(i[0], i[1]).toString());
        }

        String conf = "store_host: localhost:5432\nstore_database: live\nserver_port: 43594\nserver_port: 1 # the first line keeps it\n"
                + "  spaced  :  value with spaces  \n# a comment\nempty:\n";
        Path file = dir.resolve("live.conf");
        Files.writeString(file, conf);
        line(out, "argsfile", text(conf));
        String f = file.toString();
        for (String[] args : new String[][] {{}, {"a=b"}, {"a=b", "a=c"}, {" a = b "}, {"a=b=c"}, {"a="}, {"=x"}, {"store_host"}, {""},
                {"--overrides"}, {"--overrides", f}, {"--overrides", f, "server_port=43595", "world_number = 2"},
                {"server_port=43595", "--overrides", f}, {"a=1", "--overrides"}, {"--overrides", f, "--overrides", f, "empty=no"},
                {"--overrides=x"}, {"k\u00e9y=v\u00e4l"}}) {
            List<String> named = new ArrayList<>();
            for (String a : args) {
                named.add(a.equals(f) ? "FILE" : text(a));
            }
            String got;
            try {
                got = "ok\t" + text(new TreeMap<>(Main.overrides(List.of(args))).toString());
            } catch (IllegalArgumentException e) {
                got = "refused\t" + text(e.getMessage());
            }
            line(out, "args", String.valueOf(args.length), String.join("\t", named), got);
        }

        String sha = "ab".repeat(32);
        String[] manifests = {"source\tS\njar\tJ\n", "# a comment\n\nsource\tS\njar\tJ\nfile\t" + sha + "\ta/b.txt\nfile\t" + sha + "\tc\n",
                "source\tS\r\njar\tJ\r\n", "jar\tJ\n", "source\tS\n", "", "source\tS\njar\tJ\nfile\t" + sha + "\n",
                "source\tS\njar\tJ\nfile\tzz\ta\n", "source\tS\njar\tJ\nfile\t" + sha.toUpperCase() + "\ta\n",
                "source\tS\njar\tJ\nfile\t" + sha + "\ta\nfile\t" + sha + "\ta\n", "source\tS\njar\tJ\nfile\t" + sha + "\t../a\n",
                "source\tS\njar\tJ\nfile\t" + sha + "\ta//b\n", "source\tS\njar\tJ\nfile\t" + sha + "\t/a\n",
                "source\tS\njar\tJ\nfile\t" + sha + "\ta/./b\n", "source\tS\njar\tJ\nfile\t" + sha + "\ta\\b\n", "source\tS\tT\njar\tJ\n",
                "source\t\njar\tJ\n", "what\tS\n", "source\tS\njar\tJ\nfile\t" + sha + "\ta\textra\n", "source S\njar\tJ\n",
                "source\tS\njar\tJ\nsource\tT\n", " # not a comment\n"};
        for (String m : manifests) {
            Path root = Files.createTempDirectory(dir, "manifest");
            Files.writeString(root.resolve(DataRootManifest.FILE), m);
            String got;
            try {
                DataRootManifest read = DataRootManifest.read(root);
                got = "ok\t" + text(read.source()) + "\t" + text(read.jar()) + "\t" + text(read.files().toString());
            } catch (IllegalArgumentException e) {
                got = "refused\t" + text(e.getMessage());
            }
            line(out, "manifest", text(m), got);
        }
        // A data root against its manifest: a file missing, changed, and under conf/ not listed.
        Path root = Files.createDirectories(dir.resolve("root"));
        Map<String, String> files = new LinkedHashMap<>();
        for (String path : new String[] {"client.pem", "plugins.jar", "conf/server/a.txt", "conf/server/data/b.bin", "conf/z", "top.conf"}) {
            Files.createDirectories(root.resolve(path).getParent());
            Files.writeString(root.resolve(path), "the file " + path);
            files.put(path, DataRootManifest.sha256(root.resolve(path)));
            line(out, "sha", text("the file " + path), files.get(path));
        }
        DataRootManifest manifest = new DataRootManifest(DataRootManifest.SOURCE, DataRootManifest.JAR, new TreeMap<>(files));
        manifest.write(root);
        line(out, "written", text(Files.readString(root.resolve(DataRootManifest.FILE))));
        line(out, "differences", "0", text(String.join("|", manifest.differences(root))));
        Files.delete(root.resolve("plugins.jar"));
        Files.writeString(root.resolve("conf/server/a.txt"), "changed");
        Files.writeString(root.resolve("conf/server/new.txt"), "new");
        Files.createDirectories(root.resolve("conf/deep/er"));
        Files.writeString(root.resolve("conf/deep/er/new.txt"), "new");
        Files.writeString(root.resolve("ipbans.txt"), "the deployment's");
        Files.writeString(root.resolve("top.conf"), "changed");
        line(out, "differences", "1", text(String.join("|", manifest.differences(root))));

        String[][] confs = {{}, {"want_reset_event", "true"}, {"want_experience_elixirs", "true"}, {"want_improved_pathfinding", "true"},
                {"skip_tutorial_gives_items", "true"}, {"custom_sprites", "true"}, {"custom_sprites", "true", "want_custom_quests", "true"},
                {"custom_sprites", "true", "want_openpk_points", "true"},
                {"custom_sprites", "true", "want_custom_quests", "true", "form_fitting_chainmail", "true"},
                {"custom_sprites", "true", "want_custom_quests", "true", "form_fitting_chainmail", "true", "want_equipment_tab", "true"},
                {"max_walking_speed", "1"}, {"max_walking_speed", "2"}, {"want_discord_bot", "true", "server_name", "Tokened"},
                {"want_discord_bot", "true", "server_name", "Tokenless"},
                {"want_reset_event", "true", "want_experience_elixirs", "true", "max_walking_speed", "3", "skip_tutorial_gives_items", "true"}};
        Path data = Files.createDirectories(dir.resolve("data"));
        Files.writeString(data.resolve("Tokened.tok"), "t");
        for (String[] c : confs) {
            Map<String, String> keys = new TreeMap<>();
            for (int i = 0; i < c.length; i += 2) {
                keys.put(c[i], c[i + 1]);
            }
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().override(keys), data, "vectors");
            line(out, "unsupported", text(keys.toString()), text(String.join("|", UnsupportedSettings.refusals(config, data))));
        }
        for (String path : new String[] {null, "", "/", "/ws", "/a/b", "/a.b_c~d-e/F9", "ws", "/a/", "//", "/a//b", "/a?b", "/a%20b", "/a b",
                " /ws ", "/\u00e9"}) {
            Map<String, String> keys = new TreeMap<>();
            if (path != null) {
                keys.put("ws_server_path", path);
            }
            String got;
            try {
                got = "ok\t" + text(Settings.wsServerPath(ConfSettings.empty().override(keys)));
            } catch (ConfigException e) {
                got = "refused\t" + text(e.getMessage());
            }
            line(out, "wspath", text(path), got);
        }
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve("host.txt");
        Files.write(now, made);
        Path frozen = FROZEN.resolve("host.txt");
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(frozen)), frozen + " is not what this code makes now, " + now);
    }
}
