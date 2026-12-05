package fastrsc.server.protocol.rev69;

import fastrsc.server.login.Logins;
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
 * {@code Payload69Parser.parse} (parsers/impl/Payload69Parser.java:193-536), which 38's repeats (Payload38Parser.java).
 *
 * <ul>
 *   <li>Nothing is caught: an opcode outside the map is a {@code switch} on a null enum, and a read past the payload
 *       throws.
 *   <li>LOGIN and REGISTER_ACCOUNT have no case and parse to null.
 *   <li>Chat is plain text to a newline; a line starting with "/" or "::" is a command (:246-263). A private message is
 *       a name hash, a length byte and that many characters (:264-275). Upstream reads the length signed, so a message
 *       of 128 characters or more reads as none (:272-273); fastrsc reads it unsigned, a deliberate deviation (design §2, U50).
 *   <li>A spell is its book and its index there ({@link Inbound.Spell#RETRO}); a shop packet the price; a trade offer's
 *       amounts are unsigned shorts; the appearance carries a class and a PK mode, the privacy settings the hidden
 *       status and a byte the parser skips, a password change only the new password.
 * </ul>
 */
public final class Parser implements Decoder {

    public static final Parser INSTANCE = new Parser();

    private Parser() {}

    @Override
    public Inbound decode(Frame f, ParseContext c) {
        return parse(f.opcode(), f.payload());
    }

    /**
     * The record, or null where upstream's parse returns null.
     *
     * @throws MalformedPacket an opcode outside the map
     * @throws RuntimeException where upstream's reads throw
     */
    public static Inbound parse(int opcode, byte[] payload) {
        Op op = Revision.op(opcode);
        if (op == null) {
            throw new MalformedPacket("opcode " + opcode + " is not in 69's map");
        }
        return read(op, new PacketReader(payload));
    }

    private static Inbound read(Op op, PacketReader in) {
        return switch (op) {
            case COMBAT_STYLE_CHANGED -> new Inbound.CombatStyle(op, in.readByte());
            case PLAYER_APPEARANCE_CHANGE -> {
                int headRestrictions = in.readByte();
                int headType = in.readByte();
                int bodyType = in.readByte();
                int mustEqual2 = in.readByte();
                int hair = in.readByte();
                int top = in.readByte();
                int trousers = in.readByte();
                int skin = in.readByte();
                // Adventurer, warrior, wizard, necromancer and ranger, Classes' first five (:217-234).
                int index = in.readByte();
                int chosenClass = index >= 0 && index <= 4 ? index : -1;
                yield new Inbound.PlayerAppearance(op, headRestrictions, headType, bodyType, mustEqual2, hair, top, trousers, skin,
                        chosenClass, in.readByte(), -1, -1);
            }
            case QUESTION_DIALOG_ANSWER -> new Inbound.MenuOption(op, in.readByte());
            case CHAT_MESSAGE -> {
                String message = in.readString();
                if (message.startsWith("/")) {
                    yield new Inbound.Command(Op.COMMAND, message.substring(1));
                }
                if (message.startsWith("::")) {
                    yield new Inbound.Command(Op.COMMAND, message.substring(2));
                }
                yield new Inbound.Chat(op, message);
            }
            case SOCIAL_ADD_FRIEND, SOCIAL_REMOVE_FRIEND, SOCIAL_ADD_IGNORE, SOCIAL_REMOVE_IGNORE ->
                new Inbound.Friend(op, Logins.hashToUsername(in.readLong()), null);
            case SOCIAL_SEND_PRIVATE_MESSAGE -> {
                String player = Logins.hashToUsername(in.readLong());
                int length = in.readUnsignedByte();
                yield new Inbound.Friend(op, player, in.readFixedString(length));
            }
            case SHOP_CLOSE -> new Inbound.Shop(op, 0, 0, 0, 0);
            case SHOP_BUY, SHOP_SELL -> new Inbound.Shop(op, in.readShort(), 0, in.readUnsignedShort(), 1);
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
            case GROUND_ITEM_TAKE -> new Inbound.TargetPosition(op, point(in), in.readShort());
            case ITEM_COMMAND, ITEM_DROP -> new Inbound.ItemCommand(op, in.readShort(), 1, 0, 0);
            case OBJECT_COMMAND, OBJECT_COMMAND2 -> new Inbound.TargetObject(op, point(in), 0);
            case INTERACT_WITH_BOUNDARY, INTERACT_WITH_BOUNDARY2 -> new Inbound.TargetObject(op, point(in), in.readByte());
            case NPC_ATTACK, NPC_TALK_TO, PLAYER_ATTACK, PLAYER_FOLLOW -> new Inbound.TargetMob(op, in.readShort());
            case CAST_ON_SELF -> new Inbound.Spell(op, spell(in), 0, null, 0);
            case PLAYER_CAST_PVP, CAST_ON_NPC, CAST_ON_INVENTORY_ITEM -> {
                int target = in.readShort();
                yield new Inbound.Spell(op, spell(in), target, null, 0);
            }
            case CAST_ON_BOUNDARY -> {
                Point at = point(in);
                int direction = in.readByte();
                yield new Inbound.Spell(op, spell(in), 0, at, direction);
            }
            case CAST_ON_SCENERY, CAST_ON_LAND -> {
                Point at = point(in);
                yield new Inbound.Spell(op, spell(in), 0, at, 0);
            }
            case CAST_ON_GROUND_ITEM -> {
                Point at = point(in);
                int target = in.readShort();
                yield new Inbound.Spell(op, spell(in), target, at, 0);
            }
            case PLAYER_INIT_TRADE_REQUEST -> new Inbound.PlayerTrade(op, in.readShort(), 0, null, null, null, 0);
            case PLAYER_ACCEPTED_INIT_TRADE_REQUEST -> new Inbound.PlayerTrade(op, 0, 0, null, null, null, in.readByte());
            case PLAYER_DECLINED_TRADE -> new Inbound.PlayerTrade(op, 0, 0, null, null, null, 0);
            case PLAYER_ADDED_ITEMS_TO_TRADE_OFFER -> {
                int count = in.readByte();
                int[] ids = new int[count];
                int[] amounts = new int[count];
                for (int slot = 0; slot < count; slot++) {
                    ids[slot] = in.readShort();
                    amounts[slot] = in.readUnsignedShort();
                }
                yield new Inbound.PlayerTrade(op, 0, count, ids, amounts, new boolean[count], 0);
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
            // 1 is the PK mode, and there is no sound setting (:469-482).
            case GAME_SETTINGS_CHANGED -> {
                int index = in.readByte();
                int value = in.readByte();
                yield new Inbound.GameSetting(op, index, value, index == 0 ? value : 0, index == 1 ? value : 0, index == 2 ? value : 0, 0);
            }
            case PRIVACY_SETTINGS_CHANGED -> {
                int hideStatus = in.readByte();
                int blockChat = in.readByte();
                int blockPrivate = in.readByte();
                int blockTrade = in.readByte();
                in.readByte();
                yield new Inbound.PrivacySettings(op, hideStatus, blockChat, blockPrivate, blockTrade, 0);
            }
            case CHANGE_PASS -> new Inbound.SecuritySettings(op, new String[] {"", in.readFixedString(20).trim()}, null, null, null);
            case HEARTBEAT, CONFIRM_LOGOUT -> new Inbound.NoPayload(op);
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
            case SEND_DEBUG_INFO -> new Inbound.DebugInfo(op, in.readString());
            default -> null;
        };
    }

    /**
     * The book byte, 1 for the evil book and anything else the good one, then the index in it (Payload69Parser.java:389-430);
     * -1 for an index past the book's five, which upstream parses to a null spell.
     */
    private static int spell(PacketReader in) {
        boolean evil = in.readByte() == 1;
        int index = in.readByte();
        if (index < 0 || index > 4) {
            return -1;
        }
        return Inbound.Spell.RETRO + (evil ? 5 : 0) + index;
    }

    private static Point point(PacketReader in) {
        int x = in.readShort();
        return new Point(x, in.readShort());
    }
}
