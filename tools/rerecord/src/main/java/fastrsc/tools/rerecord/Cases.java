package fastrsc.tools.rerecord;

import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;
import java.util.regex.Pattern;
import tools.jackson.databind.node.ObjectNode;

/**
 * The coverage explorer's runs in a translated source, and what became of them in its rerecording. Each run of a case
 * starts at a {@code ::testreset} that resets the account, a case having one run or more (one per menu path); in a
 * command chunk ({@code cmd-}, {@code args-}) each command other than {@code ::testreset} is a case of one run. A run
 * is whole when none of its packets was dropped, lost when every packet but its {@code ::testreset}s was, partial
 * otherwise; it is live when its first packet was delivered while its connection's player was in the world. The
 * resets the server ran are counted by its {@code testreset OK} message (TestSetup.java:276 at b62470c93), sent last.
 */
final class Cases {

    private static final Pattern COMMAND_CHUNK = Pattern.compile("#(cmd|args)-");
    private static final byte[] OK = "testreset OK".getBytes(StandardCharsets.ISO_8859_1);

    private Cases() {}

    record Case(long tick, List<Translation.Source> packets) {

        boolean whole() {
            return packets.stream().allMatch(p -> p.dropped() == null);
        }

        boolean lost() {
            List<Translation.Source> triggers = packets.stream().filter(p -> !isReset(p)).toList();
            return !triggers.isEmpty() && triggers.stream().allMatch(p -> p.dropped() != null);
        }
    }

    static boolean isReset(Translation.Source p) {
        return p.command() != null && p.command().startsWith("testreset ");
    }

    static boolean startsCase(Translation.Source p, boolean commandChunk) {
        if (p.command() == null) {
            return false;
        }
        if (isReset(p)) {
            return !commandChunk && p.command().contains("\"reset\":true");
        }
        return commandChunk;
    }

    /** The cases of one connection, each from its first packet to the next case's. */
    static List<Case> of(Translation.Conn c, boolean commandChunk) {
        List<Case> cases = new ArrayList<>();
        List<Translation.Source> current = null;
        for (Translation.Source p : c.packets) {
            if (startsCase(p, commandChunk)) {
                current = new ArrayList<>();
                cases.add(new Case(tickOf(c, p.end()), current));
            }
            if (current != null) {
                current.add(p);
            }
        }
        return cases;
    }

    /**
     * The tick a source packet after the login ending at {@code end} was delivered before, in the translation's timeline:
     * the tick after its connection's join for one delivered by it, which {@link Translation#schedule} holds.
     */
    static long tickOf(Translation.Conn c, long end) {
        for (Rec.Deliver d : c.sourceDeliveries) {
            if (d.offset() >= end) {
                return c.joinTick != Rec.NO_TICK && d.tick() <= c.joinTick ? c.joinTick + 1 : d.tick();
            }
        }
        return Rec.NO_TICK;
    }

    /**
     * The cases, the drops among their packets, and, with a rerecording, how many were live and how many resets the
     * server acknowledged.
     */
    static boolean commandChunk(Translation t) {
        return COMMAND_CHUNK.matcher(t.scan.meta().leaseField("test")).find();
    }

    static ObjectNode tally(Translation t, Recording r) {
        boolean commandChunk = commandChunk(t);
        int total = 0;
        int whole = 0;
        int partial = 0;
        int lost = 0;
        int live = 0;
        int resets = 0;
        int resetsLive = 0;
        long oks = 0;
        int cut = 0;
        TreeMap<String, Integer> droppedInRuns = new TreeMap<>();
        for (Translation.Conn c : t.conns.values()) {
            if (!c.kept()) {
                continue;
            }
            long inWorldFrom = Long.MIN_VALUE;
            long inWorldTo = Long.MAX_VALUE;
            ConnLog log = r == null ? null : r.conns().get(c.ordinal);
            if (log != null) {
                inWorldFrom = log.join() == null ? Long.MAX_VALUE : log.join().tick();
                inWorldTo = inWorldEnd(r, log);
                oks += count(log);
                long lastSent = Rec.NO_TICK;
                for (Translation.Source p : c.packets) {
                    if (p.dropped() == null) {
                        lastSent = Math.max(lastSent, tickOf(c, p.end()));
                    }
                }
                if (lastSent != Rec.NO_TICK && lastSent > inWorldTo) {
                    cut++;
                }
            }
            for (Translation.Source p : c.packets) {
                if (isReset(p) && p.dropped() == null) {
                    resets++;
                    long k = tickOf(c, p.end());
                    if (k > inWorldFrom && k <= inWorldTo) {
                        resetsLive++;
                    }
                }
            }
            for (Case k : of(c, commandChunk)) {
                total++;
                if (k.whole()) {
                    whole++;
                } else if (k.lost()) {
                    lost++;
                } else {
                    partial++;
                }
                for (Translation.Source p : k.packets()) {
                    if (p.dropped() != null) {
                        droppedInRuns.merge(p.dropped(), 1, Integer::sum);
                    }
                }
                if (k.tick() > inWorldFrom && k.tick() <= inWorldTo && !k.lost()) {
                    live++;
                }
            }
        }
        ObjectNode n = fastrsc.harness.recording.Meta.JSON.createObjectNode();
        n.put("total", total);
        n.put("whole", whole);
        n.put("partial", partial);
        n.put("lost", lost);
        n.set("droppedInRuns", fastrsc.harness.recording.Meta.JSON.valueToTree(droppedInRuns));
        n.put("resets", resets);
        if (r != null) {
            n.put("live", live);
            n.put("resetsLive", resetsLive);
            n.put("resetsOk", oks);
            n.put("connsCut", cut);
        }
        return n;
    }

    /** The last tick the connection's player was in the world: its logout, else the server's close, else the end. */
    static long inWorldEnd(Recording r, ConnLog log) {
        long end = Long.MAX_VALUE;
        if (log.join() == null) {
            return Long.MIN_VALUE;
        }
        String who = log.username();
        for (Rec.Logout l : r.logouts()) {
            if (who != null && who.equalsIgnoreCase(l.username()) && l.unregisterTick() != Rec.NO_TICK
                    && l.unregisterTick() >= log.join().tick()) {
                end = Math.min(end, l.unregisterTick());
            }
        }
        if (log.serverClose() != null) {
            end = Math.min(end, log.serverClose().tick());
        }
        if (log.clientClose() != null) {
            end = Math.min(end, log.clientClose().tick());
        }
        return end;
    }

    /** {@code testreset OK} in the connection's outbound stream. */
    static long count(ConnLog log) {
        long n = 0;
        long size = log.outSize();
        byte[] all = log.out().copy(0, size);
        outer:
        for (int i = 0; i + OK.length <= all.length; i++) {
            for (int j = 0; j < OK.length; j++) {
                if (all[i + j] != OK[j]) {
                    continue outer;
                }
            }
            n++;
        }
        return n;
    }
}
