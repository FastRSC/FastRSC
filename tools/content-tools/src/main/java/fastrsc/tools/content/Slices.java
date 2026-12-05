package fastrsc.tools.content;

import fastrsc.harness.recording.Meta;
import fastrsc.harness.rrec.ByteSink;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Which plugin handlers each corpus file runs, read from the reference's own log of a replay of the
 * corpus: the reference logs every plugin it starts as {@code Tick N : Class.onTrigger : [data]}
 * (reference {@code PluginHandler.java:274}). A replay with one job writes one log per server name
 * ({@code <name>.log}), the boots of every file of that name one after the other in the order
 * {@code rrec verify} takes them (path order); each boot starts with {@code Default.onStartup}.
 *
 * <p>Usage: {@code Slices <corpus dir> <log dir> <out.md>}, where the log dir comes from
 * {@code rrec verify --jobs 1 --target <the corpus's reference jar> --log-dir <log dir> <corpus dir>}.
 *
 * <p>Out: per handler and per plugin class, the files that run it; the order of plugin classes that
 * opens the most files soonest (a file opens when every plugin class it runs is ported); and per file,
 * the first plugin it runs past the test fixtures.
 */
public final class Slices {

    private static final Pattern LINE = Pattern.compile("PluginHandler:\\d+ - Tick (\\d+) : (\\w+)\\.(on\\w+) : (.*)$");
    private static final Pattern COMMAND = Pattern.compile("^\\[\\[Player:[^\\]]*\\], (\\w+),");
    /** The rank command classes, every one of which runs every command an admin types (audit §4.4). */
    private static final Set<String> COMMAND_CLASSES = Set.of("Admins", "Development", "Event", "Moderator",
            "PlayerModerator", "RegularPlayer", "SuperModerator", "TestSetup");
    /** The fixture commands the harness's test capability serves (engine-skeleton, the test commands). */
    private static final Set<String> FIXTURES = Set.of("testreset", "setcachekey", "setbank");
    /**
     * Default handler methods with an empty body (Default.java): nothing to port. Their dispatch still
     * runs {@code ScriptContext.startScript}/{@code endScript}, which the runtime ports.
     */
    private static final Set<String> EMPTY_DEFAULTS = Set.of("onStartup", "onPlayerLogin", "onPlayerLogout",
            "onCatGrowth", "onWineFerment", "onCommand", "onOpNpc", "onTimedEvent", "onPlayerDeath", "onKillNpc",
            "onSpellInv", "onSpellPlayer", "onSpellNpc", "onSpellLoc", "onEscapeNpc", "onPlayerRangePlayer",
            "onPlayerRangeNpc", "onPlayerKilledPlayer");

    record Run(long tick, String cls, String method, String command) {
        String handler() {
            return cls + "." + method + (command != null ? "(::" + command + ")" : "");
        }
    }

    record FileInfo(String name, String server, long ticks, List<Run> runs, String dataRoot, long bootSeed) {}

    private Slices() {}

    public static void main(String[] args) throws IOException {
        if (args.length != 3 && args.length != 4) {
            System.err.println("usage: Slices <corpus dir> <log dir> <out.md> [command-order.tsv]");
            System.exit(2);
        }
        List<Path> files;
        try (Stream<Path> walk = Files.walk(Path.of(args[0]))) {
            files = walk.filter(p -> p.getFileName().toString().endsWith(".rrec")).sorted().toList();
        }
        Map<String, List<Path>> byServer = new LinkedHashMap<>();
        Map<Path, Long> ticks = new HashMap<>();
        Map<Path, Meta> metas = new HashMap<>();
        for (Path f : files) {
            String server;
            long n = 0;
            try (RrecReader r = RrecReader.open(f)) {
                server = null;
                for (Rec rec : r.records()) {
                    if (rec instanceof Rec.Meta m) {
                        Meta meta = Meta.parse(m.json());
                        metas.put(f, meta);
                        server = meta.serverName();
                    } else if (rec instanceof Rec.TickEnd) {
                        n++;
                    }
                }
            }
            byServer.computeIfAbsent(server, k -> new ArrayList<>()).add(f);
            ticks.put(f, n);
        }
        List<FileInfo> infos = new ArrayList<>();
        for (Map.Entry<String, List<Path>> e : byServer.entrySet()) {
            List<List<Run>> boots = boots(Path.of(args[1]).resolve(e.getKey() + ".log"));
            if (boots.size() != e.getValue().size()) {
                throw new IllegalStateException(e.getKey() + ": " + boots.size() + " boots in the log for "
                        + e.getValue().size() + " files");
            }
            for (int i = 0; i < boots.size(); i++) {
                Path f = e.getValue().get(i);
                String name = f.getFileName().toString().replaceAll("\\.rrec$", "");
                Meta meta = metas.get(f);
                infos.add(new FileInfo(name, e.getKey(), ticks.get(f), boots.get(i), meta.dataRootPath(),
                        meta.bootSeed().orElse(0)));
            }
        }
        infos.sort(Comparator.comparing(FileInfo::name));
        Files.writeString(Path.of(args[2]), report(infos, Path.of(args[0])));
        if (args.length == 4) {
            Files.writeString(Path.of(args[3]), commandOrders(infos));
        }
        System.out.printf("%d files, %d plugin runs%n", infos.size(), infos.stream().mapToInt(i -> i.runs().size()).sum());
    }

    /**
     * Per file, the order the reference tried the command plugins in for the first {@code ::testreset}:
     * every rank class blocks an admin's command, so the order their plugins started in is the
     * registry's order for {@code CommandTrigger} at that boot (reference {@code PluginHandler.java:199-217}).
     */
    private static String commandOrders(List<FileInfo> infos) {
        StringBuilder s = new StringBuilder("# file\tdata root\tboot seed\tCommandTrigger order at the first ::testreset\n");
        for (FileInfo f : infos) {
            List<String> order = new ArrayList<>();
            long tick = -1;
            for (Run r : f.runs()) {
                if (!"testreset".equals(r.command())) {
                    continue;
                }
                if (tick == -1) {
                    tick = r.tick();
                }
                if (r.tick() != tick || order.contains(r.cls())) {
                    break;
                }
                order.add(r.cls());
            }
            if (!order.isEmpty()) {
                s.append(f.name()).append('\t').append(f.dataRoot()).append('\t').append(f.bootSeed()).append('\t')
                        .append(String.join(",", order)).append('\n');
            }
        }
        return s.toString();
    }

    private static List<List<Run>> boots(Path log) throws IOException {
        List<List<Run>> out = new ArrayList<>();
        for (String line : Files.readAllLines(log)) {
            Matcher m = LINE.matcher(line);
            if (!m.find()) {
                continue;
            }
            String cls = m.group(2);
            String method = m.group(3);
            if (cls.equals("Default") && method.equals("onStartup")) {
                out.add(new ArrayList<>());
                continue;
            }
            String command = null;
            if (method.equals("onCommand")) {
                Matcher c = COMMAND.matcher(m.group(4));
                command = c.find() ? c.group(1) : "?";
            }
            out.getLast().add(new Run(Long.parseLong(m.group(1)), cls, method, command));
        }
        return out;
    }

    /** True for a run that is not content to port: the test fixtures, and default methods with empty bodies. */
    private static boolean ignored(Run r) {
        if (r.command() != null && FIXTURES.contains(r.command()) && COMMAND_CLASSES.contains(r.cls())) {
            return true;
        }
        return r.cls().equals("Default") && EMPTY_DEFAULTS.contains(r.method());
    }

    /**
     * A unit of porting: a plugin class; the default handler per trigger, whose methods are separate
     * paths into core (doors and ladders, drops, pickups, equipment); and a command per name, since every
     * rank class sees each command and the one that answers it is the work.
     */
    private static String unit(Run r) {
        if (r.command() != null && COMMAND_CLASSES.contains(r.cls())) {
            return "::" + r.command();
        }
        return r.cls().equals("Default") ? "Default." + r.method() : r.cls();
    }

    private static String report(List<FileInfo> infos, Path corpus) {
        StringWriter out = new StringWriter();
        PrintWriter w = new PrintWriter(out);
        Map<String, Set<String>> filesByHandler = new TreeMap<>();
        Map<String, Integer> runsByHandler = new TreeMap<>();
        Map<String, Set<String>> filesByUnit = new TreeMap<>();
        Map<String, Set<String>> unitsByFile = new LinkedHashMap<>();
        for (FileInfo f : infos) {
            Set<String> units = new LinkedHashSet<>();
            for (Run r : f.runs()) {
                if (ignored(r)) {
                    continue;
                }
                filesByHandler.computeIfAbsent(r.handler(), k -> new TreeSet<>()).add(f.name());
                runsByHandler.merge(r.handler(), 1, Integer::sum);
                filesByUnit.computeIfAbsent(unit(r), k -> new TreeSet<>()).add(f.name());
                units.add(unit(r));
            }
            unitsByFile.put(f.name(), units);
        }
        long none = unitsByFile.values().stream().filter(Set::isEmpty).count();
        w.println("# Plugin handlers the corpus runs");
        w.println();
        w.println("Generated by `tools/content-tools` (`Slices`) from the reference's plugin log of a replay of corpus");
        w.println("`" + corpus.getParent().getFileName() + "/" + corpus.getFileName() + "` (" + infos.size() + " files).");
        w.println("The test fixtures (`::testreset`, `::setcachekey`, which every rank command class sees) and the");
        w.println("default handler's empty methods are left out: the engine serves the first, and the second are");
        w.println("dispatched but send nothing.");
        w.println();
        w.printf("%d of %d files run no plugin past those.%n%n", none, infos.size());

        w.println("## Order of plugin classes");
        w.println();
        w.println("Greedy: each step ports the class that opens the most files not yet open (a file is open when every");
        w.println("class it runs is ported), ties broken by the files the class appears in. Engine work a file also");
        w.println("needs (bank, shops, combat, trade) is not counted here.");
        w.println();
        w.println("| Step | Class | Files it runs in | Files open after |");
        w.println("|---|---|---|---|");
        Set<String> ported = new HashSet<>();
        int open = (int) none;
        int step = 0;
        Set<String> remaining = new TreeSet<>(filesByUnit.keySet());
        while (!remaining.isEmpty()) {
            String best = null;
            int bestOpened = -1;
            int bestFiles = -1;
            for (String u : remaining) {
                Set<String> trial = new HashSet<>(ported);
                trial.add(u);
                int opened = 0;
                for (Set<String> needed : unitsByFile.values()) {
                    if (!needed.isEmpty() && trial.containsAll(needed) && !ported.containsAll(needed)) {
                        opened++;
                    }
                }
                int f = filesByUnit.get(u).size();
                if (opened > bestOpened || (opened == bestOpened && f > bestFiles)) {
                    best = u;
                    bestOpened = opened;
                    bestFiles = f;
                }
            }
            ported.add(best);
            remaining.remove(best);
            open += bestOpened;
            step++;
            w.printf("| %d | `%s` | %d | %d |%n", step, best, bestFiles, open);
        }
        w.println();

        w.println("## Handlers");
        w.println();
        w.println("| Handler | Files | Runs |");
        w.println("|---|---|---|");
        filesByHandler.entrySet().stream()
                .sorted(Comparator.comparingInt((Map.Entry<String, Set<String>> e) -> e.getValue().size()).reversed()
                        .thenComparing(Map.Entry::getKey))
                .forEach(e -> w.printf("| `%s` | %d | %d |%n", e.getKey(), e.getValue().size(), runsByHandler.get(e.getKey())));
        w.println();

        w.println("## Per file");
        w.println();
        w.println("The first plugin each file runs past the fixtures, at its tick, and every class it runs.");
        w.println();
        w.println("| File | Ticks | First | Classes |");
        w.println("|---|---|---|---|");
        for (FileInfo f : infos.stream().sorted(Comparator.comparingLong(FileInfo::ticks).thenComparing(FileInfo::name)).toList()) {
            Run first = f.runs().stream().filter(r -> !ignored(r)).findFirst().orElse(null);
            w.printf("| `%s` | %d | %s | %s |%n", f.name(), f.ticks(),
                    first == null ? "—" : "tick " + first.tick() + ": `" + first.handler() + "`",
                    String.join(", ", unitsByFile.get(f.name())));
        }
        w.flush();
        return out.toString();
    }
}
