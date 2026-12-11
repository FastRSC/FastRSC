package fastrsc.server.protocol.custom;

import fastrsc.server.net.Frame;
import fastrsc.server.protocol.Decoder;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.Inbound.Point;
import fastrsc.server.protocol.MalformedPacket;
import fastrsc.server.protocol.PacketReader;
import fastrsc.server.protocol.ParseContext;
import java.util.ArrayList;
import java.util.List;

/**
 * {@code PayloadCustomParser} (parsers/impl/PayloadCustomParser.java): the custom client's packets into their records.
 *
 * <ul>
 *   <li>Its map (:22-304), with the four opcodes two ops share resolved by state at parse time (:306-344).
 *   <li>{@code isPossiblyValid}'s length tests (:346-460): a packet that fails one parses to null, so nothing runs
 *       and an open menu stays open (:475-478, Player.java:2515).
 *   <li>An opcode outside the map throws there, on its {@code switch} of a null enum (:347-348); so does a read past
 *       the payload, and an interface option, or its sub-option, that has no constant (:878-879).
 *   <li>The ops the map has and the parse does not (LOGIN, REGISTER_ACCOUNT, FORGOT_PASSWORD, RECOVERY_ATTEMPT,
 *       NPC_DEFINITION_REQUEST) parse to null (:1064-1068).
 * </ul>
 */
public final class Parser implements Decoder {

    public static final Parser INSTANCE = new Parser();

    private Parser() {}

    private static final Op[] MAP = new Op[256];

    static {
        Object[] pairs = {
            67, Op.HEARTBEAT, 16, Op.WALK_TO_ENTITY, 187, Op.WALK_TO_POINT, 31, Op.CONFIRM_LOGOUT, 102, Op.LOGOUT, 59, Op.BLINK,
            29, Op.COMBAT_STYLE_CHANGED, 116, Op.QUESTION_DIALOG_ANSWER, 235, Op.PLAYER_APPEARANCE_CHANGE, 132, Op.SOCIAL_ADD_IGNORE,
            195, Op.SOCIAL_ADD_FRIEND, 218, Op.SOCIAL_SEND_PRIVATE_MESSAGE, 167, Op.SOCIAL_REMOVE_FRIEND, 241, Op.SOCIAL_REMOVE_IGNORE,
            194, Op.SOCIAL_ADD_DELAYED_IGNORE, 176, Op.DUEL_FIRST_ACCEPTED, 33, Op.DUEL_OFFER_ITEM, 77, Op.DUEL_SECOND_ACCEPTED,
            14, Op.INTERACT_WITH_BOUNDARY, 127, Op.INTERACT_WITH_BOUNDARY2, 180, Op.CAST_ON_BOUNDARY, 161, Op.USE_WITH_BOUNDARY,
            153, Op.NPC_TALK_TO, 202, Op.NPC_COMMAND, 203, Op.NPC_COMMAND2, 190, Op.NPC_ATTACK, 50, Op.CAST_ON_NPC, 135, Op.NPC_USE_ITEM,
            229, Op.PLAYER_CAST_PVP, 113, Op.PLAYER_USE_ITEM, 171, Op.PLAYER_ATTACK, 103, Op.PLAYER_DUEL, 142, Op.PLAYER_INIT_TRADE_REQUEST,
            165, Op.PLAYER_FOLLOW, 249, Op.CAST_ON_GROUND_ITEM, 53, Op.GROUND_ITEM_USE_ITEM, 91, Op.ITEM_USE_ITEM,
            170, Op.ITEM_UNEQUIP_FROM_INVENTORY, 169, Op.ITEM_EQUIP_FROM_INVENTORY, 168, Op.ITEM_UNEQUIP_FROM_EQUIPMENT,
            172, Op.ITEM_EQUIP_FROM_BANK, 173, Op.ITEM_REMOVE_TO_BANK, 90, Op.ITEM_COMMAND, 246, Op.ITEM_DROP, 137, Op.CAST_ON_SELF,
            158, Op.CAST_ON_LAND, 136, Op.OBJECT_COMMAND, 79, Op.OBJECT_COMMAND2, 99, Op.CAST_ON_SCENERY, 115, Op.USE_ITEM_ON_SCENERY,
            166, Op.SHOP_CLOSE, 236, Op.SHOP_BUY, 221, Op.SHOP_SELL, 55, Op.PLAYER_ACCEPTED_INIT_TRADE_REQUEST, 230, Op.PLAYER_DECLINED_TRADE,
            46, Op.PLAYER_ADDED_ITEMS_TO_TRADE_OFFER, 104, Op.PLAYER_ACCEPTED_TRADE, 60, Op.PRAYER_ACTIVATED, 254, Op.PRAYER_DEACTIVATED,
            111, Op.GAME_SETTINGS_CHANGED, 216, Op.CHAT_MESSAGE, 38, Op.COMMAND, 64, Op.PRIVACY_SETTINGS_CHANGED, 206, Op.REPORT_ABUSE,
            212, Op.BANK_CLOSE, 22, Op.BANK_WITHDRAW, 23, Op.BANK_DEPOSIT, 24, Op.BANK_DEPOSIT_ALL_FROM_INVENTORY,
            26, Op.BANK_DEPOSIT_ALL_FROM_EQUIPMENT, 27, Op.BANK_SAVE_PRESET, 28, Op.BANK_LOAD_PRESET, 199, Op.INTERFACE_OPTIONS,
            45, Op.SLEEPWORD_ENTERED, 84, Op.SKIP_TUTORIAL, 86, Op.ON_BLACK_HOLE, 89, Op.NPC_DEFINITION_REQUEST, 0, Op.LOGIN,
            2, Op.REGISTER_ACCOUNT, 25, Op.CHANGE_PASS, 208, Op.SET_RECOVERY, 253, Op.SET_DETAILS, 196, Op.CANCEL_RECOVERY_REQUEST,
        };
        for (int i = 0; i < pairs.length; i += 2) {
            MAP[(Integer) pairs[i]] = (Op) pairs[i + 1];
        }
    }

    /** {@code toOpcodeEnum} and {@code resolveOpcode} (:22-344): null outside the map. */
    public static Op op(int opcode, int length, ParseContext c) {
        return switch (opcode) {
            case 4 -> c.loggedIn() ? Op.CAST_ON_INVENTORY_ITEM : Op.FORGOT_PASSWORD;
            case 8 -> c.loggedIn() ? Op.DUEL_FIRST_SETTINGS_CHANGED : Op.RECOVERY_ATTEMPT;
            case 197 -> c.duelDeclinable() ? Op.DUEL_DECLINED : Op.CHANGE_RECOVERY_REQUEST;
            case 247 -> length > 1 ? Op.GROUND_ITEM_TAKE : Op.CHANGE_DETAILS_REQUEST;
            default -> opcode >= 0 && opcode < 256 ? MAP[opcode] : null;
        };
    }

    /** {@code isPossiblyValid} (:346-460). */
    static boolean possiblyValid(Op op, int length, ParseContext c) {
        return switch (op) {
            case COMBAT_STYLE_CHANGED, QUESTION_DIALOG_ANSWER, ITEM_UNEQUIP_FROM_EQUIPMENT, ITEM_REMOVE_TO_BANK, PRAYER_ACTIVATED,
                    PRAYER_DEACTIVATED -> length == 1;
            case PLAYER_APPEARANCE_CHANGE -> length == 10;
            case BANK_SAVE_PRESET, BANK_LOAD_PRESET, ITEM_UNEQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_BANK, NPC_ATTACK,
                    NPC_COMMAND, NPC_COMMAND2, NPC_TALK_TO, PLAYER_ATTACK, PLAYER_FOLLOW, CAST_ON_SELF, PLAYER_DUEL,
                    PLAYER_INIT_TRADE_REQUEST, GAME_SETTINGS_CHANGED -> length == 2;
            case BANK_WITHDRAW -> length >= (c.wantBankNotes() ? 7 : 6);
            case BANK_DEPOSIT -> length >= 6;
            case SHOP_BUY, SHOP_SELL, USE_ITEM_ON_SCENERY, GROUND_ITEM_TAKE, CAST_ON_SCENERY, CAST_ON_LAND -> length == 6;
            case GROUND_ITEM_USE_ITEM, CAST_ON_GROUND_ITEM -> length == 8;
            case ITEM_USE_ITEM, NPC_USE_ITEM, PLAYER_USE_ITEM, BLINK, OBJECT_COMMAND, OBJECT_COMMAND2, PLAYER_CAST_PVP, CAST_ON_NPC,
                    CAST_ON_INVENTORY_ITEM, DUEL_FIRST_SETTINGS_CHANGED, PRIVACY_SETTINGS_CHANGED -> length == 4;
            case USE_WITH_BOUNDARY, ITEM_COMMAND -> length >= 7;
            case ITEM_DROP -> length >= (c.wantDropX() ? 6 : 4);
            case INTERACT_WITH_BOUNDARY, INTERACT_WITH_BOUNDARY2 -> length == 5;
            case CAST_ON_BOUNDARY -> length == 7;
            case DUEL_OFFER_ITEM, PLAYER_ADDED_ITEMS_TO_TRADE_OFFER -> length >= 1;
            case PLAYER_ACCEPTED_INIT_TRADE_REQUEST, PLAYER_ACCEPTED_TRADE, PLAYER_DECLINED_TRADE, DUEL_FIRST_ACCEPTED, DUEL_DECLINED,
                    DUEL_SECOND_ACCEPTED, HEARTBEAT, SKIP_TUTORIAL, ON_BLACK_HOLE, LOGOUT, CONFIRM_LOGOUT -> length == 0;
            case WALK_TO_POINT, WALK_TO_ENTITY -> length >= 4;
            default -> true;
        };
    }

    /** Every op the map or the shared opcodes' resolutions give. */
    public static java.util.Set<Op> ops() {
        java.util.Set<Op> out = java.util.EnumSet.of(Op.CAST_ON_INVENTORY_ITEM, Op.FORGOT_PASSWORD, Op.DUEL_FIRST_SETTINGS_CHANGED,
                Op.RECOVERY_ATTEMPT, Op.DUEL_DECLINED, Op.CHANGE_RECOVERY_REQUEST, Op.GROUND_ITEM_TAKE, Op.CHANGE_DETAILS_REQUEST);
        for (Op o : MAP) {
            if (o != null) {
                out.add(o);
            }
        }
        return out;
    }

    @Override
    public Inbound decode(Frame f, ParseContext c) {
        return parse(f.opcode(), f.payload(), f.length(), c);
    }

    /** {@code parse} (:462-1070). */
    public static Inbound parse(int opcode, byte[] payload, int length, ParseContext c) {
        Op op = op(opcode, length, c);
        if (op == null) {
            throw new MalformedPacket("opcode " + opcode + " is not in the custom map");
        }
        if (!possiblyValid(op, length, c)) {
            return null;
        }
        PacketReader in = new PacketReader(payload);
        return switch (op) {
            case COMBAT_STYLE_CHANGED -> new Inbound.CombatStyle(op, in.readByte());
            case PLAYER_APPEARANCE_CHANGE -> new Inbound.PlayerAppearance(op, in.readByte(), in.readByte(), in.readByte(), in.readByte(),
                    in.readByte(), in.readByte(), in.readByte(), in.readByte(), -1, 0, in.readByte(), in.readByte());
            case QUESTION_DIALOG_ANSWER -> new Inbound.MenuOption(op, in.readByte());
            case CHAT_MESSAGE -> new Inbound.Chat(op, in.readEncryptedString());
            case COMMAND -> new Inbound.Command(op, in.readString());
            case SOCIAL_ADD_FRIEND, SOCIAL_REMOVE_FRIEND, SOCIAL_ADD_IGNORE, SOCIAL_REMOVE_IGNORE, SOCIAL_ADD_DELAYED_IGNORE ->
                new Inbound.Friend(op, in.readString(), null);
            case SOCIAL_SEND_PRIVATE_MESSAGE -> new Inbound.Friend(op, in.readString(), in.readEncryptedString());
            case BANK_CLOSE, BANK_DEPOSIT_ALL_FROM_INVENTORY, BANK_DEPOSIT_ALL_FROM_EQUIPMENT -> new Inbound.Bank(op, 0, 0, false, 0, 0);
            case BANK_WITHDRAW, BANK_DEPOSIT -> {
                int id = in.readShort();
                int amount = in.readInt();
                boolean noted = op == Op.BANK_WITHDRAW && c.wantBankNotes() && in.readByte() == 1;
                yield new Inbound.Bank(op, id, amount, noted, 0, 0);
            }
            case BANK_SAVE_PRESET, BANK_LOAD_PRESET -> new Inbound.Bank(op, 0, 0, false, 0, in.readShort());
            case SHOP_CLOSE -> new Inbound.Shop(op, 0, 0, 0, 0);
            case SHOP_BUY, SHOP_SELL -> new Inbound.Shop(op, in.readShort(), in.readUnsignedShort(), 0, in.readUnsignedShort());
            case ITEM_UNEQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_BANK -> new Inbound.Equip(op, in.readShort());
            case ITEM_UNEQUIP_FROM_EQUIPMENT, ITEM_REMOVE_TO_BANK -> new Inbound.Equip(op, in.readByte());
            case GROUND_ITEM_USE_ITEM -> new Inbound.ItemOnGroundItem(op, point(in), in.readShort(), in.readShort());
            case ITEM_USE_ITEM -> new Inbound.ItemOnItem(op, in.readShort(), in.readShort());
            case USE_WITH_BOUNDARY -> {
                Point at = point(in);
                int direction = in.readByte();
                int slot = in.readShort();
                // A slot of -1 on a tab world is followed by the worn item's id (:601-605).
                int itemId = c.wantEquipmentTab() && slot == -1 && in.readable() >= 2 ? in.readShort() : 0;
                yield new Inbound.ItemOnObject(op, at, direction, slot, itemId);
            }
            case USE_ITEM_ON_SCENERY -> new Inbound.ItemOnObject(op, point(in), 0, in.readShort(), 0);
            case NPC_USE_ITEM, PLAYER_USE_ITEM -> new Inbound.ItemOnMob(op, in.readShort(), in.readShort());
            case BLINK -> new Inbound.TargetPosition(op, point(in), 0);
            case GROUND_ITEM_TAKE -> new Inbound.TargetPosition(op, point(in), in.readShort());
            case ITEM_COMMAND -> {
                int index = in.readShort();
                int amount = in.readInt();
                int realIndex = index == -1 && in.readable() >= 2 ? in.readShort() : 0;
                yield new Inbound.ItemCommand(op, index, amount, realIndex, in.readByte());
            }
            case ITEM_DROP -> {
                int index = in.readShort();
                int amount = c.wantDropX() ? in.readInt() : 1;
                int realIndex = index == -1 && in.readable() >= 2 ? in.readShort() : 0;
                yield new Inbound.ItemCommand(op, index, amount, realIndex, 0);
            }
            case OBJECT_COMMAND, OBJECT_COMMAND2 -> new Inbound.TargetObject(op, point(in), 0);
            case INTERACT_WITH_BOUNDARY, INTERACT_WITH_BOUNDARY2 -> new Inbound.TargetObject(op, point(in), in.readByte());
            case NPC_ATTACK, NPC_COMMAND, NPC_COMMAND2, NPC_TALK_TO, PLAYER_ATTACK, PLAYER_FOLLOW -> new Inbound.TargetMob(op, in.readShort());
            case CAST_ON_SELF -> new Inbound.Spell(op, in.readShort(), 0, null, 0);
            case PLAYER_CAST_PVP, CAST_ON_NPC, CAST_ON_INVENTORY_ITEM -> new Inbound.Spell(op, in.readShort(), in.readShort(), null, 0);
            case CAST_ON_BOUNDARY -> {
                int spell = in.readShort();
                Point at = point(in);
                yield new Inbound.Spell(op, spell, 0, at, in.readByte());
            }
            case CAST_ON_SCENERY, CAST_ON_LAND -> {
                int spell = in.readShort();
                yield new Inbound.Spell(op, spell, 0, point(in), 0);
            }
            case CAST_ON_GROUND_ITEM -> {
                int spell = in.readShort();
                Point at = point(in);
                yield new Inbound.Spell(op, spell, in.readShort(), at, 0);
            }
            case PLAYER_DUEL -> new Inbound.PlayerDuel(op, in.readShort(), 0, null, null, null, 0, 0, 0, 0);
            case DUEL_FIRST_SETTINGS_CHANGED -> new Inbound.PlayerDuel(op, 0, 0, null, null, null, in.readByte(), in.readByte(), in.readByte(),
                    in.readByte());
            case DUEL_OFFER_ITEM -> {
                int count = in.readByte();
                int[] ids = items(count);
                int[] amounts = new int[count];
                boolean[] noted = new boolean[count];
                readOffer(in, ids, amounts, noted);
                yield new Inbound.PlayerDuel(op, 0, count, ids, amounts, noted, 0, 0, 0, 0);
            }
            case DUEL_FIRST_ACCEPTED, DUEL_DECLINED, DUEL_SECOND_ACCEPTED -> new Inbound.PlayerDuel(op, 0, 0, null, null, null, 0, 0, 0, 0);
            case PLAYER_INIT_TRADE_REQUEST -> new Inbound.PlayerTrade(op, in.readShort(), 0, null, null, null, 0);
            case PLAYER_ACCEPTED_INIT_TRADE_REQUEST, PLAYER_ACCEPTED_TRADE, PLAYER_DECLINED_TRADE ->
                new Inbound.PlayerTrade(op, 0, 0, null, null, null, 0);
            case PLAYER_ADDED_ITEMS_TO_TRADE_OFFER -> {
                int count = in.readByte();
                int[] ids = items(count);
                int[] amounts = new int[count];
                boolean[] noted = new boolean[count];
                readOffer(in, ids, amounts, noted);
                yield new Inbound.PlayerTrade(op, 0, count, ids, amounts, noted, 0);
            }
            case PRAYER_ACTIVATED, PRAYER_DEACTIVATED -> new Inbound.Prayer(op, in.readByte());
            case GAME_SETTINGS_CHANGED -> {
                int index = in.readByte();
                int value = in.readByte();
                yield new Inbound.GameSetting(op, index, value, index == 0 ? value : 0, 0, index == 2 ? value : 0, index == 3 ? value : 0);
            }
            case PRIVACY_SETTINGS_CHANGED -> new Inbound.PrivacySettings(op, 0, in.readByte(), in.readByte(), in.readByte(), in.readByte());
            case CHANGE_PASS -> {
                String old = in.readString().trim();
                String next = in.readString().trim();
                yield new Inbound.SecuritySettings(op, new String[] {old, next}, null, null, null);
            }
            case SET_RECOVERY -> {
                String[] questions = new String[5];
                String[] answers = new String[5];
                for (int i = 0; i < 5; i++) {
                    questions[i] = in.readString().trim();
                    answers[i] = normalize(in.readString(), 50);
                }
                yield new Inbound.SecuritySettings(op, null, questions, answers, null);
            }
            case SET_DETAILS -> {
                String[] details = new String[4];
                for (int i = 0; i < 4; i++) {
                    details[i] = in.readString();
                }
                yield new Inbound.SecuritySettings(op, null, null, null, details);
            }
            case CANCEL_RECOVERY_REQUEST, CHANGE_RECOVERY_REQUEST, CHANGE_DETAILS_REQUEST ->
                new Inbound.SecuritySettings(op, null, null, null, null);
            case INTERFACE_OPTIONS -> options(op, in);
            case REPORT_ABUSE -> new Inbound.Report(op, in.readString(), in.readByte(), in.readByte());
            // The delay is the parser's own placeholder (:1034).
            case SLEEPWORD_ENTERED -> new Inbound.Sleep(op, 100, in.readString());
            case HEARTBEAT, SKIP_TUTORIAL, ON_BLACK_HOLE, LOGOUT, CONFIRM_LOGOUT -> new Inbound.NoPayload(op);
            case WALK_TO_POINT, WALK_TO_ENTITY -> walk(op, in);
            default -> null;
        };
    }

    private static Point point(PacketReader in) {
        int x = in.readShort();
        return new Point(x, in.readShort());
    }

    /** {@code new int[count]}, which throws on a negative count (:759, :796). */
    private static int[] items(int count) {
        if (count < 0) {
            throw new MalformedPacket("negative offer count " + count);
        }
        return new int[count];
    }

    /** An offer's items (:762-769, :799-806): whole items of eight bytes while they last, the rest left at their zeros. */
    private static void readOffer(PacketReader in, int[] ids, int[] amounts, boolean[] noted) {
        for (int slot = 0; slot < ids.length; slot++) {
            if (in.readable() < 8) {
                break;
            }
            ids[slot] = in.readShort();
            amounts[slot] = in.readInt();
            noted[slot] = in.readShort() == 1;
        }
    }

    /** WALK_TO_POINT and WALK_TO_ENTITY (:1048-1061): the first step, then a pair of offset bytes while two remain. */
    private static Inbound walk(Op op, PacketReader in) {
        Point first = point(in);
        int n = in.readable() / 2;
        List<Point> steps = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            int dx = in.readByte();
            steps.add(new Point(dx, in.readByte()));
        }
        return new Inbound.Walk(op, first, steps);
    }

    /** INTERFACE_OPTIONS (:875-1022): the option, then what its kind carries; an unknown kind throws. */
    private static Inbound options(Op op, PacketReader in) {
        int index = in.readByte();
        int value = 0;
        int value2 = 0;
        int value3 = 0;
        int slot = 0;
        int to = 0;
        String pin = null;
        int id = 0;
        int amount = 0;
        int price = 0;
        String name = null;
        String tag = null;
        String player = null;
        switch (index) {
            case SWAP_CERT, SWAP_NOTE -> value = in.readByte();
            case BANK_SWAP, BANK_INSERT, INVENTORY_INSERT, INVENTORY_SWAP -> {
                slot = in.readInt();
                to = in.readInt();
            }
            case CANCEL_BATCH, UNUSED -> {}
            case IRONMAN_MODE -> {
                value = in.readByte();
                if (value == 0 || value == 1) {
                    value2 = in.readByte();
                }
            }
            case BANK_PIN -> {
                value = in.readByte();
                if (value == 0) {
                    pin = in.readString();
                }
            }
            case AUCTION -> {
                value = in.readByte();
                switch (value) {
                    case 0 -> {
                        id = in.readInt();
                        amount = in.readInt();
                    }
                    case 1 -> {
                        id = in.readInt();
                        amount = in.readInt();
                        price = in.readInt();
                    }
                    case 2, 5 -> id = in.readInt();
                    case 3, 4 -> {}
                    default -> throw unknown("auction", value);
                }
            }
            case CLAN -> {
                value = in.readByte();
                switch (value) {
                    case 0 -> {
                        name = in.readString();
                        tag = in.readString();
                    }
                    case 1, 3, 4, 8 -> {}
                    case 2, 5 -> player = in.readString();
                    case 6 -> {
                        player = in.readString();
                        value2 = in.readByte();
                    }
                    case 7 -> {
                        value2 = in.readByte();
                        if (value2 >= 0 && value2 <= 3) {
                            value3 = in.readByte();
                        }
                    }
                    default -> throw unknown("clan", value);
                }
            }
            case PARTY -> {
                value = in.readByte();
                switch (value) {
                    case 2 -> {
                        id = in.readShort();
                        name = in.readString();
                        tag = in.readString();
                    }
                    case 0, 1, 3, 4, 8 -> {}
                    case 5 -> player = in.readString();
                    case 6 -> {
                        player = in.readString();
                        value2 = in.readByte();
                    }
                    case 7 -> {
                        value2 = in.readByte();
                        if (value2 >= 0 && value2 <= 3) {
                            value3 = in.readByte();
                        }
                    }
                    case 9 -> {
                        player = in.readString();
                        name = in.readString();
                        tag = in.readString();
                    }
                    default -> throw unknown("party", value);
                }
            }
            case POINTS -> {
                // PointsOptions runs to LOAD_PRESET5, 18; the presets read no amount (PayloadCustomParser.java:998-1017).
                value = in.readByte();
                if (value < 0 || value > 18) {
                    throw unknown("points", value);
                }
                if (value <= 13) {
                    amount = in.readInt();
                }
            }
            default -> throw unknown("interface", index);
        }
        return new Inbound.Options(op, index, value, value2, value3, slot, to, pin, id, amount, price, name, tag, player);
    }

    /** {@code InterfaceOptions}' ids (constants/custom/InterfaceOptions.java). */
    public static final int SWAP_CERT = 0;
    public static final int SWAP_NOTE = 1;
    public static final int BANK_SWAP = 2;
    public static final int BANK_INSERT = 3;
    public static final int INVENTORY_INSERT = 4;
    public static final int INVENTORY_SWAP = 5;
    public static final int CANCEL_BATCH = 6;
    public static final int IRONMAN_MODE = 7;
    public static final int BANK_PIN = 8;
    public static final int UNUSED = 9;
    public static final int AUCTION = 10;
    public static final int CLAN = 11;
    public static final int PARTY = 12;
    public static final int POINTS = 13;

    /** A kind's {@code getById} null, which its {@code switch} throws on. */
    private static MalformedPacket unknown(String kind, int value) {
        return new MalformedPacket("a " + kind + " option " + value + " that PayloadCustomParser cannot read");
    }

    /** {@code DataConversions.normalize} (DataConversions.java:193-202). */
    public static String normalize(String s, int len) {
        StringBuilder padded = new StringBuilder();
        for (int j = 0; j < len; j++) {
            if (j >= s.length()) {
                padded.append(' ');
            } else {
                char ch = s.charAt(j);
                padded.append(ch >= 'a' && ch <= 'z' || ch >= 'A' && ch <= 'Z' || ch >= '0' && ch <= '9' ? ch : '_');
            }
        }
        char[] chars = padded.toString().replaceAll("[\\s_]+", "_").trim().toCharArray();
        if (chars.length > 0 && chars[0] == '_') {
            chars[0] = ' ';
        }
        if (chars.length > 0 && chars[chars.length - 1] == '_') {
            chars[chars.length - 1] = ' ';
        }
        return String.valueOf(chars).toLowerCase().trim();
    }
}
