package fastrsc.server.protocol;

import java.util.Arrays;

/**
 * Bytes a view generator encoded for an entity, by the entity's index, kept for every later viewer while the world's
 * {@code viewEpoch} stands: what they encode reads only state no viewer's update changes. Game thread.
 */
public final class Encoded {

    private byte[][] bytes = new byte[64][];
    private int[] length = new int[64];
    /** The epoch each entry was kept at, plus one; 0 for none. */
    private int[] stamp = new int[64];

    /** Writes entry {@code i} into {@code o} when it was kept at {@code epoch}; whether it was. */
    public boolean writeTo(Outbox o, int i, int epoch) {
        if (i >= stamp.length || stamp[i] != epoch + 1) {
            return false;
        }
        o.write(bytes[i], 0, length[i]);
        return true;
    }

    /** Keeps what {@code o} holds from {@code from} on as entry {@code i} at {@code epoch}. */
    public void keep(Outbox o, int from, int i, int epoch) {
        if (i >= stamp.length) {
            int n = Math.max(stamp.length * 2, i + 1);
            bytes = Arrays.copyOf(bytes, n);
            length = Arrays.copyOf(length, n);
            stamp = Arrays.copyOf(stamp, n);
        }
        int n = o.position() - from;
        byte[] b = bytes[i];
        if (b == null || b.length < n) {
            b = bytes[i] = new byte[Math.max(n, 32)];
        }
        o.copy(from, n, b);
        length[i] = n;
        stamp[i] = epoch + 1;
    }
}
