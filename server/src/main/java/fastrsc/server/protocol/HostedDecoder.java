package fastrsc.server.protocol;

import fastrsc.server.net.Frame;
import fastrsc.server.protocol.Inbound.Op;
import fastrsc.server.protocol.Inbound.Point;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * A hosted bot's typed commands into the records the custom client's packets make (docs/hosted-engine.md §4): a frame
 * of a seat ({@link Frame#hosted}) is a command's kind as its opcode and its fields as its payload, read in the player's
 * own turn as any packet of its connection is. Each command is the fields of one of the custom client's packets, and
 * reads into the record the custom {@link fastrsc.server.protocol.custom.Parser} makes of the packet the custom client
 * writes for those fields, in the same parse state: where the parser's reading turns on the player or the world (logged
 * in, a duel to decline, bank notes, drop amounts, the equipment tab), so does the command's. It makes only ops the
 * custom client sends; a command it cannot read throws {@link MalformedPacket}, as a packet does.
 * A deliberate deviation (design §2, D-hosted-engine).
 *
 * <p>Fields are big-endian, each read as the parser reads the packet's field: signed unless the parser reads it
 * unsigned. A {@code str} is a u16 length and the text's UTF-8 bytes: a name or a line as the client writes it, ended by
 * the parser at a newline, which it may not hold.
 */
public final class HostedDecoder implements Decoder {

    public static final HostedDecoder INSTANCE = new HostedDecoder();

    /** The client's keepalive. */
    public static final int HEARTBEAT = 1;
    /** A walk to a point: the first step (u16 x, u16 y), a u8 count, then each later step's offset from it (i8 dx, i8 dy). */
    public static final int WALK = 2;
    /** The logout request. */
    public static final int LOGOUT = 3;
    /** A take of the ground item of an id on a tile: u16 x, u16 y, u16 item. */
    public static final int TAKE = 4;
    /** A walk toward a thing to act on, as {@link #WALK}. */
    public static final int WALK_TO_ENTITY = 5;
    /** The logout confirmed. */
    public static final int CONFIRM_LOGOUT = 6;
    /** A menu's option: u8. */
    public static final int ANSWER = 7;
    /** The combat style: u8. */
    public static final int COMBAT_STYLE = 8;
    /** The sleep screen's word: str. */
    public static final int SLEEP_WORD = 9;
    /** An NPC's talk, first and second command and attack: u16 the NPC's server index. */
    public static final int NPC_TALK = 10;
    public static final int NPC_COMMAND = 11;
    public static final int NPC_COMMAND2 = 12;
    public static final int NPC_ATTACK = 13;
    /** An item used on an NPC: u16 the NPC, u16 the inventory slot. */
    public static final int NPC_USE_ITEM = 14;
    /** A spell cast on an NPC: u16 spell, u16 the NPC. */
    public static final int NPC_CAST = 15;
    /** A scenery's first and second command: u16 x, u16 y. */
    public static final int OBJECT_COMMAND = 16;
    public static final int OBJECT_COMMAND2 = 17;
    /** An item used on a scenery: u16 x, u16 y, u16 slot. */
    public static final int OBJECT_USE_ITEM = 18;
    /** A spell cast on a scenery: u16 spell, u16 x, u16 y. */
    public static final int OBJECT_CAST = 19;
    /** A boundary's first and second command: u16 x, u16 y, u8 direction. */
    public static final int BOUNDARY_COMMAND = 20;
    public static final int BOUNDARY_COMMAND2 = 21;
    /**
     * An item used on a boundary: u16 x, u16 y, u8 direction, u16 slot, u16 the worn item's id: the slot -1 for a worn
     * item, whose id the client sends after it.
     */
    public static final int BOUNDARY_USE_ITEM = 22;
    /** An item used on a ground item: u16 x, u16 y, u16 slot, u16 the ground item's id. */
    public static final int GROUND_USE_ITEM = 23;
    /** A spell cast on a ground item: u16 spell, u16 x, u16 y, u16 the item's id. */
    public static final int GROUND_CAST = 24;
    /** A spell cast on a tile: u16 spell, u16 x, u16 y. */
    public static final int LAND_CAST = 25;
    /** A spell cast on oneself: u16 spell. */
    public static final int SELF_CAST = 26;
    /** A spell cast on an inventory item: u16 spell, u16 slot. */
    public static final int ITEM_CAST = 27;
    /** An item used on another: u16 the slot clicked, u16 the slot in use. */
    public static final int ITEM_USE_ITEM = 28;
    /** An item's command: u16 slot (-1 for a worn one), u32 amount, u16 the worn item's id, u8 the command's index. */
    public static final int ITEM_COMMAND = 29;
    /** An item dropped: u16 slot (-1 for a worn one), u32 amount, u16 the worn item's id. */
    public static final int ITEM_DROP = 30;
    /** An inventory item worn, and taken off: u16 slot. */
    public static final int EQUIP = 31;
    public static final int UNEQUIP = 32;
    /** A worn item taken off from the equipment tab: u8 its slot there. */
    public static final int REMOVE_WORN = 33;
    /** A prayer on, and off: u8. */
    public static final int PRAYER_ON = 34;
    public static final int PRAYER_OFF = 35;
    public static final int BANK_CLOSE = 36;
    /** u16 item, u32 amount, u8 noted (1 for notes). */
    public static final int BANK_WITHDRAW = 37;
    /** u16 item, u32 amount. */
    public static final int BANK_DEPOSIT = 38;
    public static final int BANK_DEPOSIT_INVENTORY = 39;
    public static final int BANK_DEPOSIT_WORN = 40;
    /** The bank's item at an index worn: u16 index. */
    public static final int BANK_WEAR = 41;
    /** A worn item into the bank: u8 its equipment slot. */
    public static final int BANK_DEPOSIT_WORN_ITEM = 42;
    /** A bank preset saved, and loaded: u16 preset. */
    public static final int BANK_SAVE_PRESET = 43;
    public static final int BANK_LOAD_PRESET = 44;
    /** The custom bank's certificate and note modes: u8 value. */
    public static final int BANK_CERT_MODE = 45;
    public static final int BANK_NOTE_MODE = 46;
    /** An item moved in the bank or the inventory: u8 the interface option (2 to 5), u32 from, u32 to. */
    public static final int ITEM_MOVE = 47;
    /** A batched action cancelled. */
    public static final int CANCEL_BATCH = 48;
    /** The bank PIN screen: u8 value (0 a PIN, 1 cancel), str the PIN. */
    public static final int BANK_PIN = 49;
    /**
     * The auction house: u8 action (0 buy: the auction, the amount; 1 create: the item, the amount, the price; 2 cancel:
     * the auction; 3 refresh; 4 close), then u32 a, u32 b, u32 c, as many of them as the action reads.
     */
    public static final int AUCTION = 50;
    public static final int SHOP_CLOSE = 51;
    /** u16 item, u16 the stock the client holds, u16 amount. */
    public static final int SHOP_BUY = 52;
    public static final int SHOP_SELL = 53;
    /** A player's attack and follow: u16 the player's server index. */
    public static final int PLAYER_ATTACK = 54;
    public static final int PLAYER_FOLLOW = 55;
    /** An item used on a player: u16 the player, u16 slot. */
    public static final int PLAYER_USE_ITEM = 56;
    /** A spell cast on a player: u16 spell, u16 the player. */
    public static final int PLAYER_CAST = 57;
    /** A trade asked of a player: u16 the player. */
    public static final int TRADE_REQUEST = 58;
    /** The trade's first screen accepted, its second confirmed, and the trade declined. */
    public static final int TRADE_ACCEPT = 59;
    public static final int TRADE_CONFIRM = 60;
    public static final int TRADE_DECLINE = 61;
    /** The whole offer: u8 count, then each item u16 id, u32 amount, u8 noted. */
    public static final int TRADE_OFFER = 62;
    /** A duel asked of a player: u16 the player. */
    public static final int DUEL_REQUEST = 63;
    /** The duel's rules: u8 no retreat, u8 no magic, u8 no prayer, u8 no weapons. */
    public static final int DUEL_RULES = 64;
    /** The whole stake, as {@link #TRADE_OFFER}. */
    public static final int DUEL_OFFER = 65;
    public static final int DUEL_ACCEPT = 66;
    public static final int DUEL_CONFIRM = 67;
    public static final int DUEL_DECLINE = 68;
    /** A public chat line: str. */
    public static final int CHAT = 69;
    /** A command line, without its {@code ::}: str. */
    public static final int COMMAND = 70;
    /** A private message: str the player's name, str the line. */
    public static final int PRIVATE_MESSAGE = 71;
    /** The friend and ignore lists: str the player's name. */
    public static final int FRIEND_ADD = 72;
    public static final int FRIEND_REMOVE = 73;
    public static final int IGNORE_ADD = 74;
    public static final int IGNORE_REMOVE = 75;
    public static final int IGNORE_ADD_DELAYED = 76;
    /** The privacy settings: u8 chat, u8 private messages, u8 trades, u8 duels. */
    public static final int PRIVACY = 77;
    /** A game setting: u8 index, u8 value. */
    public static final int GAME_SETTING = 78;
    /** The character's design: ten u8, as the client sends them. */
    public static final int APPEARANCE = 79;
    public static final int SKIP_TUTORIAL = 80;
    public static final int LEAVE_BLACK_HOLE = 81;

    /** The command kinds there are: 1 to this. */
    public static final int LAST = LEAVE_BLACK_HOLE;

    /** The interface options' ids the commands send ({@code InterfaceOptions}). */
    private static final int SWAP_CERT = 0;
    private static final int SWAP_NOTE = 1;
    private static final int BANK_SWAP = 2;
    private static final int INVENTORY_SWAP = 5;
    private static final int CANCEL_BATCHED = 6;
    private static final int PIN = 8;
    private static final int AUCTIONS = 10;

    /** The sleep word's first byte as the client sends it, its {@code sleepWordDelay} set (mudclient.java:662, :12494). */
    private static final int SLEEP_WORD_DELAY = 1;

    private HostedDecoder() {}

    @Override
    public Inbound decode(Frame f, ParseContext c) {
        PacketReader in = new PacketReader(f.payload());
        Inbound out = switch (f.opcode()) {
            case HEARTBEAT -> none(Op.HEARTBEAT);
            case WALK -> walk(Op.WALK_TO_POINT, in);
            case LOGOUT -> none(Op.LOGOUT);
            case TAKE -> new Inbound.TargetPosition(Op.GROUND_ITEM_TAKE, point(in), in.readShort());
            case WALK_TO_ENTITY -> walk(Op.WALK_TO_ENTITY, in);
            case CONFIRM_LOGOUT -> none(Op.CONFIRM_LOGOUT);
            case ANSWER -> new Inbound.MenuOption(Op.QUESTION_DIALOG_ANSWER, in.readByte());
            case COMBAT_STYLE -> new Inbound.CombatStyle(Op.COMBAT_STYLE_CHANGED, in.readByte());
            case SLEEP_WORD -> sleepWord(in);
            case NPC_TALK -> mob(Op.NPC_TALK_TO, in);
            case NPC_COMMAND -> mob(Op.NPC_COMMAND, in);
            case NPC_COMMAND2 -> mob(Op.NPC_COMMAND2, in);
            case NPC_ATTACK -> mob(Op.NPC_ATTACK, in);
            case NPC_USE_ITEM -> new Inbound.ItemOnMob(Op.NPC_USE_ITEM, in.readShort(), in.readShort());
            case NPC_CAST -> new Inbound.Spell(Op.CAST_ON_NPC, in.readShort(), in.readShort(), null, 0);
            case OBJECT_COMMAND -> new Inbound.TargetObject(Op.OBJECT_COMMAND, point(in), 0);
            case OBJECT_COMMAND2 -> new Inbound.TargetObject(Op.OBJECT_COMMAND2, point(in), 0);
            case OBJECT_USE_ITEM -> new Inbound.ItemOnObject(Op.USE_ITEM_ON_SCENERY, point(in), 0, in.readShort(), 0);
            case OBJECT_CAST -> spellAt(Op.CAST_ON_SCENERY, in);
            case BOUNDARY_COMMAND -> new Inbound.TargetObject(Op.INTERACT_WITH_BOUNDARY, point(in), in.readByte());
            case BOUNDARY_COMMAND2 -> new Inbound.TargetObject(Op.INTERACT_WITH_BOUNDARY2, point(in), in.readByte());
            case BOUNDARY_USE_ITEM -> {
                Point at = point(in);
                int direction = in.readByte();
                int slot = in.readShort();
                int worn = in.readShort();
                // The worn item's id is read on a world with the equipment tab alone.
                yield new Inbound.ItemOnObject(Op.USE_WITH_BOUNDARY, at, direction, slot, c.wantEquipmentTab() && slot == -1 ? worn : 0);
            }
            case GROUND_USE_ITEM -> {
                Point at = point(in);
                yield new Inbound.ItemOnGroundItem(Op.GROUND_ITEM_USE_ITEM, at, in.readShort(), in.readShort());
            }
            case GROUND_CAST -> {
                int spell = in.readShort();
                Point at = point(in);
                yield new Inbound.Spell(Op.CAST_ON_GROUND_ITEM, spell, in.readShort(), at, 0);
            }
            case LAND_CAST -> spellAt(Op.CAST_ON_LAND, in);
            case SELF_CAST -> new Inbound.Spell(Op.CAST_ON_SELF, in.readShort(), 0, null, 0);
            case ITEM_CAST -> {
                int spell = in.readShort();
                int slot = in.readShort();
                // Opcode 4 is a cast on an item only when logged in; else an op the parser makes nothing of.
                yield c.loggedIn() ? new Inbound.Spell(Op.CAST_ON_INVENTORY_ITEM, spell, slot, null, 0) : null;
            }
            case ITEM_USE_ITEM -> new Inbound.ItemOnItem(Op.ITEM_USE_ITEM, in.readShort(), in.readShort());
            case ITEM_COMMAND -> {
                int slot = in.readShort();
                int amount = in.readInt();
                int worn = in.readShort();
                yield new Inbound.ItemCommand(Op.ITEM_COMMAND, slot, amount, slot == -1 ? worn : 0, in.readByte());
            }
            case ITEM_DROP -> {
                int slot = in.readShort();
                int amount = in.readInt();
                int worn = in.readShort();
                // The client sends the amount on every world. Without drop amounts the parser reads none, and a worn
                // item's id from the amount's high half.
                yield c.wantDropX() ? new Inbound.ItemCommand(Op.ITEM_DROP, slot, amount, slot == -1 ? worn : 0, 0)
                        : new Inbound.ItemCommand(Op.ITEM_DROP, slot, 1, slot == -1 ? (short) (amount >>> 16) : 0, 0);
            }
            case EQUIP -> new Inbound.Equip(Op.ITEM_EQUIP_FROM_INVENTORY, in.readShort());
            case UNEQUIP -> new Inbound.Equip(Op.ITEM_UNEQUIP_FROM_INVENTORY, in.readShort());
            case REMOVE_WORN -> new Inbound.Equip(Op.ITEM_UNEQUIP_FROM_EQUIPMENT, in.readByte());
            case PRAYER_ON -> new Inbound.Prayer(Op.PRAYER_ACTIVATED, in.readByte());
            case PRAYER_OFF -> new Inbound.Prayer(Op.PRAYER_DEACTIVATED, in.readByte());
            case BANK_CLOSE -> bank(Op.BANK_CLOSE);
            case BANK_WITHDRAW -> {
                int id = in.readShort();
                int amount = in.readInt();
                int noted = in.readByte();
                yield new Inbound.Bank(Op.BANK_WITHDRAW, id, amount, c.wantBankNotes() && noted == 1, 0, 0);
            }
            case BANK_DEPOSIT -> {
                int id = in.readShort();
                yield new Inbound.Bank(Op.BANK_DEPOSIT, id, in.readInt(), false, 0, 0);
            }
            case BANK_DEPOSIT_INVENTORY -> bank(Op.BANK_DEPOSIT_ALL_FROM_INVENTORY);
            case BANK_DEPOSIT_WORN -> bank(Op.BANK_DEPOSIT_ALL_FROM_EQUIPMENT);
            case BANK_WEAR -> new Inbound.Equip(Op.ITEM_EQUIP_FROM_BANK, in.readShort());
            case BANK_DEPOSIT_WORN_ITEM -> new Inbound.Equip(Op.ITEM_REMOVE_TO_BANK, in.readByte());
            case BANK_SAVE_PRESET -> new Inbound.Bank(Op.BANK_SAVE_PRESET, 0, 0, false, 0, in.readShort());
            case BANK_LOAD_PRESET -> new Inbound.Bank(Op.BANK_LOAD_PRESET, 0, 0, false, 0, in.readShort());
            case BANK_CERT_MODE -> options(SWAP_CERT, in.readByte(), 0, 0, null, 0, 0, 0);
            case BANK_NOTE_MODE -> options(SWAP_NOTE, in.readByte(), 0, 0, null, 0, 0, 0);
            case ITEM_MOVE -> {
                int option = in.readByte();
                if (option < BANK_SWAP || option > INVENTORY_SWAP) {
                    throw new MalformedPacket("hosted item move of interface option " + option);
                }
                int from = in.readInt();
                yield options(option, 0, from, in.readInt(), null, 0, 0, 0);
            }
            case CANCEL_BATCH -> options(CANCEL_BATCHED, 0, 0, 0, null, 0, 0, 0);
            case BANK_PIN -> {
                int value = in.readByte();
                String pin = line(in);
                yield options(PIN, value, 0, 0, value == 0 ? pin : null, 0, 0, 0);
            }
            case AUCTION -> auction(in);
            case SHOP_CLOSE -> new Inbound.Shop(Op.SHOP_CLOSE, 0, 0, 0, 0);
            case SHOP_BUY -> shop(Op.SHOP_BUY, in);
            case SHOP_SELL -> shop(Op.SHOP_SELL, in);
            case PLAYER_ATTACK -> mob(Op.PLAYER_ATTACK, in);
            case PLAYER_FOLLOW -> mob(Op.PLAYER_FOLLOW, in);
            case PLAYER_USE_ITEM -> new Inbound.ItemOnMob(Op.PLAYER_USE_ITEM, in.readShort(), in.readShort());
            case PLAYER_CAST -> new Inbound.Spell(Op.PLAYER_CAST_PVP, in.readShort(), in.readShort(), null, 0);
            case TRADE_REQUEST -> new Inbound.PlayerTrade(Op.PLAYER_INIT_TRADE_REQUEST, in.readShort(), 0, null, null, null, 0);
            case TRADE_ACCEPT -> trade(Op.PLAYER_ACCEPTED_INIT_TRADE_REQUEST);
            case TRADE_CONFIRM -> trade(Op.PLAYER_ACCEPTED_TRADE);
            case TRADE_DECLINE -> trade(Op.PLAYER_DECLINED_TRADE);
            case TRADE_OFFER -> {
                Offer o = offer(in);
                yield new Inbound.PlayerTrade(Op.PLAYER_ADDED_ITEMS_TO_TRADE_OFFER, 0, o.ids.length, o.ids, o.amounts, o.noted, 0);
            }
            case DUEL_REQUEST -> new Inbound.PlayerDuel(Op.PLAYER_DUEL, in.readShort(), 0, null, null, null, 0, 0, 0, 0);
            case DUEL_RULES -> {
                int retreat = in.readByte();
                int magic = in.readByte();
                int prayer = in.readByte();
                int weapons = in.readByte();
                // Opcode 8 is the duel's rules only when logged in; else an op the parser makes nothing of.
                yield c.loggedIn() ? new Inbound.PlayerDuel(Op.DUEL_FIRST_SETTINGS_CHANGED, 0, 0, null, null, null, retreat, magic, prayer,
                        weapons) : null;
            }
            case DUEL_OFFER -> {
                Offer o = offer(in);
                yield new Inbound.PlayerDuel(Op.DUEL_OFFER_ITEM, 0, o.ids.length, o.ids, o.amounts, o.noted, 0, 0, 0, 0);
            }
            case DUEL_ACCEPT -> duel(Op.DUEL_FIRST_ACCEPTED);
            case DUEL_CONFIRM -> duel(Op.DUEL_SECOND_ACCEPTED);
            // Opcode 197 is a duel's decline only while one can be declined; else the recovery change's request.
            case DUEL_DECLINE -> c.duelDeclinable() ? duel(Op.DUEL_DECLINED)
                    : new Inbound.SecuritySettings(Op.CHANGE_RECOVERY_REQUEST, null, null, null, null);
            case CHAT -> new Inbound.Chat(Op.CHAT_MESSAGE, enciphered(in));
            case COMMAND -> new Inbound.Command(Op.COMMAND, line(in));
            case PRIVATE_MESSAGE -> {
                String name = line(in);
                yield new Inbound.Friend(Op.SOCIAL_SEND_PRIVATE_MESSAGE, name, enciphered(in));
            }
            case FRIEND_ADD -> new Inbound.Friend(Op.SOCIAL_ADD_FRIEND, line(in), null);
            case FRIEND_REMOVE -> new Inbound.Friend(Op.SOCIAL_REMOVE_FRIEND, nullLine(in, ""), null);
            case IGNORE_ADD -> new Inbound.Friend(Op.SOCIAL_ADD_IGNORE, line(in), null);
            case IGNORE_REMOVE -> new Inbound.Friend(Op.SOCIAL_REMOVE_IGNORE, nullLine(in, ""), null);
            case IGNORE_ADD_DELAYED -> new Inbound.Friend(Op.SOCIAL_ADD_DELAYED_IGNORE, line(in), null);
            case PRIVACY -> {
                int chat = in.readByte();
                int pm = in.readByte();
                int trade = in.readByte();
                yield new Inbound.PrivacySettings(Op.PRIVACY_SETTINGS_CHANGED, 0, chat, pm, trade, in.readByte());
            }
            case GAME_SETTING -> {
                int index = in.readByte();
                int value = in.readByte();
                yield new Inbound.GameSetting(Op.GAME_SETTINGS_CHANGED, index, value, index == 0 ? value : 0, 0, index == 2 ? value : 0,
                        index == 3 ? value : 0);
            }
            case APPEARANCE -> {
                int[] b = new int[10];
                for (int i = 0; i < b.length; i++) {
                    b[i] = in.readByte();
                }
                yield new Inbound.PlayerAppearance(Op.PLAYER_APPEARANCE_CHANGE, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], -1, 0, b[8],
                        b[9]);
            }
            case SKIP_TUTORIAL -> none(Op.SKIP_TUTORIAL);
            case LEAVE_BLACK_HOLE -> none(Op.ON_BLACK_HOLE);
            default -> throw new MalformedPacket("hosted command " + f.opcode() + " is not one");
        };
        if (in.readable() != 0) {
            throw new MalformedPacket("hosted command " + f.opcode() + " has " + in.readable() + " B past its fields");
        }
        return out;
    }

    private static Inbound none(Op op) {
        return new Inbound.NoPayload(op);
    }

    private static Inbound bank(Op op) {
        return new Inbound.Bank(op, 0, 0, false, 0, 0);
    }

    private static Inbound trade(Op op) {
        return new Inbound.PlayerTrade(op, 0, 0, null, null, null, 0);
    }

    private static Inbound duel(Op op) {
        return new Inbound.PlayerDuel(op, 0, 0, null, null, null, 0, 0, 0, 0);
    }

    private static Inbound mob(Op op, PacketReader in) {
        return new Inbound.TargetMob(op, in.readShort());
    }

    private static Point point(PacketReader in) {
        int x = in.readShort();
        return new Point(x, in.readShort());
    }

    private static Inbound spellAt(Op op, PacketReader in) {
        int spell = in.readShort();
        return new Inbound.Spell(op, spell, 0, point(in), 0);
    }

    private static Inbound shop(Op op, PacketReader in) {
        int id = in.readShort();
        int stock = in.readUnsignedShort();
        return new Inbound.Shop(op, id, stock, 0, in.readUnsignedShort());
    }

    private static Inbound options(int index, int value, int slot, int to, String pin, int id, int amount, int price) {
        return new Inbound.Options(Op.INTERFACE_OPTIONS, index, value, 0, 0, slot, to, pin, id, amount, price, null, null, null);
    }

    /** The auction house's actions as the parser reads each: buy, create, cancel, refresh and close; not a moderator's delete. */
    private static Inbound auction(PacketReader in) {
        int action = in.readByte();
        int a = in.readInt();
        int b = in.readInt();
        int c = in.readInt();
        return switch (action) {
            case 0 -> options(AUCTIONS, action, 0, 0, null, a, b, 0);
            case 1 -> options(AUCTIONS, action, 0, 0, null, a, b, c);
            case 2 -> options(AUCTIONS, action, 0, 0, null, a, 0, 0);
            case 3, 4 -> options(AUCTIONS, action, 0, 0, null, 0, 0, 0);
            default -> throw new MalformedPacket("hosted auction action " + action);
        };
    }

    private record Offer(int[] ids, int[] amounts, boolean[] noted) {}

    /** An offer or a stake: its count a byte the parser reads signed, so at most 127. */
    private static Offer offer(PacketReader in) {
        int n = in.readUnsignedByte();
        if (n > Byte.MAX_VALUE) {
            throw new MalformedPacket("negative offer count " + (byte) n);
        }
        Offer o = new Offer(new int[n], new int[n], new boolean[n]);
        for (int i = 0; i < n; i++) {
            o.ids[i] = in.readShort();
            o.amounts[i] = in.readInt();
            o.noted[i] = in.readByte() == 1;
        }
        return o;
    }

    private static Inbound walk(Op op, PacketReader in) {
        Point first = point(in);
        int n = in.readUnsignedByte();
        List<Point> steps = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            int dx = in.readByte();
            steps.add(new Point(dx, in.readByte()));
        }
        return new Inbound.Walk(op, first, steps);
    }

    /** A str's bytes, which must be its text's UTF-8. */
    private static byte[] utf8(PacketReader in) {
        byte[] b = in.readBytes(in.readUnsignedShort());
        if (!Arrays.equals(b, new String(b, StandardCharsets.UTF_8).getBytes(StandardCharsets.UTF_8))) {
            throw new MalformedPacket("a hosted string not UTF-8");
        }
        return b;
    }

    private static MalformedPacket ended() {
        return new MalformedPacket("a hosted string the parser would end early");
    }

    /** {@code putString} read by {@code readString}: the text's bytes and a newline, each byte as a char. */
    private static String line(PacketReader in) {
        byte[] b = utf8(in);
        StringBuilder s = new StringBuilder(b.length);
        for (byte x : b) {
            if (x == 10) {
                throw ended();
            }
            s.append((char) x);
        }
        return s.toString();
    }

    /**
     * {@code putNullThenString} read by {@code readString}: a zero, each char as the client's byte, a zero, after
     * {@code before}'s bytes; each byte as a char. The client refuses a text holding a zero.
     */
    private static String nullLine(PacketReader in, String before) {
        String text = new String(utf8(in), StandardCharsets.UTF_8);
        StringBuilder s = new StringBuilder(before.length() + text.length() + 2);
        s.append(before).append('\0');
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            int b = ChatCipher.clientByte(ch);
            if (ch == 0 || b == 10) {
                throw ended();
            }
            s.append((char) (byte) b);
        }
        return s.append('\0').toString();
    }

    /** {@code putEncryptedString} read by {@code getEncryptedString}. */
    private static String enciphered(PacketReader in) {
        String text = new String(utf8(in), StandardCharsets.UTF_8);
        byte[] b;
        try {
            b = ChatCipher.encode(text);
        } catch (RuntimeException e) {
            throw new MalformedPacket("a hosted line the client cannot encipher: " + text.length() + " chars");
        }
        return ChatCipher.decode(b);
    }

    /** The sleep word: the client's delay byte, then the word as {@code putNullThenString} writes it. */
    private static Inbound sleepWord(PacketReader in) {
        // The parser's own placeholder delay (PayloadCustomParser.java:1034).
        return new Inbound.Sleep(Op.SLEEPWORD_ENTERED, 100, nullLine(in, String.valueOf((char) SLEEP_WORD_DELAY)));
    }
}
