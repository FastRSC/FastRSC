package fastrsc.load;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;

/**
 * The custom client's packets, kept here rather than taken from the server's protocol layer: what the generator sends,
 * and the bit reader its view parses the server's mob updates with.
 *
 * <p>A frame the client sends is a u16 length counting the opcode and the payload, the opcode, the payload. One the
 * server sends is a u16 length counting itself and the opcode (payload + 3, RSCProtocolEncoderMain.java:33-39), the
 * opcode, the payload.
 */
final class Wire {

    private Wire() {}

    static byte[] frame(int opcode, byte[] payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    /** The custom client's login (LoginPacketHandler.java:476-535): the password in an RSA block, then its limitations. */
    static byte[] login(String name, String password, int clientVersion, BigInteger exponent, BigInteger modulus, byte[] limits) {
        try {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            DataOutputStream d = new DataOutputStream(b);
            d.writeByte(0);
            d.writeInt(clientVersion);
            d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
            d.writeByte(1);
            byte[] padded = String.format("%-20s", password).getBytes(StandardCharsets.ISO_8859_1);
            byte[] block = new BigInteger(1, padded).modPow(exponent, modulus).toByteArray();
            d.writeShort(block.length);
            d.write(block);
            // The login details block, which upstream decrypts and logs (LoginPacketHandler.java:494-501): an empty one
            // throws there and closes the connection.
            byte[] details = new BigInteger(1, "load client".getBytes(StandardCharsets.ISO_8859_1)).modPow(exponent, modulus).toByteArray();
            d.writeShort(details.length);
            d.write(details);
            d.writeLong(0);
            d.write(limits);
            return frame(0, b.toByteArray());
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * The custom client's limitations, sent after the login (mudclient.java:15028-15052, ClientLimitations): the
     * highest id it can show of each kind, so an item past it is not refused. A client built on the world's own
     * definitions shows every one.
     */
    static byte[] limitations(fastrsc.world.defs.Definitions d, int skills) {
        Out o = out().s(1000).i(d.items().size() - 1).i(d.npcs().size() - 1).i(d.gameObjects().size() - 1).s(d.prayers().size() - 1)
                .s(d.spells().size() - 1).b(skills - 1).s(100).s(100).s(d.tiles().size() - 1).i(d.doors().size() - 1).b(1).s(10)
                .i(4).i(9).i(14).s(60).i(40).b(1).b(20).i(1200);
        o.bytes(new byte[] {10}).b(0);
        return o.done();
    }

    /** A payload under construction. */
    static final class Out {
        private byte[] b = new byte[16];
        private int n;

        Out b(int v) {
            room(1);
            b[n++] = (byte) v;
            return this;
        }

        Out s(int v) {
            room(2);
            b[n++] = (byte) (v >> 8);
            b[n++] = (byte) v;
            return this;
        }

        Out i(int v) {
            room(4);
            b[n++] = (byte) (v >> 24);
            b[n++] = (byte) (v >> 16);
            b[n++] = (byte) (v >> 8);
            b[n++] = (byte) v;
            return this;
        }

        Out bytes(byte[] v) {
            room(v.length);
            System.arraycopy(v, 0, b, n, v.length);
            n += v.length;
            return this;
        }

        private void room(int k) {
            if (n + k > b.length) {
                b = java.util.Arrays.copyOf(b, Math.max(b.length * 2, n + k));
            }
        }

        byte[] done() {
            return java.util.Arrays.copyOf(b, n);
        }
    }

    static Out out() {
        return new Out();
    }

    // ---- what the client sends (opcodes as PayloadCustomParser reads them) ----

    static final int HEARTBEAT = 67;
    static final int WALK = 187;
    static final int CHAT = 216;
    static final int COMBAT_STYLE = 29;
    static final int MENU_REPLY = 116;
    static final int TALK = 153;
    static final int NPC_COMMAND1 = 202;
    static final int NPC_COMMAND2 = 203;
    static final int OBJECT_COMMAND1 = 136;
    static final int OBJECT_COMMAND2 = 79;
    static final int ATTACK_NPC = 190;
    static final int TAKE = 247;
    static final int ITEM_COMMAND = 90;
    static final int DROP = 246;
    static final int BANK_CLOSE = 212;
    static final int BANK_DEPOSIT = 23;
    static final int BANK_DEPOSIT_ALL = 24;
    static final int SHOP_CLOSE = 166;
    static final int TRADE_REQUEST = 142;
    static final int TRADE_ACCEPT = 55;
    static final int TRADE_OFFER = 46;
    static final int TRADE_DECLINE = 230;
    static final int TRADE_CONFIRM = 104;
    static final int LOGOUT = 102;

    /**
     * A walk (WalkRequest): the first waypoint, then each later one as a signed byte offset from it. {@code path} holds
     * packed tiles ({@code y << 10 | x}), {@code from} to {@code to} exclusive.
     */
    static byte[] walk(int[] path, int from, int to) {
        int fx = path[from] & 0x3FF;
        int fy = path[from] >>> 10;
        Out o = out().s(fx).s(fy);
        for (int i = from + 1; i < to; i++) {
            o.b((path[i] & 0x3FF) - fx).b((path[i] >>> 10) - fy);
        }
        return o.done();
    }

    static byte[] walkTo(int x, int y) {
        return out().s(x).s(y).done();
    }

    static byte[] shortPayload(int v) {
        return out().s(v).done();
    }

    static byte[] tile(int x, int y) {
        return out().s(x).s(y).done();
    }

    static byte[] take(int x, int y, int id) {
        return out().s(x).s(y).s(id).done();
    }

    /** An inventory command (ItemActionHandler): the slot, an amount, the command's index. */
    static byte[] itemCommand(int slot, int commandIndex) {
        return out().s(slot).i(1).b(commandIndex).done();
    }

    /** A drop (ItemDropHandler): the slot, and the amount on a drop-X world. */
    static byte[] drop(int slot, int amount, boolean dropX) {
        Out o = out().s(slot);
        if (dropX) {
            o.i(amount);
        }
        return o.done();
    }

    static byte[] deposit(int id, int amount, boolean notes) {
        Out o = out().s(id).i(amount);
        if (notes) {
            o.b(0);
        }
        return o.done();
    }

    /** A trade offer (PayloadCustomParser.java:793-808): the count, then each item's id, amount and noted flag. */
    static byte[] offer(int[] ids, int[] amounts, int count) {
        Out o = out().b(count);
        for (int i = 0; i < count; i++) {
            o.s(ids[i]).i(amounts[i]).s(0);
        }
        return o.done();
    }

    /** Reads bits from a frame's payload as {@code PacketBuilder.writeBits} wrote them, most significant first. */
    static final class Bits {
        private byte[] b;
        private int pos;
        private int end;

        Bits on(byte[] buf, int from, int length) {
            b = buf;
            pos = from * 8;
            end = (from + length) * 8;
            return this;
        }

        int left() {
            return end - pos;
        }

        int read(int n) {
            int v = 0;
            for (int i = 0; i < n; i++) {
                int byteAt = pos >> 3;
                int bit = 7 - (pos & 7);
                v = v << 1 | (b[byteAt] >> bit & 1);
                pos++;
            }
            return v;
        }
    }
}
