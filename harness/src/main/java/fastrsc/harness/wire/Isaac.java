package fastrsc.harness.wire;

import java.util.Arrays;

/**
 * The ISAAC stream an authentic client and the server step once per frame to code its opcode: Bob
 * Jenkins' ISAAC seeded with the four login keys in the first four result words, the rest zero
 * (ISAACCipher.java:88-96 at 273e630b6), each value taken from the top of the result block down
 * (:115-121). Both directions of a connection use their own stream seeded with the same keys
 * (LoginPacketHandler.java:209-213).
 */
public final class Isaac {

    private static final int SIZE = 256;
    private static final int RATIO = 0x9e3779b9;

    private final int[] results = new int[SIZE];
    private final int[] memory = new int[SIZE];
    private int count;
    private int a;
    private int b;
    private int c;

    public Isaac(int[] keys) {
        System.arraycopy(keys, 0, results, 0, Math.min(keys.length, SIZE));
        init();
    }

    public int next() {
        if (count-- == 0) {
            isaac();
            count = SIZE - 1;
        }
        return results[count];
    }

    /** The server's or client's coding of {@code opcode} for the next frame (ISAACContainer.java:15-17). */
    public int encode(int opcode) {
        return (opcode + next()) & 0xFF;
    }

    /** The opcode coded as {@code coded} on the next frame (ISAACContainer.java:19-21). */
    public int decode(int coded) {
        return (coded - next()) & 0xFF;
    }

    private void isaac() {
        b += ++c;
        for (int i = 0; i < SIZE; i++) {
            int x = memory[i];
            a = switch (i & 3) {
                case 0 -> a ^ (a << 13);
                case 1 -> a ^ (a >>> 6);
                case 2 -> a ^ (a << 2);
                default -> a ^ (a >>> 16);
            };
            a += memory[(i + SIZE / 2) & (SIZE - 1)];
            int y = memory[(x >> 2) & (SIZE - 1)] + a + b;
            memory[i] = y;
            b = memory[(y >> 10) & (SIZE - 1)] + x;
            results[i] = b;
        }
    }

    private void init() {
        int[] s = new int[8];
        Arrays.fill(s, RATIO);
        for (int i = 0; i < 4; i++) {
            mix(s);
        }
        for (int pass = 0; pass < 2; pass++) {
            int[] from = pass == 0 ? results : memory;
            for (int i = 0; i < SIZE; i += 8) {
                for (int j = 0; j < 8; j++) {
                    s[j] += from[i + j];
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
