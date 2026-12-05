package fastrsc.server.protocol.rev203;

import fastrsc.server.login.Logins;
import fastrsc.server.net.Frame;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.Decoder;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.Inbound.Point;
import fastrsc.server.protocol.PacketReader;
import fastrsc.server.protocol.ParseContext;
import java.util.ArrayList;
import java.util.List;

/**
 * {@code Payload203Parser.parse} (parsers/impl/Payload203Parser.java:48-485) under a family's map, as the 196 to 202
 * parsers hand it their packets; for 196 to 201 {@code Payload201Parser}'s bank reads first (Payload201Parser.java:50-72).
 *
 * <ul>
 *   <li>Nothing throws: the whole switch sits in a {@code try} that swallows any exception (:54, :476-477), so a
 *       payload too short for its fields, an opcode outside the map (the {@code switch} of a null enum) and a chat line
 *       that does not decode all parse to null.
 *   <li>LOGIN, opcodes 0 and 1, has no case, so it parses to null too (:483).
 *   <li>Names are username hashes, chat is {@link ChatCompression}'s code, commands and sleep words newline strings.
 * </ul>
 */
public final class Parser implements Decoder {

    private static final Parser[] BY_REVISION = new Parser[Revision.values().length];

    static {
        for (Revision r : Revision.values()) {
            BY_REVISION[r.ordinal()] = new Parser(r);
        }
    }

    private final Revision revision;

    private Parser(Revision revision) {
        this.revision = revision;
    }

    public static Parser of(Revision r) {
        return BY_REVISION[r.ordinal()];
    }

    @Override
    public Inbound decode(Frame f, ParseContext c) {
        return parse(revision, f.opcode(), f.payload());
    }

    /** The record, or null where upstream's parse returns null. */
    public static Inbound parse(Revision r, int opcode, byte[] payload) {
        Op op = r.op(opcode);
        if (op == null) {
            return null;
        }
        try {
            return read(r, op, new PacketReader(payload));
        } catch (RuntimeException e) {
            return null;
        }
    }

    private static Inbound read(Revision r, Op op, PacketReader in) {
        return switch (op) {
            case COMBAT_STYLE_CHANGED -> new Inbound.CombatStyle(op, in.readByte());
            case PLAYER_APPEARANCE_CHANGE -> new Inbound.PlayerAppearance(op, in.readByte(), in.readByte(), in.readByte(), in.readByte(),
                    in.readByte(), in.readByte(), in.readByte(), in.readByte(), -1, 0, -1, -1);
            case QUESTION_DIALOG_ANSWER -> new Inbound.MenuOption(op, in.readByte());
            case CHAT_MESSAGE -> new Inbound.Chat(op, ChatCompression.decompress(in.rest()));
            case COMMAND -> new Inbound.Command(op, in.readString());
            case SOCIAL_ADD_FRIEND, SOCIAL_REMOVE_FRIEND, SOCIAL_ADD_IGNORE, SOCIAL_REMOVE_IGNORE ->
                new Inbound.Friend(op, Logins.hashToUsername(in.readLong()), null);
            case SOCIAL_SEND_PRIVATE_MESSAGE -> {
                String player = Logins.hashToUsername(in.readLong());
                yield new Inbound.Friend(op, player, ChatCompression.decompress(in.rest()));
            }
            case BANK_CLOSE -> new Inbound.Bank(op, 0, 0, false, 0, 0);
            // 196 to 201: the id and the amount, no magic number (Payload201Parser.java:56-62).
            case BANK_WITHDRAW, BANK_DEPOSIT -> r.bankWithoutMagic ? new Inbound.Bank(op, in.readShort(), in.readShort(), false, 0, 0)
                    : new Inbound.Bank(op, in.readShort(), in.readShort(), false, in.readInt(), 0);
            case SHOP_CLOSE -> new Inbound.Shop(op, 0, 0, 0, 0);
            case SHOP_BUY, SHOP_SELL -> new Inbound.Shop(op, in.readShort(), in.readInt(), 0, 1);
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
            // The target first and the spell last (:210-232).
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
                int[] ids = new int[count];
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
                int[] ids = new int[count];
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
            // The reason with 32 added, apart from the other eras' reasons (:430-436).
            case REPORT_ABUSE -> new Inbound.Report(op, Logins.hashToUsername(in.readLong()), (byte) (in.readByte() | 32), in.readByte());
            case SLEEPWORD_ENTERED -> new Inbound.Sleep(op, 0, in.readString());
            case HEARTBEAT, LOGOUT, CONFIRM_LOGOUT -> new Inbound.NoPayload(op);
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
            case KNOWN_PLAYERS -> {
                int count = in.readShort();
                int[] indices = new int[count];
                int[] appearances = new int[count];
                for (int i = 0; i < count; i++) {
                    indices[i] = in.readShort();
                    appearances[i] = in.readShort();
                }
                yield new Inbound.KnownPlayers(op, count, indices, appearances);
            }
            default -> null;
        };
    }

    private static Point point(PacketReader in) {
        int x = in.readShort();
        return new Point(x, in.readShort());
    }

    /** An offer's items (:249-253, :276-280): each an id and an amount, none noted. */
    private static void readOffer(PacketReader in, int[] ids, int[] amounts) {
        for (int slot = 0; slot < ids.length; slot++) {
            ids[slot] = in.readShort();
            amounts[slot] = in.readInt();
        }
    }

    /**
     * {@code isPossiblyValid} (Payload203Parser.java:492-655) under the family's map, as the decoder asks it of a frame
     * with a one-byte length (RSCProtocolDecoder.java:189-204); for 196 to 201 a bank packet is four bytes
     * (Payload201Parser.java:74-87). {@code length} counts the opcode. An op with no case, LOGIN's, is invalid.
     */
    public static boolean possiblyValid(Revision r, int opcode, int length) {
        Op op = r.op(opcode);
        if (op == null) {
            return false;
        }
        int n = length - 1;
        return switch (op) {
            case HEARTBEAT, CONFIRM_LOGOUT, LOGOUT, DUEL_FIRST_ACCEPTED, DUEL_DECLINED, DUEL_SECOND_ACCEPTED, SHOP_CLOSE,
                    PLAYER_ACCEPTED_INIT_TRADE_REQUEST, PLAYER_DECLINED_TRADE, PLAYER_ACCEPTED_TRADE, BANK_CLOSE -> n == 0;
            case WALK_TO_ENTITY, WALK_TO_POINT -> n >= 4;
            case COMBAT_STYLE_CHANGED, QUESTION_DIALOG_ANSWER, PRAYER_ACTIVATED, PRAYER_DEACTIVATED -> n == 1;
            case PLAYER_APPEARANCE_CHANGE, CAST_ON_GROUND_ITEM, GROUND_ITEM_USE_ITEM -> n == 8;
            case SOCIAL_ADD_IGNORE, SOCIAL_ADD_FRIEND, SOCIAL_SEND_PRIVATE_MESSAGE, SOCIAL_REMOVE_FRIEND, SOCIAL_REMOVE_IGNORE -> n >= 8;
            case DUEL_FIRST_SETTINGS_CHANGED, CAST_ON_NPC, NPC_USE_ITEM, PLAYER_CAST_PVP, PLAYER_USE_ITEM, CAST_ON_INVENTORY_ITEM,
                    ITEM_USE_ITEM, OBJECT_COMMAND, OBJECT_COMMAND2, PRIVACY_SETTINGS_CHANGED -> n == 4;
            case DUEL_OFFER_ITEM, PLAYER_ADDED_ITEMS_TO_TRADE_OFFER, CHAT_MESSAGE, COMMAND, SLEEPWORD_ENTERED -> n >= 1;
            case INTERACT_WITH_BOUNDARY, INTERACT_WITH_BOUNDARY2 -> n == 5;
            case CAST_ON_BOUNDARY, USE_WITH_BOUNDARY -> n == 7;
            case NPC_TALK_TO, NPC_COMMAND, NPC_ATTACK, PLAYER_ATTACK, PLAYER_DUEL, PLAYER_INIT_TRADE_REQUEST, PLAYER_FOLLOW,
                    ITEM_UNEQUIP_FROM_INVENTORY, ITEM_EQUIP_FROM_INVENTORY, ITEM_COMMAND, ITEM_DROP, CAST_ON_SELF, GAME_SETTINGS_CHANGED -> n == 2;
            // A genuine client bug, garbage after the item, between 179 and 204 (:575-580).
            case GROUND_ITEM_TAKE -> n >= 6;
            case CAST_ON_LAND, CAST_ON_SCENERY, USE_ITEM_ON_SCENERY, SHOP_BUY, SHOP_SELL -> n == 6;
            case REPORT_ABUSE -> n == 10;
            case BANK_WITHDRAW, BANK_DEPOSIT -> r.bankWithoutMagic ? n == 4 : n >= 8;
            case KNOWN_PLAYERS -> n >= 2;
            default -> false;
        };
    }
}
