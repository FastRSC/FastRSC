package fastrsc.tools.rerecord;

import fastrsc.harness.wire.Isaac;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.Base64;
import java.util.SplittableRandom;

/**
 * What a protocol-235 client writes, as upstream's server reads it. Line references are upstream at
 * 273e630b6.
 */
final class Client235 {

    static final int VERSION = 235;
    static final int LOGIN = 0;

    /** The login block's leading byte, which the server reads as a check (LoginPacketHandler.java:152-155). */
    private static final int BLOCK_CHECK = 10;
    private static final int PASSWORD_LENGTH = 20;
    private static final int XTEA_ROUNDS = 32;
    private static final int XTEA_DELTA = 0x9e3779b9;

    private Client235() {}

    /** The world's RSA pair, from the data root's PEMs as Crypto.java:121-152 reads them. */
    record Rsa(RSAPublicKey pub, RSAPrivateKey priv) {

        static Rsa load(Path dataRoot) throws IOException {
            try {
                KeyFactory f = KeyFactory.getInstance("RSA");
                return new Rsa(
                        (RSAPublicKey) f.generatePublic(new X509EncodedKeySpec(pem(dataRoot.resolve("client.pem")))),
                        (RSAPrivateKey) f.generatePrivate(new PKCS8EncodedKeySpec(pem(dataRoot.resolve("server.pem")))));
            } catch (GeneralSecurityException e) {
                throw new IOException("the data root's RSA pair does not load", e);
            }
        }

        private static byte[] pem(Path file) throws IOException {
            StringBuilder b = new StringBuilder();
            for (String line : Files.readAllLines(file)) {
                if (!line.startsWith("-----")) {
                    b.append(line.trim());
                }
            }
            return Base64.getDecoder().decode(b.toString());
        }

        /** Textbook RSA as the server decrypts (Crypto.java:88-92): the block as a signed big-endian number. */
        byte[] encrypt(byte[] block) {
            return new BigInteger(block).modPow(pub.getPublicExponent(), pub.getModulus()).toByteArray();
        }

        byte[] decrypt(byte[] block) {
            return new BigInteger(block).modPow(priv.getPrivateExponent(), priv.getModulus()).toByteArray();
        }
    }

    /** A client's ISAAC keys and nonces, drawn from {@code random}. */
    record Secrets(int[] keys, byte[] rsaNonces, byte[] xteaNonces) {

        static Secrets draw(SplittableRandom random) {
            int[] keys = new int[4];
            for (int i = 0; i < keys.length; i++) {
                keys[i] = random.nextInt();
            }
            byte[] rsa = new byte[23];
            byte[] xtea = new byte[24];
            random.nextBytes(rsa);
            random.nextBytes(xtea);
            return new Secrets(keys, rsa, xtea);
        }
    }

    /**
     * The login packet's payload (opcode {@link #LOGIN}), as LoginPacketHandler.java:115-197 reads it: the
     * reconnect byte, the version as an int (read as two bytes and a short, :117-139), the RSA block
     * (check byte, keys, the password padded to 20, a byte it skips, 23 bytes of nonces: :148-173) and the XTEA
     * block under the keys (limit byte, 24 bytes of nonces, the username to its end: :176-189).
     */
    static byte[] loginPayload(boolean reconnecting, String username, String password, Secrets s, Rsa rsa) {
        ByteBuffer block = ByteBuffer.allocate(1 + 16 + PASSWORD_LENGTH + 1 + s.rsaNonces().length);
        block.put((byte) BLOCK_CHECK);
        for (int k : s.keys()) {
            block.putInt(k);
        }
        block.put(padded(password));
        block.put((byte) '\n');
        block.put(s.rsaNonces());
        byte[] rsaBlock = rsa.encrypt(block.array());

        byte[] name = username.getBytes(StandardCharsets.UTF_8);
        byte[] plain = new byte[1 + s.xteaNonces().length + name.length];
        System.arraycopy(s.xteaNonces(), 0, plain, 1, s.xteaNonces().length);
        System.arraycopy(name, 0, plain, 1 + s.xteaNonces().length, name.length);
        byte[] xteaBlock = xtea(plain, s.keys());

        ByteBuffer p = ByteBuffer.allocate(1 + 4 + 2 + rsaBlock.length + 2 + xteaBlock.length);
        p.put((byte) (reconnecting ? 1 : 0));
        p.putInt(VERSION);
        p.putShort((short) rsaBlock.length);
        p.put(rsaBlock);
        p.putShort((short) xteaBlock.length);
        p.put(xteaBlock);
        return p.array();
    }

    /** The password as the block carries it: 20 bytes, spaces after it (LoginPacketHandler.java:161-164). */
    private static byte[] padded(String password) {
        byte[] b = new byte[PASSWORD_LENGTH];
        java.util.Arrays.fill(b, (byte) ' ');
        byte[] p = password.getBytes(StandardCharsets.UTF_8);
        System.arraycopy(p, 0, b, 0, Math.min(p.length, PASSWORD_LENGTH));
        return b;
    }

    /**
     * XTEA under {@code keys} over each whole 8-byte block, the bytes after the last one plain: the
     * inverse of Crypto.java:62-86.
     */
    static byte[] xtea(byte[] plain, int[] keys) {
        byte[] out = plain.clone();
        ByteBuffer b = ByteBuffer.wrap(out);
        for (int at = 0; at + 8 <= out.length; at += 8) {
            int v0 = b.getInt(at);
            int v1 = b.getInt(at + 4);
            int sum = 0;
            for (int i = 0; i < XTEA_ROUNDS; i++) {
                v0 += (((v1 << 4) ^ (v1 >>> 5)) + v1) ^ (sum + keys[sum & 3]);
                sum += XTEA_DELTA;
                v1 += (((v0 << 4) ^ (v0 >>> 5)) + v0) ^ (sum + keys[(sum >>> 11) & 3]);
            }
            b.putInt(at, v0);
            b.putInt(at + 4, v1);
        }
        return out;
    }

    /** Crypto.java:62-86, for the tests. */
    static byte[] xteaDecrypt(byte[] data, int[] keys) {
        byte[] out = data.clone();
        ByteBuffer b = ByteBuffer.wrap(out);
        for (int at = 0; at + 8 <= out.length; at += 8) {
            int v0 = b.getInt(at);
            int v1 = b.getInt(at + 4);
            int sum = XTEA_ROUNDS * XTEA_DELTA;
            for (int i = 0; i < XTEA_ROUNDS; i++) {
                v1 -= (((v0 << 4) ^ (v0 >>> 5)) + v0) ^ (sum + keys[(sum >>> 11) & 3]);
                sum -= XTEA_DELTA;
                v0 -= (((v1 << 4) ^ (v1 >>> 5)) + v1) ^ (sum + keys[sum & 3]);
            }
            b.putInt(at, v0);
            b.putInt(at + 4, v1);
        }
        return out;
    }

    /**
     * One frame as the server's decoder reads it (RSCProtocolDecoder.java:147-226): a length below 160 in
     * one byte, else two; with a one-byte length the payload's last byte goes before the opcode, as the
     * server's own encoder writes it (RSCProtocolEncoderMain.java:58-97). {@code opcode} is the byte on
     * the wire: coded already, or plain for the login.
     */
    static byte[] frame(int opcode, byte[] payload) {
        int length = payload.length + 1;
        ByteArrayOutputStream b = new ByteArrayOutputStream(length + 2);
        if (length >= 160) {
            b.write(length / 256 + 160);
            b.write(length & 0xFF);
            b.write(opcode);
            b.writeBytes(payload);
        } else {
            b.write(length);
            if (payload.length > 0) {
                b.write(payload[payload.length - 1]);
                b.write(opcode);
                b.write(payload, 0, payload.length - 1);
            } else {
                b.write(opcode);
            }
        }
        return b.toByteArray();
    }

    /** A frame after the login: its opcode coded with the client's ISAAC stream. */
    static byte[] frame(Isaac isaac, int opcode, byte[] payload) {
        return frame(isaac.encode(opcode), payload);
    }

    /**
     * Whether the server takes a frame of {@code opcode} with {@code payloadLength} bytes at its first
     * ISAAC decode. A one-byte-length frame it finds invalid makes it decode again and again
     * (RSCProtocolDecoder.java:180-214), each time stepping its ISAAC stream; a two-byte-length one it
     * does not check. The check is Payload235Parser.java:734-997, for 235 or 175 (RSCProtocolDecoder.java:188-190).
     */
    static boolean takenAtFirstDecode(int opcode, int payloadLength) {
        if (payloadLength + 1 >= 160) {
            return true;
        }
        int n = payloadLength;
        return switch (opcode) {
            case 67, 31, 102, 176, 197, 77, 166, 55, 230, 104, 212, 84, 196, 247 -> n == 0 || (opcode == 247 && n == 6);
            case 16, 187 -> n >= 4;
            case 59, 8, 50, 135, 229, 113, 4, 91, 136, 79, 64 -> n == 4;
            case 29, 116, 60, 254 -> n == 1;
            case 235, 249, 53 -> n == 8;
            case 132, 195, 167, 241 -> n >= 3 && n <= 22;
            case 218 -> n >= 6;
            case 33, 46 -> n >= 1;
            case 14, 127 -> n == 5;
            case 180, 161 -> n == 7;
            case 153, 202, 190, 171, 103, 142, 165, 170, 169, 90, 246, 137 -> n == 2;
            case 158, 99, 115, 236, 221 -> n == 6;
            case 111 -> n == 2;
            case 216, 38 -> n >= 2;
            case 206 -> n >= 5 && n <= 24;
            case 22, 23 -> n == 10;
            case 45 -> n >= 3;
            case 25 -> n > 0;
            case 208 -> n >= 15;
            case 253 -> n >= 8;
            default -> false;
        };
    }

    /** A string as 235 sends it and Packet.readZeroPaddedString reads it (Packet.java:173-182): 0, its bytes, 0. */
    static void zeroPadded(ByteArrayOutputStream out, byte[] text) {
        out.write(0);
        out.writeBytes(text);
        out.write(0);
    }
}
