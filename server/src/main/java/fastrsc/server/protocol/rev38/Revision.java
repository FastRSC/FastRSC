package fastrsc.server.protocol.rev38;

import fastrsc.server.protocol.rev203.ViewGenerator;

/**
 * Upstream's family of 38, 39 and 40: Payload38Parser's map, which is Payload69Parser's (Payload38Parser.java:19-188),
 * and Payload38Generator's (generators/impl/Payload38Generator.java:24-59), framed by a u16 length both ways.
 */
public final class Revision {

    private Revision() {}

    public static final int VERSION = 38;

    /**
     * The {@code OpcodeOut}s the family maps, each by the custom generator's opcode the records name it by (-1 for the
     * retro ones no record is), and its wire opcode: 69's but SEND_INVENTORY_SIZE and SEND_YOPTIN.
     */
    enum Out {
        SEND_SERVER_MESSAGE(131, 8),
        SEND_FRIEND_LIST(71, 23),
        SEND_FRIEND_UPDATE(149, 24),
        SEND_IGNORE_LIST(109, 26),
        SEND_PRIVACY_SETTINGS(51, 27),
        SEND_PRIVATE_MESSAGE(120, 28),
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

    public static final int REMOVE_WORLD_NPC = Out.SEND_REMOVE_WORLD_NPC.wire;
    public static final int REMOVE_WORLD_PLAYER = Out.SEND_REMOVE_WORLD_PLAYER.wire;
    public static final int UPDATE_PLAYERS_RETRO = Out.SEND_UPDATE_PLAYERS_RETRO.wire;

    private static final int[] OUT = new int[256];

    static {
        java.util.Arrays.fill(OUT, -1);
        for (Out o : Out.values()) {
            if (o.custom >= 0) {
                OUT[o.custom] = o.wire;
            }
        }
    }

    /** The family's wire opcode for the {@code OpcodeOut} the custom generator numbers {@code custom}, or -1. */
    public static int wireOf(int custom) {
        return custom >= 0 && custom < 256 ? OUT[custom] : -1;
    }

    /**
     * What 38's view shares with 69's, the shared generator's under these opcodes: NPC chat as its length and text
     * ({@code ActionSender.isRetroClient}, GameStateUpdater.java:516-518), damage as 69's; no scenery past 179, boundary past
     * 46 or ground item past 306 (Payload38Generator.java:303-345); the location clears. The rest of the layout is never
     * read: 38's own {@code ViewGenerator} writes the mobs and the player updates.
     */
    public static ViewGenerator.Layout layout() {
        return new ViewGenerator.Layout(wireOf(191), wireOf(79), wireOf(234), wireOf(104), wireOf(48), wireOf(91), wireOf(99),
                wireOf(211), 10, 12, 10, null, true, 179, 46, 306);
    }
}
