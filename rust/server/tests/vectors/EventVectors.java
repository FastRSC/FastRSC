import fastrsc.server.NotBuilt;
import fastrsc.server.event.EventStore;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.NpcDef;
import fastrsc.world.spawn.NpcLoc;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;

/**
 * Runs an event script against the Java server's own {@code EventStore} and writes what happened, which
 * tests/events.rs holds the Rust store to line by line.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/EventVectors.java run
 * rust/server/tests/vectors/events.script > rust/server/tests/vectors/events.txt}, and the same for
 * {@code events-fuzz.script}, which {@code fuzz <seed> <ops>} writes.
 *
 * <p>The script, a line an operation: {@code new} starts a store with four players (p0 to p3) and four NPCs (n0 to
 * n3); {@code ev <id> <owner> <name> <dedup> <delay> <runs>} makes an event, its runs separated by {@code |}, the last
 * repeated, each a comma-separated list of the operations below with {@code :} for the space, or {@code throw:rt},
 * {@code throw:err}, {@code throw:ub}; {@code add}, {@code upd} (addOrUpdate), {@code rm}, {@code stop},
 * {@code restart}, {@code reset} and {@code delay <id> <ticks>} act on an event; {@code pass} runs the events no player
 * owns, {@code player <k>} player k's; {@code cleanup}, {@code stopplayer <k>}, {@code admit <k>}, {@code gone <k>},
 * {@code mode stop|contain} and {@code state}. {@code evs <id> <owner> <name> <dedup> <delay> <runs> <stops>} makes an
 * event whose {@code stop()} is overridden as content's events override it: it writes {@code stopped <id>}, clears the
 * flag, then runs the operations of {@code stops}, written as one run's are.
 *
 * <p>{@code fuzzstop <seed> <ops>} writes {@code events-stop-fuzz.script}, the fuzz with such events among the others.
 */
public final class EventVectors {
    static PrintStream out;
    static EventStore store;
    static NotBuilt.Mode mode;
    static Player[] players;
    static Npc[] npcs;
    static Map<String, Ev> evs;

    static class Ev extends GameEvent {
        final String id;
        final String[] runs;
        int n;

        Ev(Mob owner, String name, Dedup dedup, long delay, String id, String runs) {
            super(owner, name, dedup, delay);
            this.id = id;
            this.runs = runs.split("\\|", -1);
        }

        @Override
        protected void run() {
            out.println("run " + id);
            String acts = runs[Math.min(n, runs.length - 1)];
            n++;
            for (String a : acts.split(",")) {
                if (!a.isEmpty() && !a.equals("nop")) {
                    exec(a.split(":"));
                }
            }
        }

        void again() {
            restart();
        }
    }

    /** An event that overrides {@code stop()}, as {@code PluginEvent} and content's events do. */
    static final class StopEv extends Ev {
        final String stops;

        StopEv(Mob owner, String name, Dedup dedup, long delay, String id, String runs, String stops) {
            super(owner, name, dedup, delay, id, runs);
            this.stops = stops;
        }

        @Override
        public void stop() {
            out.println("stopped " + id);
            super.stop();
            for (String a : stops.split(",")) {
                if (!a.isEmpty() && !a.equals("nop")) {
                    exec(a.split(":"));
                }
            }
        }
    }

    static Mob owner(String s) {
        if (s.equals("-")) {
            return null;
        }
        int k = Integer.parseInt(s.substring(1));
        return s.charAt(0) == 'p' ? players[k] : npcs[k];
    }

    static void exec(String[] a) {
        switch (a[0]) {
            case "new" -> {
                mode = NotBuilt.Mode.STOP;
                store = new EventStore(line -> out.println("log " + line),
                        () -> new NotBuilt(mode, line -> out.println("log " + line), t -> {}));
                players = new Player[4];
                npcs = new Npc[4];
                for (int k = 0; k < 4; k++) {
                    players[k] = new Player("player" + k, 1000 + k, 18, 14);
                    NpcDef def = new NpcDef("n", "d", false, 1, true, false, 0, 0, 0, "", "", 1, 1, 0, 1, 0, 0, List.of(), 1, 1, 0, 0,
                            0, 0, 0, 0);
                    npcs[k] = new Npc(k, new NpcLoc(1, 100 + k, 500, 90, 110, 490, 510), def, new int[18]);
                }
                evs = new LinkedHashMap<>();
                out.println("new");
            }
            case "ev" -> evs.put(a[1], new Ev(owner(a[2]), a[3], GameEvent.Dedup.valueOf(a[4]), Long.parseLong(a[5]), a[1], a[6]));
            case "evs" -> evs.put(a[1],
                    new StopEv(owner(a[2]), a[3], GameEvent.Dedup.valueOf(a[4]), Long.parseLong(a[5]), a[1], a[6], a[7]));
            case "add" -> out.println("add " + a[1] + " " + store.add(evs.get(a[1])));
            case "upd" -> out.println("upd " + a[1] + " " + store.addOrUpdate(evs.get(a[1])));
            case "rm" -> store.remove(evs.get(a[1]));
            case "stop" -> evs.get(a[1]).stop();
            case "restart" -> evs.get(a[1]).again();
            case "reset" -> evs.get(a[1]).resetCountdown();
            case "delay" -> evs.get(a[1]).setDelayTicks(Long.parseLong(a[2]));
            case "throw" -> {
                switch (a[1]) {
                    case "rt" -> throw new RuntimeException("boom");
                    case "err" -> throw new Error("bad");
                    default -> throw new UnsupportedOperationException("gap");
                }
            }
            case "pass" -> {
                try {
                    store.runNonPlayer();
                    out.println("pass ok");
                } catch (Throwable t) {
                    out.println("pass threw " + t);
                }
            }
            case "player" -> {
                try {
                    store.runPlayer(players[Integer.parseInt(a[1])]);
                    out.println("player ok");
                } catch (Throwable t) {
                    out.println("player threw " + t);
                }
            }
            case "cleanup" -> store.cleanup();
            case "stopplayer" -> store.stopPlayer(players[Integer.parseInt(a[1])]);
            case "admit" -> players[Integer.parseInt(a[1])].membership.admitted();
            case "gone" -> players[Integer.parseInt(a[1])].membership.ended();
            case "mode" -> mode = a[1].equals("stop") ? NotBuilt.Mode.STOP : NotBuilt.Mode.CONTAIN;
            case "state" -> {
                StringBuilder sb = new StringBuilder("tracked");
                for (GameEvent e : store.tracked()) {
                    sb.append(' ').append(((Ev) e).id);
                }
                out.println(sb);
                for (int k = 0; k < 4; k++) {
                    sb = new StringBuilder("player " + k);
                    for (GameEvent e : store.playerEvents(players[k])) {
                        sb.append(' ').append(((Ev) e).id);
                    }
                    out.println(sb);
                }
                for (Ev e : evs.values()) {
                    out.println("  " + e.id + " running=" + e.running() + " left=" + e.ticksBeforeRun() + " ran=" + e.timesRan()
                            + " delay=" + e.delayTicks() + " contains=" + store.contains(e));
                }
            }
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    static String op(Random r, boolean inRun) {
        String id = "e" + r.nextInt(10);
        int k = r.nextInt(inRun ? 100 : 60);
        if (k < 18) {
            return "add " + id;
        } else if (k < 24) {
            return "upd " + id;
        } else if (k < 34) {
            return "rm " + id;
        } else if (k < 44) {
            return "stop " + id;
        } else if (k < 49) {
            return "restart " + id;
        } else if (k < 54) {
            return "reset " + id;
        } else if (k < 60) {
            return "delay " + id + " " + r.nextInt(5);
        } else if (k < 64) {
            return "throw rt";
        } else if (k < 68) {
            return "throw err";
        } else if (k < 71) {
            return "throw ub";
        }
        return "nop";
    }

    /** A stop override's operations: none that could stop its own event again, which would never end. */
    static String stops(Random r, String id) {
        StringBuilder sb = new StringBuilder();
        int acts = r.nextInt(3);
        if (acts == 0) {
            return "nop";
        }
        for (int j = 0; j < acts; j++) {
            String a;
            do {
                a = op(r, false);
            } while (a.startsWith("stop ") || a.startsWith("throw"));
            if (j > 0) {
                sb.append(',');
            }
            sb.append(a.replace(' ', ':'));
        }
        return sb.toString();
    }

    static String def(Random r, String id) {
        String[] owners = {"-", "-", "-", "-", "n0", "n1", "n1", "p0", "p1", "p1"};
        String[] names = {"A", "A", "B", "C"};
        String[] dedups = {"ALLOW_MULTIPLE", "ONE_PER_MOB", "ONE_PER_MOB", "ONE_PER_SERVER"};
        StringBuilder runs = new StringBuilder();
        int n = 1 + r.nextInt(3);
        for (int i = 0; i < n; i++) {
            if (i > 0) {
                runs.append('|');
            }
            int acts = r.nextInt(3);
            if (acts == 0) {
                runs.append("nop");
            }
            for (int j = 0; j < acts; j++) {
                if (j > 0) {
                    runs.append(',');
                }
                runs.append(op(r, true).replace(' ', ':'));
            }
        }
        return "ev " + id + " " + owners[r.nextInt(owners.length)] + " " + names[r.nextInt(names.length)] + " "
                + dedups[r.nextInt(dedups.length)] + " " + r.nextInt(5) + " " + runs;
    }

    static String define(Random r, String id, boolean stoppers) {
        String d = def(r, id);
        if (stoppers && r.nextInt(3) != 0) {
            return "evs" + d.substring(2) + " " + stops(r, id);
        }
        return d;
    }

    static void fuzz(long seed, int ops, boolean stoppers) {
        Random r = new Random(seed);
        int since = 0;
        for (int i = 0; i < ops; i++) {
            if (i % 400 == 0) {
                out.println("new");
                out.println("admit 0");
                out.println(r.nextBoolean() ? "mode contain" : "mode stop");
                for (int e = 0; e < 10; e++) {
                    out.println(define(r, "e" + e, stoppers));
                }
            }
            int k = r.nextInt(100);
            if (k < 30) {
                out.println(op(r, false));
            } else if (k < 36) {
                out.println(define(r, "e" + r.nextInt(10), stoppers));
            } else if (k < 66) {
                out.println("pass");
            } else if (k < 80) {
                out.println("player " + r.nextInt(2));
            } else if (k < 92) {
                out.println("cleanup");
            } else if (k < 93) {
                // EventStore.stopPlayer walks the player's own list, which an override that adds or removes one of
                // its events changes under it: the scenarios stop a player's events, with overrides that do neither.
                out.println(stoppers ? "cleanup" : "stopplayer " + r.nextInt(2));
            } else if (k < 94) {
                out.println("mode " + (r.nextBoolean() ? "contain" : "stop"));
            } else {
                out.println("state");
                since = 0;
            }
            if (++since >= 8) {
                out.println("state");
                since = 0;
            }
        }
        out.println("state");
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        if (args[0].startsWith("fuzz")) {
            fuzz(Long.parseLong(args[1]), Integer.parseInt(args[2]), args[0].equals("fuzzstop"));
        } else {
            for (String line : Files.readAllLines(Path.of(args[1]))) {
                if (line.isBlank() || line.startsWith("#")) {
                    continue;
                }
                out.println("> " + line);
                exec(line.split(" "));
            }
        }
        out.flush();
    }
}
