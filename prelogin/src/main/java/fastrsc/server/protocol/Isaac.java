package fastrsc.server.protocol;

/**
 * {@code ISAACCipher} (login/ISAACCipher.java): Bob Jenkins' ISAAC, seeded with the four keys an authentic
 * client puts in its login block, the rest of the results zero, then the two-pass init (:88-96, :185-305).
 * Each direction has its own instance from the same keys (LoginPacketHandler.java:209-213); an opcode spends
 * one value, added on the way out and taken off on the way in (ISAACContainer.java:15-21).
 */
public final class Isaac {

    private static final int SIZE = 256;
    private static final int MASK = (SIZE - 1) << 2;
    private static final int RATIO = 0x9e3779b9;

    private final int[] results = new int[SIZE];
    private final int[] memory = new int[SIZE];
    private int count;
    private int a;
    private int b;
    private int c;

    public Isaac(int[] keys) {
        System.arraycopy(keys, 0, results, 0, keys.length);
        init();
    }

    /** {@code getNextValue} (ISAACCipher.java:115-121). */
    public int next() {
        if (count-- == 0) {
            isaac();
            count = SIZE - 1;
        }
        return results[count];
    }

    /** {@code ISAACContainer.encodeOpcode}. */
    public int encode(int opcode) {
        return (opcode + next()) & 0xFF;
    }

    /** {@code ISAACContainer.decodeOpcode}. */
    public int decode(int opcode) {
        return (opcode - next()) & 0xFF;
    }

    private void isaac() {
        b += ++c;
        for (int i = 0; i < SIZE; i++) {
            int x = memory[i];
            switch (i & 3) {
                case 0 -> a ^= a << 13;
                case 1 -> a ^= a >>> 6;
                case 2 -> a ^= a << 2;
                default -> a ^= a >>> 16;
            }
            a += memory[(i + SIZE / 2) & (SIZE - 1)];
            int y = memory[(x & MASK) >> 2] + a + b;
            memory[i] = y;
            b = memory[((y >> 8) & MASK) >> 2] + x;
            results[i] = b;
        }
    }

    private void init() {
        int[] s = new int[8];
        java.util.Arrays.fill(s, RATIO);
        for (int i = 0; i < 4; i++) {
            mix(s);
        }
        for (int pass = 0; pass < 2; pass++) {
            int[] source = pass == 0 ? results : memory;
            for (int i = 0; i < SIZE; i += 8) {
                for (int k = 0; k < 8; k++) {
                    s[k] += source[i + k];
                }
                mix(s);
                System.arraycopy(s, 0, memory, i, 8);
            }
        }
        isaac();
        count = SIZE;
    }

    private static void mix(int[] s) {
        s[0] ^= s[1] << 11;
        s[3] += s[0];
        s[1] += s[2];
        s[1] ^= s[2] >>> 2;
        s[4] += s[1];
        s[2] += s[3];
        s[2] ^= s[3] << 8;
        s[5] += s[2];
        s[3] += s[4];
        s[3] ^= s[4] >>> 16;
        s[6] += s[3];
        s[4] += s[5];
        s[4] ^= s[5] << 10;
        s[7] += s[4];
        s[5] += s[6];
        s[5] ^= s[6] >>> 4;
        s[0] += s[5];
        s[6] += s[7];
        s[6] ^= s[7] << 8;
        s[1] += s[6];
        s[7] += s[0];
        s[7] ^= s[0] >>> 9;
        s[2] += s[7];
        s[0] += s[1];
    }
}
