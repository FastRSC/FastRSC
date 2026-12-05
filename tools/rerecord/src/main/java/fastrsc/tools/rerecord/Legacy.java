package fastrsc.tools.rerecord;

import fastrsc.harness.wire.Opcodes;
import fastrsc.server.login.Logins;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.tools.rerecord.Translation.Packet;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Set;

/**
 * A post-login custom packet, already in its 235 form, as a client of 196 to 203 sends it (Payload203Parser.java:48-485
 * at 273e630b6): under its op's opcode in the version's family, names as username hashes, chat in
 * {@link ChatCompression}'s code, commands and sleep words newline strings, a bank amount a short, a shop packet one
 * item.
 */
final class Legacy {

    /** One version of each family from 196 to 203 (Player.java:3978-4002). */
    static final Set<Integer> VERSIONS = Set.of(196, 198, 199, 201, 202, 203);

    private Legacy() {}

    /** The custom opcode's op, which names it in every family. */
    static String name(int customOpcode) {
        return Opcodes.in(false, Opcodes.UNKNOWN, customOpcode, true);
    }

    static Packet translate(int version, int customOpcode, byte[] as235, byte[] custom) {
        String name = name(customOpcode);
        int wire = name == null ? -1 : Opcodes.authenticIn(version, name);
        if (wire < 0) {
            return Packet.drop(customOpcode, "not in " + version);
        }
        ByteBuffer b = ByteBuffer.wrap(custom);
        ByteArrayOutputStream o = new ByteArrayOutputStream(as235.length + 8);
        switch (name) {
            case "CHAT_MESSAGE" -> o.writeBytes(ChatCompression.compress(ChatCipher.decode(custom)));
            case "SOCIAL_SEND_PRIVATE_MESSAGE" -> {
                hash(o, Translation.line(b));
                o.writeBytes(ChatCompression.compress(ChatCipher.decode(Translation.rest(b))));
            }
            case "SOCIAL_ADD_FRIEND", "SOCIAL_REMOVE_FRIEND", "SOCIAL_ADD_IGNORE", "SOCIAL_REMOVE_IGNORE" -> hash(o, Translation.line(b));
            case "REPORT_ABUSE" -> {
                hash(o, Translation.line(b));
                o.writeBytes(Translation.rest(b));
            }
            case "COMMAND", "SLEEPWORD_ENTERED" -> {
                o.writeBytes(Translation.line(b));
                o.write('\n');
            }
            // 196 to 201 send no magic number (Payload201Parser.java:56-62).
            case "BANK_WITHDRAW", "BANK_DEPOSIT" -> {
                ByteBuffer p = ByteBuffer.wrap(as235);
                short id = p.getShort();
                int amount = p.getInt();
                if (amount != (short) amount) {
                    return Packet.drop(customOpcode, "amount over a short");
                }
                o.writeBytes(ByteBuffer.allocate(4).putShort(id).putShort((short) amount).array());
                if (version >= 202) {
                    o.writeBytes(ByteBuffer.allocate(4).putInt(p.getInt()).array());
                }
            }
            case "SHOP_BUY", "SHOP_SELL" -> {
                ByteBuffer p = ByteBuffer.wrap(as235);
                short id = p.getShort();
                int stock = p.getShort() & 0xFFFF;
                if ((p.getShort() & 0xFFFF) != 1) {
                    return Packet.drop(customOpcode, "more than one item");
                }
                o.writeBytes(ByteBuffer.allocate(6).putShort(id).putInt(stock).array());
            }
            default -> o.writeBytes(as235);
        }
        return Packet.of(wire, o.toByteArray());
    }

    private static void hash(ByteArrayOutputStream o, byte[] name) {
        o.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash(new String(name, StandardCharsets.UTF_8))).array());
    }
}
