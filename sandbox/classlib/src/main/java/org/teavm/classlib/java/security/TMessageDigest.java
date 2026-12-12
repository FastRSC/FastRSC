// Added for fastrsc's WebAssembly world: SHA-1, SHA-256, SHA-512 and MD5 (FIPS 180-4, RFC 1321).
package org.teavm.classlib.java.security;

import java.io.ByteArrayOutputStream;

public abstract class TMessageDigest {
    private final String algorithm;
    private final ByteArrayOutputStream buffer = new ByteArrayOutputStream();

    protected TMessageDigest(String algorithm) {
        this.algorithm = algorithm;
    }

    public static TMessageDigest getInstance(String algorithm) throws TNoSuchAlgorithmException {
        switch (algorithm.toUpperCase()) {
            case "SHA-256":
                return new Sha256();
            case "SHA-512":
                return new Sha512();
            case "SHA-1":
            case "SHA1":
                return new Sha1();
            case "MD5":
                return new Md5();
            default:
                throw new TNoSuchAlgorithmException(algorithm + " MessageDigest not available");
        }
    }

    public final String getAlgorithm() {
        return algorithm;
    }

    public void update(byte b) {
        buffer.write(b);
    }

    public void update(byte[] b, int off, int len) {
        buffer.write(b, off, len);
    }

    public void update(byte[] b) {
        update(b, 0, b.length);
    }

    public byte[] digest() {
        byte[] all = buffer.toByteArray();
        buffer.reset();
        return compute(all);
    }

    public byte[] digest(byte[] b) {
        update(b);
        return digest();
    }

    public void reset() {
        buffer.reset();
    }

    public static boolean isEqual(byte[] a, byte[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        int r = 0;
        for (int i = 0; i < a.length; i++) {
            r |= a[i] ^ b[i];
        }
        return r == 0;
    }

    abstract byte[] compute(byte[] m);

    /** The message padded to {@code block} bytes with its bit length, big or little endian, in {@code lenBytes}. */
    static byte[] pad(byte[] m, int block, int lenBytes, boolean big) {
        int n = m.length + 1 + lenBytes;
        int total = (n + block - 1) / block * block;
        byte[] p = new byte[total];
        System.arraycopy(m, 0, p, 0, m.length);
        p[m.length] = (byte) 0x80;
        long bits = (long) m.length * 8;
        for (int i = 0; i < 8; i++) {
            int at = big ? total - 1 - i : total - lenBytes + i;
            p[at] = (byte) (bits >>> (8 * i));
        }
        return p;
    }

    static final class Sha256 extends TMessageDigest {
        private static final int[] K = {
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
            0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
            0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
            0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
            0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
            0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
            0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2
        };

        Sha256() {
            super("SHA-256");
        }

        @Override
        byte[] compute(byte[] m) {
            int[] h = {0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19};
            byte[] p = pad(m, 64, 8, true);
            int[] w = new int[64];
            for (int off = 0; off < p.length; off += 64) {
                for (int t = 0; t < 16; t++) {
                    int i = off + 4 * t;
                    w[t] = (p[i] & 0xff) << 24 | (p[i + 1] & 0xff) << 16 | (p[i + 2] & 0xff) << 8 | (p[i + 3] & 0xff);
                }
                for (int t = 16; t < 64; t++) {
                    int s0 = Integer.rotateRight(w[t - 15], 7) ^ Integer.rotateRight(w[t - 15], 18) ^ (w[t - 15] >>> 3);
                    int s1 = Integer.rotateRight(w[t - 2], 17) ^ Integer.rotateRight(w[t - 2], 19) ^ (w[t - 2] >>> 10);
                    w[t] = w[t - 16] + s0 + w[t - 7] + s1;
                }
                int a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
                for (int t = 0; t < 64; t++) {
                    int t1 = hh + (Integer.rotateRight(e, 6) ^ Integer.rotateRight(e, 11) ^ Integer.rotateRight(e, 25))
                            + ((e & f) ^ (~e & g)) + K[t] + w[t];
                    int t2 = (Integer.rotateRight(a, 2) ^ Integer.rotateRight(a, 13) ^ Integer.rotateRight(a, 22))
                            + ((a & b) ^ (a & c) ^ (b & c));
                    hh = g;
                    g = f;
                    f = e;
                    e = d + t1;
                    d = c;
                    c = b;
                    b = a;
                    a = t1 + t2;
                }
                h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
            }
            byte[] out = new byte[32];
            for (int i = 0; i < 8; i++) {
                for (int j = 0; j < 4; j++) {
                    out[4 * i + j] = (byte) (h[i] >>> (24 - 8 * j));
                }
            }
            return out;
        }
    }

    static final class Sha512 extends TMessageDigest {
        private static final long[] K = {
            0x428a2f98d728ae22L, 0x7137449123ef65cdL, 0xb5c0fbcfec4d3b2fL, 0xe9b5dba58189dbbcL, 0x3956c25bf348b538L,
            0x59f111f1b605d019L, 0x923f82a4af194f9bL, 0xab1c5ed5da6d8118L, 0xd807aa98a3030242L, 0x12835b0145706fbeL,
            0x243185be4ee4b28cL, 0x550c7dc3d5ffb4e2L, 0x72be5d74f27b896fL, 0x80deb1fe3b1696b1L, 0x9bdc06a725c71235L,
            0xc19bf174cf692694L, 0xe49b69c19ef14ad2L, 0xefbe4786384f25e3L, 0x0fc19dc68b8cd5b5L, 0x240ca1cc77ac9c65L,
            0x2de92c6f592b0275L, 0x4a7484aa6ea6e483L, 0x5cb0a9dcbd41fbd4L, 0x76f988da831153b5L, 0x983e5152ee66dfabL,
            0xa831c66d2db43210L, 0xb00327c898fb213fL, 0xbf597fc7beef0ee4L, 0xc6e00bf33da88fc2L, 0xd5a79147930aa725L,
            0x06ca6351e003826fL, 0x142929670a0e6e70L, 0x27b70a8546d22ffcL, 0x2e1b21385c26c926L, 0x4d2c6dfc5ac42aedL,
            0x53380d139d95b3dfL, 0x650a73548baf63deL, 0x766a0abb3c77b2a8L, 0x81c2c92e47edaee6L, 0x92722c851482353bL,
            0xa2bfe8a14cf10364L, 0xa81a664bbc423001L, 0xc24b8b70d0f89791L, 0xc76c51a30654be30L, 0xd192e819d6ef5218L,
            0xd69906245565a910L, 0xf40e35855771202aL, 0x106aa07032bbd1b8L, 0x19a4c116b8d2d0c8L, 0x1e376c085141ab53L,
            0x2748774cdf8eeb99L, 0x34b0bcb5e19b48a8L, 0x391c0cb3c5c95a63L, 0x4ed8aa4ae3418acbL, 0x5b9cca4f7763e373L,
            0x682e6ff3d6b2b8a3L, 0x748f82ee5defb2fcL, 0x78a5636f43172f60L, 0x84c87814a1f0ab72L, 0x8cc702081a6439ecL,
            0x90befffa23631e28L, 0xa4506cebde82bde9L, 0xbef9a3f7b2c67915L, 0xc67178f2e372532bL, 0xca273eceea26619cL,
            0xd186b8c721c0c207L, 0xeada7dd6cde0eb1eL, 0xf57d4f7fee6ed178L, 0x06f067aa72176fbaL, 0x0a637dc5a2c898a6L,
            0x113f9804bef90daeL, 0x1b710b35131c471bL, 0x28db77f523047d84L, 0x32caab7b40c72493L, 0x3c9ebe0a15c9bebcL,
            0x431d67c49c100d4cL, 0x4cc5d4becb3e42b6L, 0x597f299cfc657e2aL, 0x5fcb6fab3ad6faecL, 0x6c44198c4a475817L
        };

        Sha512() {
            super("SHA-512");
        }

        @Override
        byte[] compute(byte[] m) {
            long[] h = {0x6a09e667f3bcc908L, 0xbb67ae8584caa73bL, 0x3c6ef372fe94f82bL, 0xa54ff53a5f1d36f1L,
                0x510e527fade682d1L, 0x9b05688c2b3e6c1fL, 0x1f83d9abfb41bd6bL, 0x5be0cd19137e2179L};
            byte[] p = pad(m, 128, 16, true);
            long[] w = new long[80];
            for (int off = 0; off < p.length; off += 128) {
                for (int t = 0; t < 16; t++) {
                    long v = 0;
                    for (int j = 0; j < 8; j++) {
                        v = v << 8 | (p[off + 8 * t + j] & 0xff);
                    }
                    w[t] = v;
                }
                for (int t = 16; t < 80; t++) {
                    long s0 = Long.rotateRight(w[t - 15], 1) ^ Long.rotateRight(w[t - 15], 8) ^ (w[t - 15] >>> 7);
                    long s1 = Long.rotateRight(w[t - 2], 19) ^ Long.rotateRight(w[t - 2], 61) ^ (w[t - 2] >>> 6);
                    w[t] = w[t - 16] + s0 + w[t - 7] + s1;
                }
                long a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
                for (int t = 0; t < 80; t++) {
                    long t1 = hh + (Long.rotateRight(e, 14) ^ Long.rotateRight(e, 18) ^ Long.rotateRight(e, 41))
                            + ((e & f) ^ (~e & g)) + K[t] + w[t];
                    long t2 = (Long.rotateRight(a, 28) ^ Long.rotateRight(a, 34) ^ Long.rotateRight(a, 39))
                            + ((a & b) ^ (a & c) ^ (b & c));
                    hh = g;
                    g = f;
                    f = e;
                    e = d + t1;
                    d = c;
                    c = b;
                    b = a;
                    a = t1 + t2;
                }
                h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
            }
            byte[] out = new byte[64];
            for (int i = 0; i < 8; i++) {
                for (int j = 0; j < 8; j++) {
                    out[8 * i + j] = (byte) (h[i] >>> (56 - 8 * j));
                }
            }
            return out;
        }
    }

    static final class Sha1 extends TMessageDigest {
        Sha1() {
            super("SHA-1");
        }

        @Override
        byte[] compute(byte[] m) {
            int[] h = {0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0};
            byte[] p = pad(m, 64, 8, true);
            int[] w = new int[80];
            for (int off = 0; off < p.length; off += 64) {
                for (int t = 0; t < 16; t++) {
                    int i = off + 4 * t;
                    w[t] = (p[i] & 0xff) << 24 | (p[i + 1] & 0xff) << 16 | (p[i + 2] & 0xff) << 8 | (p[i + 3] & 0xff);
                }
                for (int t = 16; t < 80; t++) {
                    w[t] = Integer.rotateLeft(w[t - 3] ^ w[t - 8] ^ w[t - 14] ^ w[t - 16], 1);
                }
                int a = h[0], b = h[1], c = h[2], d = h[3], e = h[4];
                for (int t = 0; t < 80; t++) {
                    int f;
                    int k;
                    if (t < 20) {
                        f = (b & c) | (~b & d);
                        k = 0x5A827999;
                    } else if (t < 40) {
                        f = b ^ c ^ d;
                        k = 0x6ED9EBA1;
                    } else if (t < 60) {
                        f = (b & c) | (b & d) | (c & d);
                        k = 0x8F1BBCDC;
                    } else {
                        f = b ^ c ^ d;
                        k = 0xCA62C1D6;
                    }
                    int tmp = Integer.rotateLeft(a, 5) + f + e + k + w[t];
                    e = d;
                    d = c;
                    c = Integer.rotateLeft(b, 30);
                    b = a;
                    a = tmp;
                }
                h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e;
            }
            byte[] out = new byte[20];
            for (int i = 0; i < 5; i++) {
                for (int j = 0; j < 4; j++) {
                    out[4 * i + j] = (byte) (h[i] >>> (24 - 8 * j));
                }
            }
            return out;
        }
    }

    static final class Md5 extends TMessageDigest {
        private static final int[] S = {7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20,
            5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10,
            15, 21, 6, 10, 15, 21, 6, 10, 15, 21};
        private static final int[] K = new int[64];

        static {
            for (int i = 0; i < 64; i++) {
                K[i] = (int) (long) Math.floor(Math.abs(Math.sin(i + 1)) * 4294967296.0);
            }
        }

        Md5() {
            super("MD5");
        }

        @Override
        byte[] compute(byte[] m) {
            int a0 = 0x67452301, b0 = 0xefcdab89, c0 = 0x98badcfe, d0 = 0x10325476;
            byte[] p = pad(m, 64, 8, false);
            int[] w = new int[16];
            for (int off = 0; off < p.length; off += 64) {
                for (int t = 0; t < 16; t++) {
                    int i = off + 4 * t;
                    w[t] = (p[i] & 0xff) | (p[i + 1] & 0xff) << 8 | (p[i + 2] & 0xff) << 16 | (p[i + 3] & 0xff) << 24;
                }
                int a = a0, b = b0, c = c0, d = d0;
                for (int i = 0; i < 64; i++) {
                    int f;
                    int g;
                    if (i < 16) {
                        f = (b & c) | (~b & d);
                        g = i;
                    } else if (i < 32) {
                        f = (d & b) | (~d & c);
                        g = (5 * i + 1) % 16;
                    } else if (i < 48) {
                        f = b ^ c ^ d;
                        g = (3 * i + 5) % 16;
                    } else {
                        f = c ^ (b | ~d);
                        g = (7 * i) % 16;
                    }
                    f = f + a + K[i] + w[g];
                    a = d;
                    d = c;
                    c = b;
                    b = b + Integer.rotateLeft(f, S[i]);
                }
                a0 += a; b0 += b; c0 += c; d0 += d;
            }
            byte[] out = new byte[16];
            int[] h = {a0, b0, c0, d0};
            for (int i = 0; i < 4; i++) {
                for (int j = 0; j < 4; j++) {
                    out[4 * i + j] = (byte) (h[i] >>> (8 * j));
                }
            }
            return out;
        }
    }
}
