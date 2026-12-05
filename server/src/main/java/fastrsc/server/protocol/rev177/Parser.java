package fastrsc.server.protocol.rev177;

import fastrsc.server.login.Logins;
import fastrsc.server.net.Frame;
import fastrsc.server.protocol.ChatCompression;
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
 * {@code Payload177Parser.parse} (parsers/impl/Payload177Parser.java:277-711) and the 115 and 140 parsers it was copied
 * from, under each family's map.
 *
 * <ul>
 *   <li>Nothing is caught: an opcode outside the map is a {@code switch} on a null enum, and a read past the payload
 *       throws, as the custom parser's do (:283), so the rest of the player's tick is skipped.
 *   <li>LOGIN, REGISTER_ACCOUNT, FORGOT_PASSWORD, RECOVERY_ATTEMPT and SEND_DEBUG_INFO have no case and parse to null.
 *   <li>Names are username hashes, chat is {@link ChatCompression}'s code (115's {@link Chat115}), commands and sleep
 *       words newline strings. The security blocks carry the session id the player logged in with (:555).
 *   <li>115 and 140 read a class byte after the appearance (Payload140Parser.java:300-319); 115 reads a shop's stock as a
 *       short (Payload115Parser.java:347), 140 a report without its reason (Payload140Parser.java:677-683).
 * </ul>
 */
public final class Parser implements Decoder {

    private static final Parser[] BY_REVISION = new Parser[Revision.values().length];

    static {
        for (Revision r : Revision.values()) {
            BY_REVISION[r.ordinal()] = new Parser(r);
        }
    }

    /** The {@code Classes} ordinal of each class index 115 and 140 send (Payload140Parser.java:302-318). */
    private static final int[] CLASSES = {0, 1, 2, 4, 5};

    private final Revision revision;

    private Parser(Revision revision) {
        this.revision = revision;
    }

    public static Parser of(Revision r) {
        return BY_REVISION[r.ordinal()];
    }

    @Override
    public Inbound decode(Frame f, ParseContext c) {
        return parse(revision, f.opcode(), f.payload(), c);
    }

    /**
     * The record, or null where upstream's parse returns null.
     *
     * @throws MalformedPacket an opcode outside the family's map
     * @throws RuntimeException where upstream's reads throw
     */
    public static Inbound parse(Revision r, int opcode, byte[] payload, ParseContext c) {
        Op op = r.op(opcode);
        if (op == null) {
            throw new MalformedPacket("opcode " + opcode + " is not in " + r + "'s map");
        }
        return read(r, op, new PacketReader(payload), c);
    }

    private static Inbound read(Revision r, Op op, PacketReader in, ParseContext c) {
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
                int chosenClass = -1;
                if (r != Revision.R177) {
                    int index = in.readByte();
                    chosenClass = index >= 0 && index < CLASSES.length ? CLASSES[index] : -1;
                }
                yield new Inbound.PlayerAppearance(op, headRestrictions, headType, bodyType, mustEqual2, hair, top, trousers, skin,
                        chosenClass, 0, -1, -1);
            }
            case QUESTION_DIALOG_ANSWER -> new Inbound.MenuOption(op, in.readByte());
            case CHAT_MESSAGE -> new Inbound.Chat(op, chat(r, in.rest(), c));
            case COMMAND -> new Inbound.Command(op, in.readString());
            case SOCIAL_ADD_FRIEND, SOCIAL_REMOVE_FRIEND, SOCIAL_ADD_IGNORE, SOCIAL_REMOVE_IGNORE ->
                new Inbound.Friend(op, Logins.hashToUsername(in.readLong()), null);
            case SOCIAL_SEND_PRIVATE_MESSAGE -> {
                String player = Logins.hashToUsername(in.readLong());
                yield new Inbound.Friend(op, player, chat(r, in.rest(), c));
            }
            case BANK_CLOSE -> new Inbound.Bank(op, 0, 0, false, 0, 0);
            case BANK_WITHDRAW, BANK_DEPOSIT -> new Inbound.Bank(op, in.readShort(), in.readShort(), false, 0, 0);
            case SHOP_CLOSE -> new Inbound.Shop(op, 0, 0, 0, 0);
            case SHOP_BUY, SHOP_SELL -> new Inbound.Shop(op, in.readShort(), r == Revision.R115 ? in.readShort() : in.readInt(), 0, 1);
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
            case NPC_ATTACK, NPC_COMMAND, NPC_TALK_TO, PLAYER_ATTACK, PLAYER_FOLLOW -> new Inbound.TargetMob(op, in.readShort());
            // The target first and the spell last (:437-460).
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
                // 115 has no sound setting (Payload115Parser.java:512-522).
                int sound = index == 3 && r != Revision.R115 ? value : 0;
                yield new Inbound.GameSetting(op, index, value, index == 0 ? value : 0, 0, index == 2 ? value : 0, sound);
            }
            case PRIVACY_SETTINGS_CHANGED -> new Inbound.PrivacySettings(op, 0, in.readByte(), in.readByte(), in.readByte(), in.readByte());
            case CHANGE_PASS -> changePassword(op, in, c);
            case SET_RECOVERY -> setRecovery(op, in, c);
            case SET_DETAILS -> fastrsc.server.protocol.rev235.Parser.setDetails(op, in);
            case CANCEL_RECOVERY_REQUEST, CHANGE_RECOVERY_REQUEST, CHANGE_DETAILS_REQUEST -> new Inbound.SecuritySettings(op, null, null, null, null);
            // 177 sends the reason, 64 added apart from the later eras' (:657-663); 140 none (Payload140Parser.java:677-683).
            case REPORT_ABUSE -> {
                String target = Logins.hashToUsername(in.readLong());
                yield new Inbound.Report(op, target, r == Revision.R177 ? (byte) (in.readByte() | 64) : 0, 0);
            }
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

    private static String chat(Revision r, byte[] data, ParseContext c) {
        return r == Revision.R115 ? Chat115.decode(data, c.jagWords()) : ChatCompression.decompress(data);
    }

    private static Point point(PacketReader in) {
        int x = in.readShort();
        return new Point(x, in.readShort());
    }

    /** An offer's items (:476-480, :503-507): each an id and an amount, none noted. */
    private static void readOffer(PacketReader in, int[] ids, int[] amounts) {
        for (int slot = 0; slot < ids.length; slot++) {
            ids[slot] = in.readShort();
            amounts[slot] = in.readInt();
        }
    }

    /** CHANGE_PASS (:549-589): six RSA blocks of seven characters each, held to the player's session id. */
    private static Inbound changePassword(Op op, PacketReader in, ParseContext c) {
        if (!c.securityChangeAllowed(op)) {
            return fastrsc.server.protocol.rev235.Parser.skipBlocks(op, in, 6);
        }
        byte[] data = new byte[42];
        boolean errored = fastrsc.server.protocol.rev235.Parser.blocks(in, c, 6, data, new int[] {c.sessionId()});
        String old = new String(java.util.Arrays.copyOfRange(data, 0, 20), java.nio.charset.StandardCharsets.UTF_8).trim();
        String next = new String(java.util.Arrays.copyOfRange(data, 20, 42), java.nio.charset.StandardCharsets.UTF_8).trim();
        return new Inbound.SecuritySettings(op, errored ? null : new String[] {old, next}, null, null, null);
    }

    /** SET_RECOVERY (:590-639): per question its length and text, then its answer's length and RSA blocks. */
    private static Inbound setRecovery(Op op, PacketReader in, ParseContext c) {
        int[] session = {c.sessionId()};
        boolean errored = false;
        // Undeciphered when the handler would refuse it (D-change-password-rate).
        boolean decipher = c.securityChangeAllowed(op);
        String[] questions = new String[5];
        String[] answers = new String[5];
        for (int i = 0; i < 5; i++) {
            questions[i] = new String(in.readBytes(in.readUnsignedByte()), java.nio.charset.StandardCharsets.UTF_8);
            int answerLength = in.readUnsignedByte();
            int blocks = (int) Math.ceil(answerLength / 7.0);
            byte[] data = new byte[blocks * 7];
            if (!decipher) {
                fastrsc.server.protocol.rev235.Parser.skip(in, blocks);
                continue;
            }
            errored |= fastrsc.server.protocol.rev235.Parser.blocks(in, c, blocks, data, session);
            answers[i] = new String(data, java.nio.charset.StandardCharsets.UTF_8).trim();
        }
        return errored || !decipher ? new Inbound.SecuritySettings(op, null, null, null, null)
                : new Inbound.SecuritySettings(op, null, questions, answers, null);
    }
}
