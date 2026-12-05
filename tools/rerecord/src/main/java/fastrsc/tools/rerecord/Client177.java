package fastrsc.tools.rerecord;

import fastrsc.harness.wire.Opcodes;
import fastrsc.server.login.Logins;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.rev177.Chat115;
import fastrsc.tools.rerecord.Translation.Packet;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Set;
import java.util.SplittableRandom;

/**
 * What a client of 115, 140 or 177 writes, as upstream's server reads it (LoginPacketHandler.java:316-361,
 * Payload177Parser.java:277-711, Payload140Parser.java, Payload115Parser.java at 273e630b6): its frames as
 * {@link Client235#frame} writes them, the opcode in the clear.
 */
final class Client177 {

    /** One version of each family from 115 to 177 (Player.java:3966-3976). */
    static final Set<Integer> VERSIONS = Set.of(115, 140, 177);

    static final int LOGIN = 0;
    static final int RELOGIN = 19;

    /** The password the three blocks carry, seven characters each (LoginPacketHandler.java:323-347). */
    private static final int PASSWORD_LENGTH = 21;
    private static final int BLOCKS = 3;

    private Client177() {}

    /**
     * The login packet's payload: the version as a short, a refer id past 135, the username's hash, three RSA blocks each
     * of four nonce bytes, the session id and seven characters of the password, then the random.dat hash.
     *
     * <p>A block's plaintext is 15 bytes only when its first is 1 to 127 (Crypto.java:88-92 reads it back as a signed
     * number), and each block is drawn until its cipher is as long as the modulus, so that the login is as long for every
     * session id.
     */
    static byte[] loginPayload(int version, String username, String password, int sessionId, SplittableRandom random,
            Client235.Rsa rsa) {
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(version >> 8);
        p.write(version);
        if (version > 135) {
            p.write(0);
            p.write(0);
        }
        p.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash(username)).array());
        byte[] text = String.format("%-" + PASSWORD_LENGTH + "s", password).getBytes(StandardCharsets.ISO_8859_1);
        int width = (rsa.pub().getModulus().bitLength() + 7) / 8;
        for (int i = 0; i < BLOCKS; i++) {
            byte[] cipher;
            do {
                ByteBuffer plain = ByteBuffer.allocate(15);
                plain.put((byte) (1 + random.nextInt(127)));
                for (int n = 0; n < 3; n++) {
                    plain.put((byte) random.nextInt(256));
                }
                plain.putInt(sessionId);
                plain.put(text, i * 7, 7);
                cipher = rsa.encrypt(plain.array());
            } while (cipher.length != width);
            p.write(cipher.length);
            p.writeBytes(cipher);
        }
        p.writeBytes(ByteBuffer.allocate(4).putInt(random.nextInt()).array());
        return p.toByteArray();
    }

    /**
     * A post-login custom packet, already in its 235 form, as a client of {@code version} sends it: under its op's opcode
     * in the family, names as username hashes, chat in {@link ChatCompression}'s code (115's {@link Chat115}, by the
     * client's dictionary {@code words}), commands and sleep words newline strings, a bank amount a short with no magic
     * number, a shop packet one item, a report its reason (177) or none (140), an appearance a class (115 and 140).
     */
    static Packet translate(int version, int customOpcode, byte[] as235, byte[] custom, String[] words) {
        String name = Legacy.name(customOpcode);
        int wire = name == null ? -1 : Opcodes.authenticIn(version, name);
        if (wire < 0) {
            return Packet.drop(customOpcode, "not in " + version);
        }
        ByteBuffer b = ByteBuffer.wrap(custom);
        ByteArrayOutputStream o = new ByteArrayOutputStream(as235.length + 8);
        switch (name) {
            case "CHAT_MESSAGE" -> o.writeBytes(chat(version, ChatCipher.decode(custom), words));
            case "SOCIAL_SEND_PRIVATE_MESSAGE" -> {
                hash(o, Translation.line(b));
                o.writeBytes(chat(version, ChatCipher.decode(Translation.rest(b)), words));
            }
            case "SOCIAL_ADD_FRIEND", "SOCIAL_REMOVE_FRIEND", "SOCIAL_ADD_IGNORE", "SOCIAL_REMOVE_IGNORE" -> hash(o, Translation.line(b));
            // 177 reads the reason after the name (Payload177Parser.java:657-663), 140 nothing (Payload140Parser.java:677-683).
            case "REPORT_ABUSE" -> {
                hash(o, Translation.line(b));
                byte[] rest = Translation.rest(b);
                if (version == 177) {
                    if (rest.length < 1) {
                        return Packet.drop(customOpcode, "no reason");
                    }
                    o.write(rest[0]);
                }
            }
            case "COMMAND", "SLEEPWORD_ENTERED" -> {
                o.writeBytes(Translation.line(b));
                o.write('\n');
            }
            case "BANK_WITHDRAW", "BANK_DEPOSIT" -> {
                ByteBuffer p = ByteBuffer.wrap(as235);
                short id = p.getShort();
                int amount = p.getInt();
                if (amount != (short) amount) {
                    return Packet.drop(customOpcode, "amount over a short");
                }
                o.writeBytes(ByteBuffer.allocate(4).putShort(id).putShort((short) amount).array());
            }
            // 115 reads the stock as a short (Payload115Parser.java:347), the others as an int.
            case "SHOP_BUY", "SHOP_SELL" -> {
                ByteBuffer p = ByteBuffer.wrap(as235);
                short id = p.getShort();
                int stock = p.getShort() & 0xFFFF;
                if ((p.getShort() & 0xFFFF) != 1) {
                    return Packet.drop(customOpcode, "more than one item");
                }
                o.writeBytes(version == 115 ? ByteBuffer.allocate(4).putShort(id).putShort((short) stock).array()
                        : ByteBuffer.allocate(6).putShort(id).putInt(stock).array());
            }
            // The first class, adventurer (Payload140Parser.java:300-319).
            case "PLAYER_APPEARANCE_CHANGE" -> {
                o.writeBytes(as235);
                if (version < 177) {
                    o.write(0);
                }
            }
            // 115 has no sound setting (Payload115Parser.java:512-522).
            case "GAME_SETTINGS_CHANGED" -> {
                if (version == 115 && as235[0] == 3) {
                    return Packet.drop(customOpcode, "sound setting");
                }
                o.writeBytes(as235);
            }
            default -> o.writeBytes(as235);
        }
        return Packet.of(wire, o.toByteArray());
    }

    private static byte[] chat(int version, String message, String[] words) {
        return version == 115 ? Chat115.encode(message, words) : ChatCompression.compress(message);
    }

    private static void hash(ByteArrayOutputStream o, byte[] name) {
        o.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash(new String(name, StandardCharsets.UTF_8))).array());
    }
}
