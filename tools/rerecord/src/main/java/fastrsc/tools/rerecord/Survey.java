package fastrsc.tools.rerecord;

import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import java.nio.file.Path;
import tools.jackson.databind.node.ObjectNode;

/**
 * What a translation would keep of each source, without a server: one {@code SURVEY} line of JSON per file, with the
 * counts {@link Rerecord}'s {@code RESULT} carries and the explorer's runs ({@link Cases}).
 *
 * <p>usage: Survey &lt;client version&gt; &lt;source.rrec...&gt;
 */
public final class Survey {

    private Survey() {}

    public static void main(String[] a) throws Exception {
        int version = Integer.parseInt(a[0]);
        for (int i = 1; i < a.length; i++) {
            Path src = Path.of(a[i]);
            Meta meta = Recording.scan(src).meta();
            Path dataRoot = Path.of(meta.dataRootPath());
            Translation t = Translation.of(src, version, Client235.Rsa.load(dataRoot),
                    fastrsc.server.protocol.JagWords.load(dataRoot).good());
            ObjectNode n = Meta.JSON.createObjectNode();
            n.put("source", src.toString());
            n.put("ticks", t.ticks.size());
            n.put("conns", t.conns.size() - t.droppedConns());
            n.put("connsDropped", t.droppedConns());
            n.put("translated", t.translatedCount());
            n.put("dropped", t.droppedTotals().values().stream().mapToInt(Integer::intValue).sum());
            n.set("droppedBy", Meta.JSON.valueToTree(t.droppedTotals()));
            n.put("held", t.heldCount());
            java.util.TreeMap<Integer, Integer> sent = new java.util.TreeMap<>();
            for (Translation.Conn c : t.conns.values()) {
                for (Translation.Sent s : c.sent) {
                    sent.merge(s.opcode(), 1, Integer::sum);
                }
            }
            n.set("sent", Meta.JSON.valueToTree(sent));
            n.set("runs", Cases.tally(t, null));
            System.out.println("SURVEY " + n);
            if (Boolean.getBoolean("survey.runs")) {
                boolean commandChunk = Cases.commandChunk(t);
                for (Translation.Conn c : t.conns.values()) {
                    for (Cases.Case k : Cases.of(c, commandChunk)) {
                        Translation.Source first = k.packets().getFirst();
                        System.out.println("RUN " + c.ordinal + "\t" + k.tick() + "\t" + (k.whole() ? "whole" : k.lost() ? "lost" : "partial")
                                + "\t" + (first.command() == null ? first.opcode() : first.command()));
                    }
                }
            }
        }
    }
}
