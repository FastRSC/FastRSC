package fastrsc.server.ops;

import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The inbound log on disk ({@link InboundLog}), from the command line:
 * {@code java -cp <server jar> fastrsc.server.ops.InboundTool <inbound_log_dir or segments>... [--player <name or #id>]
 * [--world <n>] [--opcode <n>] [--from <instant>] [--to <instant>] [--ticks <a>-<b>] [--limit <n>]} prints the packets
 * that match, oldest first, each with its time, world, tick, player and fields as the player's client family parses it.
 */
public final class InboundTool {

    private InboundTool() {}

    public static void main(String[] args) throws IOException {
        System.exit(run(args, System.out));
    }

    /** What a query asks for; each null or -1 matches anything. */
    record Query(String player, long playerId, int world, int opcode, Instant from, Instant to, long tickFrom, long tickTo, long limit) {

        boolean matches(int w, InboundRecords.Packet p, String name) {
            return (world < 0 || world == w) && (opcode < 0 || opcode == p.opcode())
                    && (playerId < 0 || playerId == p.databaseId()) && (player == null || player.equalsIgnoreCase(name))
                    && (from == null || p.wallMs() >= from.toEpochMilli()) && (to == null || p.wallMs() <= to.toEpochMilli())
                    && (tickFrom < 0 || p.tick() >= tickFrom) && (tickTo < 0 || p.tick() <= tickTo);
        }
    }

    static int run(String[] args, PrintStream out) throws IOException {
        List<Path> inputs = new ArrayList<>();
        String player = null;
        long playerId = -1;
        int world = -1;
        int opcode = -1;
        Instant from = null;
        Instant to = null;
        long tickFrom = -1;
        long tickTo = -1;
        long limit = Long.MAX_VALUE;
        try {
            for (int i = 0; i < args.length; i++) {
                switch (args[i]) {
                    case "--player" -> {
                        String v = args[++i];
                        if (v.startsWith("#")) {
                            playerId = Long.parseLong(v.substring(1));
                        } else {
                            player = v;
                        }
                    }
                    case "--world" -> world = Integer.parseInt(args[++i]);
                    case "--opcode" -> opcode = Integer.parseInt(args[++i]);
                    case "--from" -> from = Instant.parse(args[++i]);
                    case "--to" -> to = Instant.parse(args[++i]);
                    case "--ticks" -> {
                        String[] r = args[++i].split("-");
                        tickFrom = Long.parseLong(r[0]);
                        tickTo = r.length > 1 ? Long.parseLong(r[1]) : tickFrom;
                    }
                    case "--limit" -> limit = Long.parseLong(args[++i]);
                    default -> inputs.add(Path.of(args[i]));
                }
            }
        } catch (RuntimeException e) {
            out.println("bad arguments: " + e.getMessage());
            inputs.clear();
        }
        if (inputs.isEmpty()) {
            out.println("usage: InboundTool <inbound_log_dir or segment>... [--player <name or #id>] [--world <n>] [--opcode <n>]"
                    + " [--from <instant>] [--to <instant>] [--ticks <a>-<b>] [--limit <n>]");
            return 2;
        }
        List<Path> segments = new ArrayList<>();
        for (Path p : inputs) {
            if (Files.isDirectory(p)) {
                segments.addAll(InboundLogWriter.segments(p));
            } else {
                segments.add(p);
            }
        }
        Query q = new Query(player, playerId, world, opcode, from, to, tickFrom, tickTo, limit);
        long[] shown = {0};
        for (Path s : segments) {
            if (shown[0] >= q.limit()) {
                break;
            }
            read(s, q, out, shown);
        }
        out.println(shown[0] + " packets");
        return 0;
    }

    private static void read(Path segment, Query q, PrintStream out, long[] shown) throws IOException {
        Map<Long, String> names = new HashMap<>();
        Map<Long, Integer> families = new HashMap<>();
        int[] world = {-1};
        int[] config = {0};
        try (InputStream in = new com.github.luben.zstd.ZstdInputStream(new java.io.BufferedInputStream(Files.newInputStream(segment)))) {
            InboundRecords.read(in, r -> {
                switch (r) {
                    case InboundRecords.Segment s -> {
                        world[0] = s.world();
                        config[0] = s.configFlags();
                    }
                    case InboundRecords.Player p -> {
                        names.put(p.databaseId(), p.name());
                        families.put(p.databaseId(), p.family());
                    }
                    case InboundRecords.Lost l -> out.println("-- the log lost " + l.packets() + " packets here --");
                    case InboundRecords.Session a -> out.println("-- t" + a.tick() + " " + names.getOrDefault(a.databaseId(), "#" + a.databaseId())
                            + (a.attached() ? " attached" : " let go of") + " the session of connection " + a.ordinal() + " --");
                    case InboundRecords.Packet p -> {
                        String name = names.getOrDefault(p.databaseId(), "#" + p.databaseId());
                        if (shown[0] < q.limit() && q.matches(world[0], p, name)) {
                            shown[0]++;
                            out.println(Instant.ofEpochMilli(p.wallMs()) + " w" + world[0] + " t" + p.tick() + " " + name + " (#"
                                    + p.databaseId() + ", index " + p.index() + ") "
                                    + InboundRecords.show(p, families.getOrDefault(p.databaseId(), -1), config[0]));
                        }
                    }
                    case InboundRecords.Tick t -> {}
                }
            });
        } catch (IOException e) {
            // A segment's end that was being written as it was read, or as the world stopped: what came before stands.
            out.println("-- " + segment.getFileName() + " ends early: " + e.getMessage() + " --");
        }
    }
}
