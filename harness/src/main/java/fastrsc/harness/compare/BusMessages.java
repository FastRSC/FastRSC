package fastrsc.harness.compare;

import fastrsc.harness.rrec.Rec;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * A BUS record's messages (§10.11), as the deployment contract encodes what a world posted: a uvarint count, then per
 * message its addressee (0 every world), kind, whether it is keyed and if so its key and epoch (zigzag) and retire
 * flag, then its body (uvarint length, bytes).
 */
public final class BusMessages {

    /** One message, its body kept whole. */
    public record Message(int to, int kind, boolean keyed, long key, long epoch, boolean retire, byte[] body) {

        public String label() {
            return "kind " + kind + "→" + (to == 0 ? "all" : "world " + to) + (keyed ? " key " + key + "@" + epoch + (retire ? " retire" : "") : "")
                    + " (" + body.length + " B)";
        }

        boolean same(Message o) {
            return to == o.to && kind == o.kind && keyed == o.keyed && key == o.key && epoch == o.epoch && retire == o.retire
                    && Arrays.equals(body, o.body);
        }
    }

    private BusMessages() {}

    public static List<Message> decode(byte[] bytes) {
        ByteBuffer b = ByteBuffer.wrap(bytes);
        int n = (int) uvarint(b);
        List<Message> out = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            int to = (int) uvarint(b);
            int kind = (int) uvarint(b);
            boolean keyed = b.get() != 0;
            long key = 0;
            long epoch = 0;
            boolean retire = false;
            if (keyed) {
                key = unzigzag(uvarint(b));
                epoch = unzigzag(uvarint(b));
                retire = b.get() != 0;
            }
            byte[] body = new byte[(int) uvarint(b)];
            b.get(body);
            out.add(new Message(to, kind, keyed, key, epoch, retire, body));
        }
        if (b.hasRemaining()) {
            throw new IllegalArgumentException(b.remaining() + " bytes after " + n + " bus messages");
        }
        return out;
    }

    /** The finding when what a world posted in {@code tick} differs between the sides, else null; no record is no message. */
    public static Finding compare(long tick, Rec.Bus expected, Rec.Bus actual) {
        byte[] e = expected == null ? null : expected.messages();
        byte[] a = actual == null ? null : actual.messages();
        if (e == null && a == null || e != null && a != null && Arrays.equals(e, a)) {
            return null;
        }
        if (e == null || a == null) {
            if (e == null && decode(a).isEmpty() || a == null && decode(e).isEmpty()) {
                return null;
            }
        }
        List<Message> em = e == null ? List.of() : decode(e);
        List<Message> am = a == null ? List.of() : decode(a);
        int first = 0;
        while (first < em.size() && first < am.size() && em.get(first).same(am.get(first))) {
            first++;
        }
        return new Finding.Bus(tick, labels(em, first), labels(am, first), first);
    }

    private static String labels(List<Message> ms, int from) {
        if (from >= ms.size()) {
            return ms.size() + " messages, none past " + from;
        }
        List<String> out = new ArrayList<>();
        for (int i = from; i < Math.min(ms.size(), from + 3); i++) {
            out.add(ms.get(i).label());
        }
        return ms.size() + " messages, from " + from + ": " + String.join("; ", out) + (ms.size() > from + 3 ? "; …" : "");
    }

    private static long uvarint(ByteBuffer b) {
        long v = 0;
        for (int shift = 0; shift < 64; shift += 7) {
            int x = b.get() & 0xFF;
            v |= (long) (x & 0x7F) << shift;
            if ((x & 0x80) == 0) {
                return v;
            }
        }
        throw new IllegalArgumentException("a uvarint longer than 64 bits");
    }

    private static long unzigzag(long v) {
        return (v >>> 1) ^ -(v & 1);
    }
}
