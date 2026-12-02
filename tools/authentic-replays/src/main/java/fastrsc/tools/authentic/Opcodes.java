package fastrsc.tools.authentic;

/**
 * Protocol-235 opcode names, as upstream names them: the server's from {@code Payload235Generator}'s
 * map (net/rsc/generators/impl/Payload235Generator.java:25-93), the client's from
 * {@code Payload235Parser.toOpcodeEnum} (net/rsc/parsers/impl/Payload235Parser.java:22-306). Four
 * client opcodes stand for two packets each there, told apart by length; they get both names.
 */
public final class Opcodes {

    private static final String[] SERVER = new String[256];
    private static final String[] CLIENT = new String[256];

    static {
        server(4, "SEND_LOGOUT_REQUEST_CONFIRM");
        server(5, "SEND_QUESTS");
        server(6, "SEND_DUEL_OPPONENTS_ITEMS");
        server(15, "SEND_TRADE_ACCEPTED");
        server(20, "SEND_TRADE_OPEN_CONFIRM");
        server(25, "SEND_WORLD_INFO");
        server(30, "SEND_DUEL_SETTINGS");
        server(33, "SEND_EXPERIENCE");
        server(36, "SEND_BUBBLE");
        server(42, "SEND_BANK_OPEN");
        server(48, "SEND_SCENERY_HANDLER");
        server(51, "SEND_PRIVACY_SETTINGS");
        server(52, "SEND_SYSTEM_UPDATE");
        server(53, "SEND_INVENTORY");
        server(59, "SEND_APPEARANCE_SCREEN");
        server(79, "SEND_NPC_COORDS");
        server(83, "SEND_DEATH");
        server(84, "SEND_STOPSLEEP");
        server(87, "SEND_PRIVATE_MESSAGE_SENT");
        server(89, "SEND_BOX2");
        server(90, "SEND_INVENTORY_UPDATEITEM");
        server(91, "SEND_BOUNDARY_HANDLER");
        server(92, "SEND_TRADE_WINDOW");
        server(97, "SEND_TRADE_OTHER_ITEMS");
        server(99, "SEND_GROUND_ITEM_HANDLER");
        server(101, "SEND_SHOP_OPEN");
        server(104, "SEND_UPDATE_NPC");
        server(109, "SEND_IGNORE_LIST");
        server(111, "SEND_ON_TUTORIAL");
        server(114, "SEND_FATIGUE");
        server(117, "SEND_SLEEPSCREEN");
        server(120, "SEND_PRIVATE_MESSAGE");
        server(123, "SEND_INVENTORY_REMOVE_ITEM");
        server(128, "SEND_TRADE_CLOSE");
        server(131, "SEND_SERVER_MESSAGE");
        server(137, "SEND_SHOP_CLOSE");
        server(149, "SEND_FRIEND_UPDATE");
        server(153, "SEND_EQUIPMENT_STATS");
        server(156, "SEND_STATS");
        server(159, "SEND_STAT");
        server(162, "SEND_TRADE_OTHER_ACCEPTED");
        server(165, "SEND_LOGOUT");
        server(172, "SEND_DUEL_CONFIRMWINDOW");
        server(176, "SEND_DUEL_WINDOW");
        server(182, "SEND_WELCOME_INFO");
        server(183, "SEND_CANT_LOGOUT");
        server(189, "SEND_28_BYTES_UNUSED");
        server(191, "SEND_PLAYER_COORDS");
        server(194, "SEND_SLEEPWORD_INCORRECT");
        server(203, "SEND_BANK_CLOSE");
        server(204, "SEND_PLAY_SOUND");
        server(206, "SEND_PRAYERS_ACTIVE");
        server(210, "SEND_DUEL_ACCEPTED");
        server(211, "SEND_REMOVE_WORLD_ENTITY");
        server(213, "SEND_APPEARANCE_KEEPALIVE");
        server(222, "SEND_BOX");
        server(224, "SEND_OPEN_RECOVERY");
        server(225, "SEND_DUEL_CLOSE");
        server(232, "SEND_OPEN_DETAILS");
        server(234, "SEND_UPDATE_PLAYERS");
        server(237, "SEND_UPDATE_IGNORE_LIST_BECAUSE_NAME_CHANGE");
        server(240, "SEND_GAME_SETTINGS");
        server(244, "SEND_SLEEP_FATIGUE");
        server(245, "SEND_OPTIONS_MENU_OPEN");
        server(249, "SEND_BANK_UPDATE");
        server(252, "SEND_OPTIONS_MENU_CLOSE");
        server(253, "SEND_DUEL_OTHER_ACCEPTED");

        client(0, "LOGIN");
        client(2, "REGISTER_ACCOUNT");
        client(4, "CAST_ON_INVENTORY_ITEM/FORGOT_PASSWORD");
        client(8, "DUEL_FIRST_SETTINGS_CHANGED/RECOVERY_ATTEMPT");
        client(14, "INTERACT_WITH_BOUNDARY");
        client(16, "WALK_TO_ENTITY");
        client(22, "BANK_WITHDRAW");
        client(23, "BANK_DEPOSIT");
        client(25, "CHANGE_PASS");
        client(29, "COMBAT_STYLE_CHANGED");
        client(31, "CONFIRM_LOGOUT");
        client(33, "DUEL_OFFER_ITEM");
        client(38, "COMMAND");
        client(45, "SLEEPWORD_ENTERED");
        client(46, "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER");
        client(50, "CAST_ON_NPC");
        client(53, "GROUND_ITEM_USE_ITEM");
        client(55, "PLAYER_ACCEPTED_INIT_TRADE_REQUEST");
        client(59, "BLINK");
        client(60, "PRAYER_ACTIVATED");
        client(64, "PRIVACY_SETTINGS_CHANGED");
        client(67, "HEARTBEAT");
        client(77, "DUEL_SECOND_ACCEPTED");
        client(79, "OBJECT_COMMAND2");
        client(84, "SKIP_TUTORIAL");
        client(90, "ITEM_COMMAND");
        client(91, "ITEM_USE_ITEM");
        client(99, "CAST_ON_SCENERY");
        client(102, "LOGOUT");
        client(103, "PLAYER_DUEL");
        client(104, "PLAYER_ACCEPTED_TRADE");
        client(111, "GAME_SETTINGS_CHANGED");
        client(113, "PLAYER_USE_ITEM");
        client(115, "USE_ITEM_ON_SCENERY");
        client(116, "QUESTION_DIALOG_ANSWER");
        client(127, "INTERACT_WITH_BOUNDARY2");
        client(132, "SOCIAL_ADD_IGNORE");
        client(135, "NPC_USE_ITEM");
        client(136, "OBJECT_COMMAND");
        client(137, "CAST_ON_SELF");
        client(142, "PLAYER_INIT_TRADE_REQUEST");
        client(153, "NPC_TALK_TO");
        client(158, "CAST_ON_LAND");
        client(161, "USE_WITH_BOUNDARY");
        client(165, "PLAYER_FOLLOW");
        client(166, "SHOP_CLOSE");
        client(167, "SOCIAL_REMOVE_FRIEND");
        client(169, "ITEM_EQUIP_FROM_INVENTORY");
        client(170, "ITEM_UNEQUIP_FROM_INVENTORY");
        client(171, "PLAYER_ATTACK");
        client(176, "DUEL_FIRST_ACCEPTED");
        client(180, "CAST_ON_BOUNDARY");
        client(187, "WALK_TO_POINT");
        client(190, "NPC_ATTACK");
        client(195, "SOCIAL_ADD_FRIEND");
        client(196, "CANCEL_RECOVERY_REQUEST");
        client(197, "DUEL_DECLINED/CHANGE_RECOVERY_REQUEST");
        client(202, "NPC_COMMAND");
        client(206, "REPORT_ABUSE");
        client(208, "SET_RECOVERY");
        client(212, "BANK_CLOSE");
        client(216, "CHAT_MESSAGE");
        client(218, "SOCIAL_SEND_PRIVATE_MESSAGE");
        client(221, "SHOP_SELL");
        client(229, "PLAYER_CAST_PVP");
        client(230, "PLAYER_DECLINED_TRADE");
        client(235, "PLAYER_APPEARANCE_CHANGE");
        client(236, "SHOP_BUY");
        client(241, "SOCIAL_REMOVE_IGNORE");
        client(246, "ITEM_DROP");
        client(247, "GROUND_ITEM_TAKE/CHANGE_DETAILS_REQUEST");
        client(249, "CAST_ON_GROUND_ITEM");
        client(253, "SET_DETAILS");
        client(254, "PRAYER_DEACTIVATED");
    }

    private Opcodes() {}

    private static void server(int opcode, String name) {
        SERVER[opcode] = name;
    }

    private static void client(int opcode, String name) {
        CLIENT[opcode] = name;
    }

    public static boolean knownServer(int opcode) {
        return opcode >= 0 && opcode < 256 && SERVER[opcode] != null;
    }

    public static boolean knownClient(int opcode) {
        return opcode >= 0 && opcode < 256 && CLIENT[opcode] != null;
    }

    public static String server(int opcode) {
        return knownServer(opcode) ? SERVER[opcode] : "UNKNOWN_" + opcode;
    }

    public static String client(int opcode) {
        return knownClient(opcode) ? CLIENT[opcode] : "UNKNOWN_" + opcode;
    }
}
