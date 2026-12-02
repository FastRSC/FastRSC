package fastrsc.tools.authentic;

/**
 * ISAAC as the 235 client and server use it to shuffle opcodes: the four session keys the client
 * sends in its login block seed the results array, the rest zero, then the standard two-pass init.
 * Both directions start from the same four keys, each with its own instance
 * (net/rsc/LoginPacketHandler.java:209-213), and an opcode spends one value
 * (net/rsc/ISAACContainer.java:15-21).
 */
final class Isaac {

    private static final int SIZE = 256;
    private static final int MASK = (SIZE - 1) << 2;
    private static final int GOLDEN = 0x9e3779b9;

    private final int[] results = new int[SIZE];
    private final int[] memory = new int[SIZE];
    private int count;
    private int a;
    private int b;
    private int c;

    Isaac(int[] keys) {
        System.arraycopy(keys, 0, results, 0, keys.length);
        init();
    }

    private Isaac(Isaac other) {
        System.arraycopy(other.results, 0, results, 0, SIZE);
        System.arraycopy(other.memory, 0, memory, 0, SIZE);
        count = other.count;
        a = other.a;
        b = other.b;
        c = other.c;
    }

    Isaac copy() {
        return new Isaac(this);
    }

    /** The next value, consumed by one opcode: {@code (wire - next) & 0xFF} decodes it. */
    int next() {
        if (count-- == 0) {
            generate();
            count = SIZE - 1;
        }
        return results[count];
    }

    private void generate() {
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
        java.util.Arrays.fill(s, GOLDEN);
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
        generate();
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
