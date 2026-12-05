package fastrsc.server.protocol.rev69;

import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.rev203.ViewGenerator;

/**
 * Upstream's family of 69: Payload69Parser's map (parsers/impl/Payload69Parser.java:19-188) and Payload69Generator's
 * (generators/impl/Payload69Generator.java:27-64), framed by a u16 length both ways.
 */
public final class Revision {

    private Revision() {}

    public static final int VERSION = 69;

    private static final Op[] IN = new Op[256];

    static {
        Object[] in = {
            0, Op.LOGIN, 1, Op.CONFIRM_LOGOUT, 2, Op.REGISTER_ACCOUNT, 3, Op.CHAT_MESSAGE, 5, Op.HEARTBEAT, 17, Op.SEND_DEBUG_INFO,
            19, Op.LOGIN, 25, Op.CHANGE_PASS, 26, Op.SOCIAL_ADD_FRIEND, 27, Op.SOCIAL_REMOVE_FRIEND, 28, Op.SOCIAL_SEND_PRIVATE_MESSAGE,
            29, Op.SOCIAL_ADD_IGNORE, 30, Op.SOCIAL_REMOVE_IGNORE, 31, Op.PRIVACY_SETTINGS_CHANGED, 213, Op.GAME_SETTINGS_CHANGED,
            214, Op.PLAYER_FOLLOW, 215, Op.WALK_TO_ENTITY, 216, Op.SHOP_SELL, 217, Op.SHOP_BUY, 218, Op.SHOP_CLOSE,
            219, Op.PLAYER_USE_ITEM, 220, Op.CAST_ON_INVENTORY_ITEM, 221, Op.CAST_ON_LAND, 222, Op.CAST_ON_SCENERY,
            223, Op.CAST_ON_BOUNDARY, 224, Op.CAST_ON_GROUND_ITEM, 225, Op.CAST_ON_NPC, 226, Op.PLAYER_CAST_PVP, 227, Op.CAST_ON_SELF,
            228, Op.PLAYER_ATTACK, 229, Op.INTERACT_WITH_BOUNDARY2, 230, Op.OBJECT_COMMAND2, 231, Op.COMBAT_STYLE_CHANGED,
            232, Op.PLAYER_ACCEPTED_INIT_TRADE_REQUEST, 233, Op.PLAYER_DECLINED_TRADE, 234, Op.PLAYER_ADDED_ITEMS_TO_TRADE_OFFER,
            235, Op.PLAYER_INIT_TRADE_REQUEST, 236, Op.PLAYER_APPEARANCE_CHANGE, 237, Op.QUESTION_DIALOG_ANSWER,
            238, Op.INTERACT_WITH_BOUNDARY, 239, Op.USE_WITH_BOUNDARY, 240, Op.ITEM_USE_ITEM, 241, Op.USE_ITEM_ON_SCENERY,
            242, Op.OBJECT_COMMAND, 243, Op.NPC_USE_ITEM, 244, Op.NPC_ATTACK, 245, Op.NPC_TALK_TO, 246, Op.ITEM_COMMAND,
            248, Op.ITEM_UNEQUIP_FROM_INVENTORY, 249, Op.ITEM_EQUIP_FROM_INVENTORY, 250, Op.GROUND_ITEM_USE_ITEM, 251, Op.ITEM_DROP,
            252, Op.GROUND_ITEM_TAKE, 254, Op.KNOWN_PLAYERS, 255, Op.WALK_TO_POINT
        };
        for (int i = 0; i < in.length; i += 2) {
            IN[(Integer) in[i]] = (Op) in[i + 1];
        }
    }

    /**
     * The {@code OpcodeOut}s the family maps, each by the custom generator's opcode the records name it by (-1 for the
     * retro ones no record is), and its wire opcode.
     */
    enum Out {
        SEND_SERVER_MESSAGE(131, 8),
        SEND_FRIEND_LIST(71, 23),
        SEND_FRIEND_UPDATE(149, 24),
        SEND_IGNORE_LIST(109, 26),
        SEND_PRIVACY_SETTINGS(51, 27),
        SEND_PRIVATE_MESSAGE(120, 28),
        SEND_INVENTORY_SIZE(-1, 223),
        SEND_YOPTIN(-1, 225),
        SEND_GAME_SETTINGS(240, 228),
        SEND_TRADE_ACCEPTED(15, 229),
        RUNESCAPE_UPDATED(-1, 230),
        SEND_REMOVE_WORLD_NPC(-1, 231),
        SEND_REMOVE_WORLD_PLAYER(-1, 232),
        SEND_SHOP_CLOSE(137, 233),
        SEND_SHOP_OPEN(101, 234),
        SEND_TRADE_OTHER_ACCEPTED(162, 235),
        SEND_TRADE_OTHER_ITEMS(97, 236),
        SEND_TRADE_CLOSE(128, 237),
        SEND_TRADE_WINDOW(92, 238),
        SEND_APPEARANCE_SCREEN(59, 239),
        SEND_REMOVE_WORLD_ENTITY(211, 240),
        SEND_DEATH(83, 241),
        SEND_EQUIPMENT_STATS(153, 242),
        SEND_STATS(156, 243),
        SEND_WORLD_INFO(25, 244),
        SEND_OPTIONS_MENU_CLOSE(252, 245),
        SEND_OPTIONS_MENU_OPEN(245, 246),
        SEND_UPDATE_NPC(104, 247),
        SEND_NPC_COORDS(79, 248),
        SEND_BOUNDARY_HANDLER(91, 249),
        SEND_UPDATE_PLAYERS(234, 250),
        SEND_UPDATE_PLAYERS_RETRO(-1, 251),
        SEND_INVENTORY(53, 252),
        SEND_SCENERY_HANDLER(48, 253),
        SEND_GROUND_ITEM_HANDLER(99, 254),
        SEND_PLAYER_COORDS(191, 255);

        final int custom;
        final int wire;

        Out(int custom, int wire) {
            this.custom = custom;
            this.wire = wire;
        }
    }

    private static final int[] OUT = new int[256];

    static {
        java.util.Arrays.fill(OUT, -1);
        for (Out o : Out.values()) {
            if (o.custom >= 0) {
                OUT[o.custom] = o.wire;
            }
        }
    }

    /** The op the family maps {@code opcode} to, or null. */
    public static Op op(int opcode) {
        return opcode >= 0 && opcode < 256 ? IN[opcode] : null;
    }

    /** The family's wire opcode for the {@code OpcodeOut} the custom generator numbers {@code custom}, or -1. */
    public static int wireOf(int custom) {
        return custom >= 0 && custom < 256 ? OUT[custom] : -1;
    }

    /**
     * The family's view packets: the viewer's own position in 10 and 12 bits (GameStateUpdater.java:386-389), an added
     * NPC's index in 12 and its id in 10 (:266-274); a player's chat and an NPC's as the length and the text, the
     * player's a deliberate deviation (design §2, U49), {@link ViewGenerator.Layout#writeChat}; no scenery past 179,
     * boundary past 46 or
     * ground item past 306 (Payload69Generator.java:327-369).
     */
    public static ViewGenerator.Layout layout() {
        return new ViewGenerator.Layout(wireOf(191), wireOf(79), wireOf(234), wireOf(104), wireOf(48), wireOf(91), wireOf(99),
                wireOf(211), 10, 12, 10, null, true, 179, 46, 306);
    }
}
