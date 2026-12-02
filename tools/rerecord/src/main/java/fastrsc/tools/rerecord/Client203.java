package fastrsc.tools.rerecord;

import fastrsc.server.login.Logins;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;

/**
 * What a client of 196 to 203 writes, as upstream's server reads it, its frames as {@link Client235#frame} writes them.
 * Line references are upstream at 273e630b6.
 */
final class Client203 {

    static final int LOGIN = 0;
    static final int RELOGIN = 19;
    static final int SESSION_ID_REQUEST = 32;

    /** The login block's leading byte, which the server reads as a check it does not enforce (LoginPacketHandler.java:244-246). */
    private static final int BLOCK_CHECK = 10;

    private Client203() {}

    /**
     * The ask for a session id the client sends before its login: one byte of its username's hash, which marks the
     * connection for an eight-byte session id (RSCConnectionHandler.java:76-93).
     */
    static byte[] sessionIdRequest(String username) {
        return Client235.frame(SESSION_ID_REQUEST, new byte[] {(byte) (Logins.usernameToHash(username) >> 16 & 31)});
    }

    /**
     * The login packet's payload (opcode {@link #LOGIN}, or {@link #RELOGIN} to reconnect), as
     * LoginPacketHandler.java:117-141 and :238-271 read it: the reconnect byte, a 0 and the version, a short the server
     * skips, then the RSA block to the end (check byte, the keys, a uid, the username and the password each to a newline).
     */
    static byte[] loginPayload(boolean reconnecting, int version, String username, String password, int[] keys, int uid,
            Client235.Rsa rsa) {
        byte[] user = username.getBytes(StandardCharsets.ISO_8859_1);
        byte[] pass = password.getBytes(StandardCharsets.ISO_8859_1);
        ByteBuffer block = ByteBuffer.allocate(1 + 16 + 4 + user.length + 1 + pass.length + 1);
        block.put((byte) BLOCK_CHECK);
        for (int k : keys) {
            block.putInt(k);
        }
        block.putInt(uid);
        block.put(user).put((byte) '\n');
        block.put(pass).put((byte) '\n');
        byte[] rsaBlock = rsa.encrypt(block.array());

        ByteBuffer p = ByteBuffer.allocate(3 + 2 + rsaBlock.length);
        p.put((byte) (reconnecting ? 1 : 0));
        p.put((byte) 0);
        p.put((byte) version);
        p.putShort((short) 0);
        p.put(rsaBlock);
        return p.array();
    }

    /**
     * Whether the server takes a frame of the op {@code name} with {@code payloadLength} bytes at its first ISAAC decode,
     * as {@link Client235#takenAtFirstDecode} for 235: Payload203Parser.java:492-655, a bank packet of 196 to 201 four
     * bytes (Payload201Parser.java:74-87).
     */
    static boolean takenAtFirstDecode(int version, String name, int payloadLength) {
        if (payloadLength + 1 >= 160) {
            return true;
        }
        int n = payloadLength;
        return switch (name) {
            case "HEARTBEAT", "CONFIRM_LOGOUT", "LOGOUT", "DUEL_FIRST_ACCEPTED", "DUEL_DECLINED", "DUEL_SECOND_ACCEPTED", "SHOP_CLOSE",
                    "PLAYER_ACCEPTED_INIT_TRADE_REQUEST", "PLAYER_DECLINED_TRADE", "PLAYER_ACCEPTED_TRADE", "BANK_CLOSE" -> n == 0;
            case "WALK_TO_ENTITY", "WALK_TO_POINT" -> n >= 4;
            case "COMBAT_STYLE_CHANGED", "QUESTION_DIALOG_ANSWER", "PRAYER_ACTIVATED", "PRAYER_DEACTIVATED" -> n == 1;
            case "PLAYER_APPEARANCE_CHANGE", "CAST_ON_GROUND_ITEM", "GROUND_ITEM_USE_ITEM" -> n == 8;
            case "SOCIAL_ADD_IGNORE", "SOCIAL_ADD_FRIEND", "SOCIAL_SEND_PRIVATE_MESSAGE", "SOCIAL_REMOVE_FRIEND", "SOCIAL_REMOVE_IGNORE" -> n >= 8;
            case "DUEL_FIRST_SETTINGS_CHANGED", "CAST_ON_NPC", "NPC_USE_ITEM", "PLAYER_CAST_PVP", "PLAYER_USE_ITEM", "CAST_ON_INVENTORY_ITEM",
                    "ITEM_USE_ITEM", "OBJECT_COMMAND", "OBJECT_COMMAND2", "PRIVACY_SETTINGS_CHANGED" -> n == 4;
            case "DUEL_OFFER_ITEM", "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER", "CHAT_MESSAGE", "COMMAND", "SLEEPWORD_ENTERED" -> n >= 1;
            case "INTERACT_WITH_BOUNDARY", "INTERACT_WITH_BOUNDARY2" -> n == 5;
            case "CAST_ON_BOUNDARY", "USE_WITH_BOUNDARY" -> n == 7;
            case "NPC_TALK_TO", "NPC_COMMAND", "NPC_ATTACK", "PLAYER_ATTACK", "PLAYER_DUEL", "PLAYER_INIT_TRADE_REQUEST", "PLAYER_FOLLOW",
                    "ITEM_UNEQUIP_FROM_INVENTORY", "ITEM_EQUIP_FROM_INVENTORY", "ITEM_COMMAND", "ITEM_DROP", "CAST_ON_SELF",
                    "GAME_SETTINGS_CHANGED" -> n == 2;
            case "GROUND_ITEM_TAKE" -> n >= 6;
            case "CAST_ON_LAND", "CAST_ON_SCENERY", "USE_ITEM_ON_SCENERY", "SHOP_BUY", "SHOP_SELL" -> n == 6;
            case "REPORT_ABUSE" -> n == 10;
            case "BANK_WITHDRAW", "BANK_DEPOSIT" -> version <= 201 ? n == 4 : n >= 8;
            case "KNOWN_PLAYERS" -> n >= 2;
            default -> false;
        };
    }
}
