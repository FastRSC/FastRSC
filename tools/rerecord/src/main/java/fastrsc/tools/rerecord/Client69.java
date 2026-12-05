package fastrsc.tools.rerecord;

import fastrsc.harness.wire.Opcodes;
import fastrsc.server.login.Logins;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.tools.rerecord.Translation.Packet;
import java.io.ByteArrayOutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Set;

/**
 * What a client of 38 or 69 writes, as upstream's server reads it (LoginPacketHandler.java:403-465, Payload69Parser.java:193-536
 * at 273e630b6, which Payload38Parser.java repeats): frames of a u16 length counting the opcode and payload
 * (RSCProtocolDecoder.java:307-324).
 */
final class Client69 {

    /** 38's family and 69's, whose parsers and logins are one. */
    static final Set<Integer> VERSIONS = Set.of(38, 69);
    static final int LOGIN = 0;
    static final int RELOGIN = 19;

    private static final int PASSWORD_LENGTH = 20;

    private Client69() {}

    /** The opcode of 69's family for the op {@code name}. */
    static int op(String name) {
        int op = Opcodes.authenticIn(69, name);
        if (op < 0) {
            throw new IllegalArgumentException("no " + name + " in 69");
        }
        return op;
    }

    /** A frame: the opcode and payload's length as a u16, then those. */
    static byte[] frame(int opcode, byte[] payload) {
        ByteArrayOutputStream b = new ByteArrayOutputStream(payload.length + 3);
        b.write(payload.length + 1 >> 8);
        b.write(payload.length + 1);
        b.write(opcode);
        b.writeBytes(payload);
        return b.toByteArray();
    }

    /**
     * The login packet's payload: the username's hash, the password padded to 20, and the protocol version, 30 bytes, which
     * the custom sniff leaves to the authentic login (RSCProtocolDecoder.java:121-123) and the handler reads as a retro
     * client's (LoginPacketHandler.java:120-122, :403-416). 69 sends its version; 38 the protocol 5, which {@code getVersion}
     * names 38 (:971-1001).
     */
    static byte[] loginPayload(int version, String username, String password) {
        ByteBuffer p = ByteBuffer.allocate(8 + PASSWORD_LENGTH + 2);
        p.putLong(Logins.usernameToHash(username));
        byte[] text = String.format("%-" + PASSWORD_LENGTH + "s", password).getBytes(StandardCharsets.ISO_8859_1);
        p.put(text, 0, PASSWORD_LENGTH);
        p.putShort((short) (version == 38 ? 5 : version));
        return p.array();
    }

    /**
     * A post-login custom packet, already in its 235 form, as a client of 38 or 69 sends it: under its op's opcode in the
     * family's map, which is one,
     * names as username hashes, chat as text and a command as chat after "::" (:246-263), a private message's text after
     * its length byte, an offer's amounts as shorts, the price a shop packet carries in place of the stock (which the
     * handler does not read, InterfaceShopHandler.java:46-49), a trade accepted with its flag, the appearance with a class
     * and a PK mode, the privacy settings with the hidden status first and a byte after. A logout is the confirmation,
     * which logs out at once (Logout.java:12-21), the map having no request. No spell: 38 and 69 cast from their own books.
     * No sound setting.
     */
    static Packet translate(int version, int customOpcode, byte[] as235, byte[] custom) {
        String name = Legacy.name(customOpcode);
        if ("LOGOUT".equals(name)) {
            return Packet.of(Opcodes.authenticIn(version, "CONFIRM_LOGOUT"), new byte[0]);
        }
        if ("COMMAND".equals(name)) {
            byte[] command = Translation.line(ByteBuffer.wrap(custom));
            ByteArrayOutputStream o = new ByteArrayOutputStream(command.length + 2);
            o.writeBytes("::".getBytes(StandardCharsets.ISO_8859_1));
            o.writeBytes(command);
            return Packet.of(Opcodes.authenticIn(version, "CHAT_MESSAGE"), o.toByteArray());
        }
        int wire = name == null ? -1 : Opcodes.authenticIn(version, name);
        if (wire < 0) {
            return Packet.drop(customOpcode, "not in " + version);
        }
        ByteBuffer b = ByteBuffer.wrap(custom);
        ByteArrayOutputStream o = new ByteArrayOutputStream(as235.length + 8);
        switch (name) {
            case "CHAT_MESSAGE" -> o.writeBytes(ChatCipher.decode(custom).getBytes(StandardCharsets.ISO_8859_1));
            case "SOCIAL_SEND_PRIVATE_MESSAGE" -> {
                hash(o, Translation.line(b));
                byte[] text = ChatCipher.decode(Translation.rest(b)).getBytes(StandardCharsets.ISO_8859_1);
                if (text.length > 127) {
                    return Packet.drop(customOpcode, "a message past 127 bytes");
                }
                o.write(text.length);
                o.writeBytes(text);
            }
            case "SOCIAL_ADD_FRIEND", "SOCIAL_REMOVE_FRIEND", "SOCIAL_ADD_IGNORE", "SOCIAL_REMOVE_IGNORE" -> hash(o, Translation.line(b));
            case "SHOP_BUY", "SHOP_SELL" -> {
                ByteBuffer p = ByteBuffer.wrap(as235);
                short id = p.getShort();
                short stock = p.getShort();
                if ((p.getShort() & 0xFFFF) != 1) {
                    return Packet.drop(customOpcode, "more than one item");
                }
                o.writeBytes(ByteBuffer.allocate(4).putShort(id).putShort(stock).array());
            }
            case "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER" -> {
                ByteBuffer p = ByteBuffer.wrap(as235);
                int count = p.get();
                o.write(count);
                for (int i = 0; i < count; i++) {
                    short id = p.getShort();
                    int amount = p.getInt();
                    if (amount < 0 || amount > 0xFFFF) {
                        return Packet.drop(customOpcode, "an amount past a short");
                    }
                    o.writeBytes(ByteBuffer.allocate(4).putShort(id).putShort((short) amount).array());
                }
            }
            // PlayerTradeHandler.java:191: the flag is the acceptance, there being no confirm screen.
            case "PLAYER_ACCEPTED_INIT_TRADE_REQUEST" -> o.write(1);
            case "PLAYER_APPEARANCE_CHANGE" -> {
                o.writeBytes(as235);
                o.write(0);
                o.write(0);
            }
            case "PRIVACY_SETTINGS_CHANGED" -> {
                o.write(0);
                o.write(as235, 0, 3);
                o.write(0);
            }
            case "GAME_SETTINGS_CHANGED" -> {
                if (as235[0] == 3) {
                    return Packet.drop(customOpcode, "sound setting");
                }
                o.writeBytes(as235);
            }
            case "CAST_ON_SELF", "PLAYER_CAST_PVP", "CAST_ON_NPC", "CAST_ON_INVENTORY_ITEM", "CAST_ON_BOUNDARY", "CAST_ON_SCENERY",
                    "CAST_ON_GROUND_ITEM", "CAST_ON_LAND" -> {
                return Packet.drop(customOpcode, "a spell of no " + version + " book");
            }
            default -> o.writeBytes(as235);
        }
        return Packet.of(wire, o.toByteArray());
    }

    private static void hash(ByteArrayOutputStream o, byte[] name) {
        o.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash(new String(name, StandardCharsets.UTF_8))).array());
    }
}
