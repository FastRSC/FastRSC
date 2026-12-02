package fastrsc.server.audit;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The audit log's reader on a small log of two runs of a world, the first ended by a death, its hour's file compressed:
 * a deliberate deviation (design §2, D-audit-log).
 */
class AuditToolTest {

    private static final long T0 = 1_763_373_600_000L;

    @TempDir
    Path dir;

    private static String move(char kind, long ms, long pass, long who, String name, int item, long amount, String cause, long pair) {
        return kind + "\t" + ms + "\t" + pass + "\t1\t" + who + "\t" + name + "\tI\t" + item + "\t0\t" + amount + "\t" + cause + "\t" + pair + "\n";
    }

    private static String taken(long ms, long pass, long who, String name, long cluster, String members, String sum) {
        return "T\t" + ms + "\t" + pass + "\t1\t" + who + "\t" + name + "\tsave\t" + cluster + "\t" + members + "\t" + sum + "\n";
    }

    private static String answer(long ms, long pass, long who, String name, String what, long cluster, String reason) {
        return "A\t" + ms + "\t" + pass + "\t1\t" + who + "\t" + name + "\t" + what + "\t" + cluster + "\t" + reason + "\n";
    }

    @BeforeEach
    void write() throws Exception {
        long w42 = AuditLog.weight(AuditLog.INVENTORY, 42, false);
        long w43 = AuditLog.weight(AuditLog.INVENTORY, 43, false);
        long w44 = AuditLog.weight(AuditLog.INVENTORY, 44, false);
        long w45 = AuditLog.weight(AuditLog.INVENTORY, 45, false);
        // The first run: alice drops five of item 42, bob takes them, both saved; bob trades them to carol, whose save is
        // written while bob's is refused; then the world dies.
        String first = "B\t" + T0 + "\t0\t1\t" + T0 + "\thand-overs\n"
                + move('H', T0 + 1000, 3, 1, "alice", 42, -5, "drop", 100)
                + move('H', T0 + 2000, 3, 2, "bob", 42, 5, "take", 100)
                + taken(T0 + 2000, 3, 1, "alice", 7, "1,2", "")
                + taken(T0 + 2000, 3, 2, "bob", 7, "1,2", "")
                + answer(T0 + 2100, 3, 1, "alice", "committed", 7, "")
                + answer(T0 + 2100, 3, 2, "bob", "committed", 7, "")
                + move('H', T0 + 3000, 5, 2, "bob", 42, -5, "trade", 101)
                + move('H', T0 + 3000, 5, 3, "carol", 42, 5, "trade", 101)
                + taken(T0 + 3000, 5, 2, "bob", 8, "2,3", "")
                + taken(T0 + 3000, 5, 3, "carol", 8, "2,3", "")
                + answer(T0 + 3100, 5, 3, "carol", "committed", 8, "")
                + answer(T0 + 3100, 5, 2, "bob", "refused", 8, "a value the schema refuses")
                + move('F', T0 + 3100, 5, 2, "bob", 42, -5, "trade", 101).replace("\n", "\tpossible-duplicate\t8\t3\n")
                + "C\t" + (T0 + 3100) + "\t5\t1\t8\tsplit\t3\t2\n"
                // erin is saved at pass 7 holding nine of item 44.
                + taken(T0 + 3200, 7, 5, "erin", 0, "", Long.toHexString(9 * w44))
                + answer(T0 + 3300, 7, 5, "erin", "committed", 0, "");
        try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(dir.resolve("my_world-20251117-10.audit.gz")))) {
            out.write(first.getBytes(StandardCharsets.ISO_8859_1));
        }
        // The second run logs movements: dave gains three of item 42 at a funnel, then two of item 43 past every funnel;
        // he logs out, is given seven more of item 42 where this world does not see it (another world, an operator),
        // and logs in again.
        long t = T0 + 3_600_000;
        String second = "B\t" + t + "\t0\t1\t" + t + "\tmovements\n"
                + taken(t + 1000, 1, 4, "dave", 0, "", Long.toHexString(11 * w42))
                + answer(t + 1100, 1, 4, "dave", "committed", 0, "")
                + move('M', t + 2000, 2, 4, "dave", 42, 3, "Fishing.onOpLoc", 0)
                + taken(t + 3000, 2, 4, "dave", 0, "", Long.toHexString(14 * w42))
                + move('M', t + 3050, 3, 4, "dave", 42, -1, "ITEM_DROP", 0)
                + answer(t + 3100, 2, 4, "dave", "committed", 0, "")
                + taken(t + 4000, 3, 4, "dave", 0, "", Long.toHexString(13 * w42 + 2 * w43))
                + answer(t + 4100, 3, 4, "dave", "committed", 0, "")
                + taken(t + 4400, 4, 4, "dave", 0, "", Long.toHexString(13 * w42 + 2 * w43)).replace("\tsave\t", "\tlogout\t")
                + answer(t + 4500, 4, 4, "dave", "committed", 0, "")
                + taken(t + 4800, 6, 4, "dave", 0, "", Long.toHexString(20 * w42 + 2 * w43))
                + answer(t + 4900, 6, 4, "dave", "committed", 0, "")
                // erin, at five of item 44, lists two at the auction house: its rows' line carries no sum, and its answer
                // comes at pass 7, the pass of erin's save in the first run; then its save at pass 7.
                + taken(t + 1200, 1, 5, "erin", 0, "", Long.toHexString(5 * w44))
                + answer(t + 1250, 1, 5, "erin", "committed", 0, "")
                + move('M', t + 2500, 6, 5, "erin", 44, -2, "engine", 0)
                + "T\t" + (t + 2500) + "\t6\t1\t5\terin\tauction\t77\t5\t\n"
                + answer(t + 2600, 7, 5, "erin", "committed", 77, "auction 1 9")
                + taken(t + 2600, 7, 5, "erin", 0, "", Long.toHexString(3 * w44))
                + answer(t + 2650, 7, 5, "erin", "committed", 0, "")
                // frank, saved holding one of item 45, logs out: his final save is told the database was out of reach,
                // and asked again is refused, the session another world's. Given four more where this world does not
                // see it, he logs in again, is saved holding five, gains one at a funnel and is saved holding six.
                + taken(t + 1300, 1, 6, "frank", 0, "", Long.toHexString(w45))
                + answer(t + 1350, 1, 6, "frank", "committed", 0, "")
                + taken(t + 1400, 2, 6, "frank", 0, "", Long.toHexString(w45)).replace("\tsave\t", "\tlogout\t")
                + answer(t + 1450, 2, 6, "frank", "unreachable", 0, "out of reach")
                + taken(t + 1500, 3, 6, "frank", 0, "", Long.toHexString(w45)).replace("\tsave\t", "\tlogout\t")
                + answer(t + 1550, 3, 6, "frank", "session-lost", 0, "world 1 no longer holds the session of frank at epoch 3")
                + taken(t + 2700, 8, 6, "frank", 0, "", Long.toHexString(5 * w45))
                + answer(t + 2750, 8, 6, "frank", "committed", 0, "")
                + move('M', t + 2800, 9, 6, "frank", 45, 1, "Fishing.onOpLoc", 0)
                + taken(t + 2900, 9, 6, "frank", 0, "", Long.toHexString(6 * w45))
                + answer(t + 2950, 9, 6, "frank", "committed", 0, "")
                + "Z\t" + (t + 5000) + "\t0\t1\t" + t + "\n"
                + "M\t" + (t + 6000) + "\t9\t1\t4\tda";
        Files.writeString(dir.resolve("my_world-20251117-11.audit"), second, StandardCharsets.ISO_8859_1);
    }

    private String tool(String... command) throws Exception {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        String[] args = new String[command.length + 2];
        args[0] = dir.toString();
        args[1] = "My World";
        System.arraycopy(command, 0, args, 2, command.length);
        assertEquals(0, AuditTool.run(args, new PrintStream(b, true, StandardCharsets.UTF_8)));
        return b.toString(StandardCharsets.UTF_8);
    }

    @Test
    void a_trace_walks_back_through_the_pairs_and_says_what_is_stored() throws Exception {
        String out = tool("trace", "carol", "42");
        String[] lines = out.split("\n");
        assertTrue(lines[1].contains("carol (#3) +5 of 42 trade pair 101 [stored]"), out);
        assertTrue(lines[2].contains("from ") && lines[2].contains("bob (#2) -5 of 42 trade pair 101 [void]"), out);
        assertTrue(lines[3].contains("which had ") && lines[3].contains("bob (#2) +5 of 42 take pair 100 [stored]"), out);
        assertTrue(lines[4].contains("from ") && lines[4].contains("alice (#1) -5 of 42 drop pair 100 [stored]"), out);
        String forward = tool("trace", "1", "42");
        assertTrue(forward.contains("to ") && forward.contains("which then ") && forward.contains("carol (#3) +5"), forward);
    }

    @Test
    void conserve_finds_the_pass_stored_for_the_taker_alone() throws Exception {
        String out = tool("conserve", "42");
        assertTrue(out.contains("passed between characters: 10"), out);
        assertTrue(out.contains("in from characters, stored: 10"), out);
        assertTrue(out.contains("out to characters, stored: 5"), out);
        assertTrue(out.contains("duplicates (stored for the taker, not for the giver): 1\n  pair 101: in stored 5, out stored 0"), out);
        assertTrue(out.contains("at the funnels, by cause (in, out):\n  Fishing.onOpLoc: +3 0\n  ITEM_DROP: +0 -1"), out);
        String early = tool("--to", "" + (T0 + 2500), "conserve", "42");
        assertTrue(early.contains("passed between characters: 5") && early.contains("duplicates (stored for the taker, not for the giver): 0"),
                early);
    }

    @Test
    void a_cluster_lists_what_to_take_back_after_a_death() throws Exception {
        String out = tool("cluster", "8");
        assertTrue(out.contains("cluster 8 was split: committed 3, refused 2"), out);
        assertTrue(out.contains("bob (#2): {refused=1}, last refused (a value the schema refuses)"), out);
        assertTrue(out.contains("possible-duplicate") && out.contains("[never settled: the world died]"), out);
        assertTrue(out.contains("take 5 of 42 back from carol (#3), or from bob (#2)"), out);
        assertTrue(out.contains("1 flagged, 1 not settled"), out);
        assertTrue(tool("cluster", "7").contains("0 flagged, 0 not settled"));
    }

    @Test
    void check_finds_the_change_no_funnel_logged() throws Exception {
        String out = tool("check", "dave");
        assertTrue(out.contains("+2 of item 43 in the inventory was not logged"), out);
        assertTrue(out.contains("dave (#4): 3 spans between committed saves, 1 that the logged changes do not explain"), out);
    }

    /**
     * A save's answer is matched to its own taking, by run, pass and cluster: an auction house operation's answer, whose
     * rows' line carries no sum, is no save's, though a save of an earlier run had its pass, which starts over at a boot.
     */
    @Test
    void check_matches_each_answer_to_its_own_save() throws Exception {
        String out = tool("check", "erin");
        assertTrue(out.contains("erin (#5): 1 spans between committed saves, 0 that the logged changes do not explain"), out);
    }

    /**
     * A save answered {@code session-lost} ends the session too: the world holds it no more, and what the character is
     * stored with may change before it logs in again here.
     */
    @Test
    void check_compares_no_span_across_a_session_lost() throws Exception {
        String out = tool("check", "frank");
        assertTrue(out.contains("frank (#6): 1 spans between committed saves, 0 that the logged changes do not explain"), out);
    }

    /** A logout's save ends the session: what the character is given before it logs in again is no span of this log's. */
    @Test
    void check_compares_no_span_across_a_logout() throws Exception {
        String out = tool("check", "dave");
        assertTrue(!out.contains("item 42"), out);
        assertTrue(!out.contains("more than one item"), out);
    }
}
