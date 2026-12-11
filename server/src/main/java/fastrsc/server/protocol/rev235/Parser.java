package fastrsc.server.protocol.rev235;

import fastrsc.server.net.Frame;
import fastrsc.server.protocol.Decoder;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.Inbound.Point;
import fastrsc.server.protocol.MalformedPacket;
import fastrsc.server.protocol.PacketReader;
import fastrsc.server.protocol.ParseContext;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * {@code Payload235Parser} (parsers/impl/Payload235Parser.java): a 235 client's packets into their records.
 *
 * <ul>
 *   <li>Its map (:22-266), the four shared opcodes resolved by state at parse time (:268-306).
 *   <li>No length test: a payload too short for its fields throws on the read, and so does an opcode outside the map,
 *       on the {@code switch} of a null enum (:314).
 *   <li>LOGIN, REGISTER_ACCOUNT, FORGOT_PASSWORD and RECOVERY_ATTEMPT have no case, so they parse to null (:723-729).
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
            176, Op.DUEL_FIRST_ACCEPTED, 33, Op.DUEL_OFFER_ITEM, 77, Op.DUEL_SECOND_ACCEPTED, 14, Op.INTERACT_WITH_BOUNDARY,
            127, Op.INTERACT_WITH_BOUNDARY2, 180, Op.CAST_ON_BOUNDARY, 161, Op.USE_WITH_BOUNDARY, 153, Op.NPC_TALK_TO, 202, Op.NPC_COMMAND,
            190, Op.NPC_ATTACK, 50, Op.CAST_ON_NPC, 135, Op.NPC_USE_ITEM, 229, Op.PLAYER_CAST_PVP, 113, Op.PLAYER_USE_ITEM,
            171, Op.PLAYER_ATTACK, 103, Op.PLAYER_DUEL, 142, Op.PLAYER_INIT_TRADE_REQUEST, 165, Op.PLAYER_FOLLOW, 249, Op.CAST_ON_GROUND_ITEM,
            53, Op.GROUND_ITEM_USE_ITEM, 91, Op.ITEM_USE_ITEM, 170, Op.ITEM_UNEQUIP_FROM_INVENTORY, 169, Op.ITEM_EQUIP_FROM_INVENTORY,
            90, Op.ITEM_COMMAND, 246, Op.ITEM_DROP, 137, Op.CAST_ON_SELF, 158, Op.CAST_ON_LAND, 136, Op.OBJECT_COMMAND, 79, Op.OBJECT_COMMAND2,
            99, Op.CAST_ON_SCENERY, 115, Op.USE_ITEM_ON_SCENERY, 166, Op.SHOP_CLOSE, 236, Op.SHOP_BUY, 221, Op.SHOP_SELL,
            55, Op.PLAYER_ACCEPTED_INIT_TRADE_REQUEST, 230, Op.PLAYER_DECLINED_TRADE, 46, Op.PLAYER_ADDED_ITEMS_TO_TRADE_OFFER,
            104, Op.PLAYER_ACCEPTED_TRADE, 60, Op.PRAYER_ACTIVATED, 254, Op.PRAYER_DEACTIVATED, 111, Op.GAME_SETTINGS_CHANGED,
            216, Op.CHAT_MESSAGE, 38, Op.COMMAND, 64, Op.PRIVACY_SETTINGS_CHANGED, 206, Op.REPORT_ABUSE, 212, Op.BANK_CLOSE,
            22, Op.BANK_WITHDRAW, 23, Op.BANK_DEPOSIT, 45, Op.SLEEPWORD_ENTERED, 84, Op.SKIP_TUTORIAL, 0, Op.LOGIN,
            2, Op.REGISTER_ACCOUNT, 25, Op.CHANGE_PASS, 208, Op.SET_RECOVERY, 253, Op.SET_DETAILS, 196, Op.CANCEL_RECOVERY_REQUEST,
        };
        for (int i = 0; i < pairs.length; i += 2) {
            MAP[(Integer) pairs[i]] = (Op) pairs[i + 1];
        }
    }

    /** {@code toOpcodeEnum} and {@code resolveOpcode} (:22-306): null outside the map. */
    public static Op op(int opcode, int length, ParseContext c) {
        return switch (opcode) {
            case 4 -> c.loggedIn() ? Op.CAST_ON_INVENTORY_ITEM : Op.FORGOT_PASSWORD;
            case 8 -> c.loggedIn() ? Op.DUEL_FIRST_SETTINGS_CHANGED : Op.RECOVERY_ATTEMPT;
            case 197 -> c.duelDeclinable() ? Op.DUEL_DECLINED : Op.CHANGE_RECOVERY_REQUEST;
            case 247 -> length > 1 ? Op.GROUND_ITEM_TAKE : Op.CHANGE_DETAILS_REQUEST;
            default -> opcode >= 0 && opcode < 256 ? MAP[opcode] : null;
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

    /**
     * {@code parse} (:308-731).
     *
     * @param length {@code Packet.getLength}, which tells the two packets opcode 247 is apart (:297-303)
     */
    public static Inbound parse(int opcode, byte[] payload, int length, ParseContext c) {
        Op op = op(opcode, length, c);
        if (op == null) {
            throw new MalformedPacket("opcode " + opcode + " is not in the 235 map");
        }
        PacketReader in = new PacketReader(payload);
        return switch (op) {
            case COMBAT_STYLE_CHANGED -> new Inbound.CombatStyle(op, in.readByte());
            case PLAYER_APPEARANCE_CHANGE -> new Inbound.PlayerAppearance(op, in.readByte(), in.readByte(), in.readByte(), in.readByte(),
                    in.readByte(), in.readByte(), in.readByte(), in.readByte(), -1, 0, -1, -1);
            case QUESTION_DIALOG_ANSWER -> new Inbound.MenuOption(op, in.readByte());
            case CHAT_MESSAGE -> new Inbound.Chat(op, in.readEncryptedString());
            case COMMAND -> new Inbound.Command(op, in.readZeroPaddedString());
            case SOCIAL_ADD_FRIEND, SOCIAL_REMOVE_FRIEND, SOCIAL_ADD_IGNORE, SOCIAL_REMOVE_IGNORE ->
                new Inbound.Friend(op, in.readZeroPaddedString(), null);
            case SOCIAL_SEND_PRIVATE_MESSAGE -> new Inbound.Friend(op, in.readZeroPaddedString(), in.readEncryptedString());
            case BANK_CLOSE -> new Inbound.Bank(op, 0, 0, false, 0, 0);
            case BANK_WITHDRAW, BANK_DEPOSIT -> new Inbound.Bank(op, in.readShort(), in.readInt(), false, in.readInt(), 0);
            case SHOP_CLOSE -> new Inbound.Shop(op, 0, 0, 0, 0);
            case SHOP_BUY, SHOP_SELL -> new Inbound.Shop(op, in.readShort(), in.readUnsignedShort(), 0, in.readUnsignedShort());
            case ITEM_UNEQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_INVENTORY -> new Inbound.Equip(op, in.readShort());
            case GROUND_ITEM_USE_ITEM -> {
                Point at = point(in);
                int groundItemId = in.readShort();
                yield new Inbound.ItemOnGroundItem(op, at, in.readShort(), groundItemId);
            }
            case ITEM_USE_ITEM -> new Inbound.ItemOnItem(op, in.readShort(), in.readShort());
            case USE_WITH_BOUNDARY -> {
                Point at = point(in);
                int direction = in.readByte();
                yield new Inbound.ItemOnObject(op, at, direction, in.readShort(), 0);
            }
            case USE_ITEM_ON_SCENERY -> new Inbound.ItemOnObject(op, point(in), 0, in.readShort(), 0);
            case NPC_USE_ITEM, PLAYER_USE_ITEM -> new Inbound.ItemOnMob(op, in.readShort(), in.readShort());
            case BLINK -> new Inbound.TargetPosition(op, point(in), 0);
            case GROUND_ITEM_TAKE -> new Inbound.TargetPosition(op, point(in), in.readShort());
            case ITEM_COMMAND, ITEM_DROP -> new Inbound.ItemCommand(op, in.readShort(), 1, 0, 0);
            case OBJECT_COMMAND, OBJECT_COMMAND2 -> new Inbound.TargetObject(op, point(in), 0);
            case INTERACT_WITH_BOUNDARY, INTERACT_WITH_BOUNDARY2 -> new Inbound.TargetObject(op, point(in), in.readByte());
            case NPC_ATTACK, NPC_COMMAND, NPC_TALK_TO, PLAYER_ATTACK, PLAYER_FOLLOW -> new Inbound.TargetMob(op, in.readShort());
            // The target first and the spell last (:478-497).
            case CAST_ON_SELF -> new Inbound.Spell(op, in.readShort(), 0, null, 0);
            case PLAYER_CAST_PVP, CAST_ON_NPC, CAST_ON_INVENTORY_ITEM -> {
                int target = in.readShort();
                yield new Inbound.Spell(op, in.readShort(), target, null, 0);
            }
            case CAST_ON_BOUNDARY -> {
                Point at = point(in);
                int direction = in.readByte();
                yield new Inbound.Spell(op, in.readShort(), 0, at, direction);
            }
            case CAST_ON_SCENERY, CAST_ON_LAND -> {
                Point at = point(in);
                yield new Inbound.Spell(op, in.readShort(), 0, at, 0);
            }
            case CAST_ON_GROUND_ITEM -> {
                Point at = point(in);
                int target = in.readShort();
                yield new Inbound.Spell(op, in.readShort(), target, at, 0);
            }
            case PLAYER_DUEL -> new Inbound.PlayerDuel(op, in.readShort(), 0, null, null, null, 0, 0, 0, 0);
            case DUEL_OFFER_ITEM -> {
                int count = in.readByte();
                int[] ids = items(count);
                int[] amounts = new int[count];
                readOffer(in, ids, amounts);
                yield new Inbound.PlayerDuel(op, 0, count, ids, amounts, new boolean[count], 0, 0, 0, 0);
            }
            case DUEL_FIRST_SETTINGS_CHANGED -> new Inbound.PlayerDuel(op, 0, 0, null, null, null, in.readByte(), in.readByte(), in.readByte(),
                    in.readByte());
            case DUEL_FIRST_ACCEPTED, DUEL_DECLINED, DUEL_SECOND_ACCEPTED -> new Inbound.PlayerDuel(op, 0, 0, null, null, null, 0, 0, 0, 0);
            case PLAYER_INIT_TRADE_REQUEST -> new Inbound.PlayerTrade(op, in.readShort(), 0, null, null, null, 0);
            case PLAYER_ADDED_ITEMS_TO_TRADE_OFFER -> {
                int count = in.readByte();
                int[] ids = items(count);
                int[] amounts = new int[count];
                readOffer(in, ids, amounts);
                yield new Inbound.PlayerTrade(op, 0, count, ids, amounts, new boolean[count], 0);
            }
            case PLAYER_ACCEPTED_INIT_TRADE_REQUEST, PLAYER_ACCEPTED_TRADE, PLAYER_DECLINED_TRADE ->
                new Inbound.PlayerTrade(op, 0, 0, null, null, null, 0);
            case PRAYER_ACTIVATED, PRAYER_DEACTIVATED -> new Inbound.Prayer(op, in.readByte());
            case GAME_SETTINGS_CHANGED -> {
                int index = in.readByte();
                int value = in.readByte();
                yield new Inbound.GameSetting(op, index, value, index == 0 ? value : 0, 0, index == 2 ? value : 0, index == 3 ? value : 0);
            }
            case PRIVACY_SETTINGS_CHANGED -> new Inbound.PrivacySettings(op, 0, in.readByte(), in.readByte(), in.readByte(), in.readByte());
            case CHANGE_PASS -> changePassword(op, in, c);
            case SET_RECOVERY -> setRecovery(op, in, c);
            case SET_DETAILS -> setDetails(op, in);
            case CANCEL_RECOVERY_REQUEST, CHANGE_RECOVERY_REQUEST, CHANGE_DETAILS_REQUEST ->
                new Inbound.SecuritySettings(op, null, null, null, null);
            case REPORT_ABUSE -> new Inbound.Report(op, in.readZeroPaddedString(), in.readByte(), in.readByte());
            case SLEEPWORD_ENTERED -> new Inbound.Sleep(op, in.readUnsignedByte(), in.readZeroPaddedString());
            case HEARTBEAT, SKIP_TUTORIAL, LOGOUT, CONFIRM_LOGOUT -> new Inbound.NoPayload(op);
            case WALK_TO_POINT, WALK_TO_ENTITY -> {
                Point first = point(in);
                int n = in.readable() / 2;
                List<Point> steps = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    int dx = in.readByte();
                    steps.add(new Point(dx, in.readByte()));
                }
                yield new Inbound.Walk(op, first, steps);
            }
            default -> null;
        };
    }

    private static Point point(PacketReader in) {
        int x = in.readShort();
        return new Point(x, in.readShort());
    }

    /** {@code new int[count]}, which throws on a negative count (:502, :531). */
    private static int[] items(int count) {
        if (count < 0) {
            throw new MalformedPacket("negative offer count " + count);
        }
        return new int[count];
    }

    /** An offer's items (:505-509, :534-538): each an id and an amount, none noted. */
    private static void readOffer(PacketReader in, int[] ids, int[] amounts) {
        for (int slot = 0; slot < ids.length; slot++) {
            ids[slot] = in.readShort();
            amounts[slot] = in.readInt();
        }
    }

    /** CHANGE_PASS (:581-621): six RSA blocks of seven characters each, the session id they carry -1 at first. */
    private static Inbound changePassword(Op op, PacketReader in, ParseContext c) {
        if (!c.securityChangeAllowed(op)) {
            return skipBlocks(op, in, 6);
        }
        byte[] data = new byte[42];
        boolean errored = blocks(in, c, 6, data, new int[] {-1});
        String old = new String(Arrays.copyOfRange(data, 0, 20), StandardCharsets.UTF_8).trim();
        String next = new String(Arrays.copyOfRange(data, 20, 42), StandardCharsets.UTF_8).trim();
        return new Inbound.SecuritySettings(op, errored ? null : new String[] {old, next}, null, null, null);
    }

    /** SET_RECOVERY (:622-671): per question its length and text, then its answer's length and RSA blocks. */
    private static Inbound setRecovery(Op op, PacketReader in, ParseContext c) {
        int[] session = {-1};
        boolean errored = false;
        // Undeciphered when the handler would refuse it (D-change-password-rate).
        boolean decipher = c.securityChangeAllowed(op);
        String[] questions = new String[5];
        String[] answers = new String[5];
        for (int i = 0; i < 5; i++) {
            questions[i] = new String(in.readBytes(in.readUnsignedByte()), StandardCharsets.UTF_8);
            int answerLength = in.readUnsignedByte();
            int blocks = (int) Math.ceil(answerLength / 7.0);
            byte[] data = new byte[blocks * 7];
            if (!decipher) {
                skip(in, blocks);
                continue;
            }
            errored |= blocks(in, c, blocks, data, session);
            answers[i] = new String(data, StandardCharsets.UTF_8).trim();
        }
        return errored || !decipher ? new Inbound.SecuritySettings(op, null, null, null, null)
                : new Inbound.SecuritySettings(op, null, questions, answers, null);
    }

    /**
     * A CHANGE_PASS whose {@code n} blocks are read past undeciphered, its passwords none: the player may not change its
     * password now, so the handler refuses it without deciphering them,
     * a deliberate deviation (design §2, D-change-password-rate).
     */
    public static Inbound skipBlocks(Op op, PacketReader in, int n) {
        skip(in, n);
        return new Inbound.SecuritySettings(op, null, null, null, null);
    }

    /** {@code n} RSA blocks read past undeciphered. */
    public static void skip(PacketReader in, int n) {
        for (int i = 0; i < n; i++) {
            var _ = in.readBytes(in.readUnsignedByte());
        }
    }

    /**
     * Upstream's block loop: each block's length and RSA bytes, the session id at bytes 4 to 8 of the first block of 15
     * taken and every later one held to it, seven characters from byte 8 copied while nothing has failed. True once one
     * has failed.
     */
    public static boolean blocks(PacketReader in, ParseContext c, int n, byte[] data, int[] session) {
        boolean errored = false;
        for (int i = 0; i < n; i++) {
            byte[] dec = c.decryptRsa(in.readBytes(in.readUnsignedByte()));
            int received = java.nio.ByteBuffer.wrap(Arrays.copyOfRange(dec, 4, 8)).getInt();
            if (session[0] == -1 && dec.length == 15) {
                session[0] = received;
            } else if (session[0] != received || dec.length != 15) {
                errored = true;
            }
            if (!errored) {
                System.arraycopy(dec, 8, data, i * 7, 7);
            }
        }
        return errored;
    }

    /** SET_DETAILS (:672-685): four strings each after its length, any cut short failing the lot. */
    public static Inbound setDetails(Op op, PacketReader in) {
        String[] details = new String[4];
        boolean errored = false;
        for (int i = 0; i < 4; i++) {
            int length = in.readUnsignedByte();
            details[i] = new String(in.readBytes(length), StandardCharsets.UTF_8);
            if (details[i].length() != length) {
                errored = true;
            }
        }
        return new Inbound.SecuritySettings(op, null, null, null, errored ? null : details);
    }
}
