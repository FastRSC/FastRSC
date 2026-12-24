import fastrsc.server.PluginCensus;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Stream;
import fastrsc.world.config.ConfSettings;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Runs a packet script, as {@link PacketVectors} does, against the plugins themselves: the operation {@code content}
 * puts the content module of the server's jar in place of the core's triggers, over the data root's plugin census with
 * the place the boot draws for each class, and switches on the lines of what a script changes. rust/daemon/tests/
 * content.rs holds the Rust port to it line by line, over the translated plugins.
 *
 * <p>What the module logs as it is installed is left out: each side says there what it loaded in its own words.
 *
 * <p>From the checkout, on JDK 27, with the server's jar built ({@code :server:jar}):
 * {@code java -XX:-ShowCodeDetailsInExceptionMessages -XX:-OmitStackTraceInFastThrow -Xmx1g --add-exports
 * java.base/jdk.internal.vm=ALL-UNNAMED -cp server/build/libs/fastrsc-server.jar
 * rust/server/tests/vectors/ContentVectors.java run <data root> rust/server/tests/vectors/content-smoke.script >
 * rust/server/tests/vectors/content-smoke.txt}, for each content-*.script.
 */
public final class ContentVectors {
    static boolean quiet;

    /**
     * {@code content staff [key=value ...]}: the settings' keys, whose staff switches the world and the module both get, as
     * the server's boot hands them over, and each staff row and staff line written out, a line without its time, which the
     * command handler's own report takes from the host's clock.
     */
    static void content(Path dataRoot, String[] a) throws Exception {
        Stream order = PacketVectors.world.streams.stream(Purpose.PLUGIN_ORDER, 0);
        List<Content.Plugin> plugins = new ArrayList<>();
        for (PluginCensus.Instance i : PluginCensus.instances(dataRoot.resolve("plugins.jar"))) {
            plugins.add(Content.Plugin.drawn(i, order));
        }
        java.util.Map<String, String> keys = new java.util.TreeMap<>();
        for (int i = 2; i < a.length; i++) {
            keys.put(a[i].substring(0, a[i].indexOf('=')), a[i].substring(a[i].indexOf('=') + 1));
        }
        Settings settings = Settings.read(new ConfSettings(keys), PacketVectors.world.config.game().gameTick(), true);
        if (a.length > 1) {
            PrintStream out = PacketVectors.out;
            var world = PacketVectors.world;
            world.staffSwitches = settings.staffCommands();
            world.gameLogs.tap = row -> {
                if (row.table() == fastrsc.server.persist.GameLogRow.Table.STAFF_COMMANDS) {
                    out.println("staffrow " + row.time() + " " + row.actor() + " " + row.target() + " "
                            + hex(String.valueOf(row.values())));
                }
            };
            world.opsEvents = e -> {
                if (e instanceof fastrsc.server.ops.OpsEvent.StaffCommand c) {
                    out.println("staffline " + hex(c.world()) + " " + c.group() + " " + c.player() + " "
                            + c.x() + "," + c.y() + " " + hex(c.command()));
                }
            };
        }
        var packets = PacketVectors.packets;
        quiet = true;
        packets.triggers(Content.find().orElseThrow().triggers(new Content.Engine(PacketVectors.world, settings, packets.items(),
                PacketVectors.combat, PacketVectors.actions, PacketVectors.entry, i -> PacketVectors.players[i], () -> {
                    List<fastrsc.server.model.player.Player> list = new ArrayList<>();
                    for (var q : PacketVectors.players) {
                        if (q != null) {
                            list.add(q);
                        }
                    }
                    return list;
                }, List.copyOf(plugins), packets.natives(), dataRoot, packets.shops(), packets.spells(), packets.clans(),
                packets.globalChat(), packets.chat())));
        quiet = false;
        PacketVectors.scripted = true;
    }

    static String hex(String s) {
        return java.util.HexFormat.of().formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    /** {@code staffrules capability=group ...}: the world's staff rules, the defaults with these in their place. */
    static void staffRules(String[] a) {
        java.util.Map<fastrsc.server.staff.StaffRules.Capability, Integer> min =
                new java.util.EnumMap<>(fastrsc.server.staff.StaffRules.Capability.class);
        for (int i = 1; i < a.length; i++) {
            min.put(fastrsc.server.staff.StaffRules.Capability.ofKey(a[i].substring(0, a[i].indexOf('='))),
                    Integer.parseInt(a[i].substring(a[i].indexOf('=') + 1)));
        }
        PacketVectors.world.staffRules = fastrsc.server.staff.StaffRules.with(min);
    }

    /** {@code staffindex id name group}: a character of the staff index, the name's underscores its spaces. */
    static void staffIndex(String[] a) {
        PacketVectors.world.staffIndex.put(new fastrsc.server.persist.StaffIndex.Entry(Long.parseLong(a[1]), a[2].replace('_', ' '),
                Integer.parseInt(a[3]), 0, "0.0.0.0", "0.0.0.0", 0, 0, null, null));
    }

    /**
     * {@code unregisterhook}: the world's {@code unregisterPlayer} as the server sets it (GameServer.java:322-331), the
     * script's players for the server's slots: its test and the request taken, then a line of the player, whether it was
     * taken, its end and whether it is unregistering. The logout that follows is the logout phase's, which a script does
     * not run.
     */
    static void unregisterHook() {
        PacketVectors.world.unregisterPlayer = p -> {
            boolean taken = !p.removed && !p.logoutQueued && p.index >= 0 && PacketVectors.players[p.index] == p;
            if (taken) {
                p.requestTaken();
                if (p.logoutEnd == null) {
                    p.logoutEnd = fastrsc.server.persist.LoginHistory.End.KICKED;
                }
                p.unregistering = true;
            }
            PacketVectors.out.println("unregister p" + p.index + " " + taken + " " + (p.logoutEnd == null ? "-" : p.logoutEnd.db) + " "
                    + p.unregistering);
        };
    }

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        PacketVectors.out = out;
        // The world's log, each line without its "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            private final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                if (quiet) {
                    return;
                }
                int at = text.indexOf("] tick ");
                out.println("log " + (at < 0 ? text : text.substring(text.indexOf(": ", at) + 2)));
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[1]);
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            out.println("> " + line);
            String[] a = line.split(" ");
            if (a[0].equals("content")) {
                content(dataRoot, a);
            } else if (a[0].equals("staffrules")) {
                staffRules(a);
            } else if (a[0].equals("staffindex")) {
                staffIndex(a);
            } else if (a[0].equals("unregisterhook")) {
                unregisterHook();
            } else {
                PacketVectors.exec(dataRoot, a);
            }
        }
        out.flush();
        System.exit(0);
    }
}
