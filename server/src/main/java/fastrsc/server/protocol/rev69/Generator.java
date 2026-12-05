package fastrsc.server.protocol.rev69;

import fastrsc.server.login.Logins;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.nio.charset.StandardCharsets;
import java.util.function.IntPredicate;

/**
 * {@code Payload69Generator.generate} (generators/impl/Payload69Generator.java:77-390) under 69's map. An {@code OpcodeOut}
 * the map lacks is not sent at all (:67-75, ActionSender.java:93-111).
 *
 * <ul>
 *   <li>Every inventory is sent after SEND_INVENTORY_SIZE of 35 (ActionSender.java:970-974). The inventory itself is the
 *       player's items, each id in 10 bits, whether it is worn in a bit after a wieldable one and its amount in 16 bits
 *       after a stackable one, by the world's item definitions, bits written with no bit access begun: the loop upstream
 *       has commented out (:239-251). Upstream sends the first 35 item ids whatever the player holds, a 0 bit after a
 *       wieldable one and 100 after a stackable one (:229-238), a deliberate deviation (design §2, U48).
 *   <li>The stats are sixteen skills' levels and maxima, no experience, then the quest points; the game settings the PK
 *       mode, the camera, the PK changes left and the mouse; the privacy settings the hidden status first and a 0 for the
 *       duel; a trade's amounts are shorts; a friend's status 2 on this world, 1 on another, else 0 (:392-409).
 *   <li>The logout confirmation is the server message "@sys@k" (ActionSender.java:1130-1152).
 *   <li>A private message is the name's hash and the text; the global chat "Global" with the sender coloured in the text
 *       (ActionSender.java:1311-1313).
 * </ul>
 */
public final class Generator implements fastrsc.server.protocol.Generator {

    /** {@code MessageType.QUEST}'s id. */
    private static final int QUEST = 3;
    /** The inventory spaces a 69 client is told it has: Yoptin's 35 (ActionSender.java:971-973). */
    private static final int INVENTORY_SIZE = 35;
    private static final int SEND_INVENTORY_SIZE = 223;

    private final IntPredicate wieldable;
    private final IntPredicate stackable;

    /**
     * @param wieldable whether item {@code id}'s definition is wieldable
     * @param stackable whether it is stackable
     */
    public Generator(IntPredicate wieldable, IntPredicate stackable) {
        this.wieldable = java.util.Objects.requireNonNull(wieldable, "a 69 inventory is made of the item definitions");
        this.stackable = java.util.Objects.requireNonNull(stackable, "a 69 inventory is made of the item definitions");
    }

    /** What every 69 generator's messages are kept under: only the inventory reads a generator's definitions. */
    private static final Generator MESSAGES = new Generator(id -> false, id -> false);

    @Override
    public fastrsc.server.protocol.Generator messageWriter() {
        return MESSAGES;
    }

    /** A generator for one of a world's 69 clients, its inventory from the world's item definitions. */
    public static Generator of(fastrsc.server.model.GameWorld world) {
        return new Generator(id -> world.image.definitions().item(id).isWearable(), id -> world.image.definitions().item(id).isStackable());
    }

    private byte[] inventory(java.util.List<Outbound.Shown> items) {
        Bits b = new Bits();
        for (Outbound.Shown item : items) {
            b.write(item.id(), 10);
            if (wieldable.test(item.id())) {
                b.write(item.wielded() ? 1 : 0, 1);
            }
            if (stackable.test(item.id())) {
                b.write(item.amount(), 16);
            }
        }
        return b.bytes();
    }

    /**
     * The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611), after a bundle
     * holding a wire 79, which 69's map never sends.
     */
    @Override
    public int opcode(Outbound p) {
        if (p instanceof Outbound.TickEnd) {
            return 248;
        }
        if (p instanceof Outbound.LogoutConfirm) {
            return Revision.wireOf(131);
        }
        if (p instanceof Outbound.Yoptin) {
            return Revision.Out.SEND_YOPTIN.wire;
        }
        return Revision.wireOf(p.opcode());
    }

    @Override
    public void send(Outbound p, Outbox o) {
        if (p instanceof Outbound.Inventory) {
            o.begin(SEND_INVENTORY_SIZE);
            o.writeByte(INVENTORY_SIZE);
            o.end();
        }
        fastrsc.server.protocol.Generator.super.send(p, o);
    }

    @Override
    public boolean write(Outbound p, Outbox o) {
        if (p instanceof Outbound.Inventory i) {
            o.write(inventory(i.items()));
            return true;
        }
        return writeShared(p, o);
    }

    /**
     * {@link #write} of every packet but the inventory, the one that reads item definitions: what 38's generator shares,
     * writing its own inventory.
     */
    public static boolean writeShared(Outbound p, Outbox o) {
        switch (p) {
            case Outbound.Built b -> o.write(b.payload());
            case Outbound.TickEnd x -> {}
            case Outbound.Yoptin x -> {}
            case Outbound.LogoutConfirm x -> text(o, "@sys@k");
            case Outbound.TradeClose x -> {}
            case Outbound.InventoryAfterWithdraw x -> {
                return false;
            }
            case Outbound.Inventory i -> throw new IllegalArgumentException("a 69 inventory reads the item definitions: write, not"
                    + " writeShared");
            case Outbound.WorldInfo w -> o.writeShort(w.serverIndex()).writeShort(w.planeWidth()).writeShort(w.planeHeight())
                    .writeShort(w.planeFloor()).writeShort(w.distanceBetweenFloors());
            // Whether each blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            case Outbound.PrivacySettings s -> o.writeByte(s.hideStatus() != 0 ? 1 : 0).writeByte(s.blockChat() != 0 ? 1 : 0)
                    .writeByte(s.blockPrivate() != 0 ? 1 : 0).writeByte(s.blockTrade() != 0 ? 1 : 0).writeByte(0);
            case Outbound.GameSettings g -> o.writeByte(g.pkMode()).writeByte(g.camera()).writeByte(g.pkChanges()).writeByte(g.mouse());
            case Outbound.IgnoreList l -> {
                o.writeByte(l.names().size());
                for (String name : l.names()) {
                    o.writeLong(Logins.usernameToHash(name));
                }
            }
            case Outbound.ServerMessage m -> message(o, m.type(), m.message());
            case Outbound.ServerMessageFrom m -> message(o, m.type(), m.message());
            case Outbound.ServerMessageColoured m -> message(o, m.type(), m.message());
            // An INVENTORY message, before the TRADE type (PlayerTradeHandler.java:175-176).
            case Outbound.TradeRequest t -> text(o, t.sender() + ": wishes to trade with you");
            case Outbound.TradeWindow t -> o.writeShort(t.serverIndex());
            case Outbound.TradeAccept a -> o.writeByte(a.accepted() ? 1 : 0);
            case Outbound.TradeItems t -> {
                o.writeByte(t.theirs().size());
                for (Outbound.Offered i : t.theirs()) {
                    o.writeShort(i.id()).writeShort(i.amount() & 0xFFFF);
                }
            }
            case Outbound.FriendUpdate f -> o.writeLong(Logins.usernameToHash(f.name())).writeByte(status(f.onlineStatus()));
            case Outbound.FriendList l -> {
                o.writeByte(l.friends().size());
                for (Outbound.FriendUpdate f : l.friends()) {
                    o.writeLong(Logins.usernameToHash(f.name())).writeByte(status(f.onlineStatus()));
                }
            }
            case Outbound.EquipmentStats e -> o.writeByte(e.armour()).writeByte(e.aim()).writeByte(e.power()).writeByte(e.magic())
                    .writeByte(e.prayer());
            // The struct's fields, where every other family writes the prayer and the magic through its getters
            // (Payload69Generator.java:121-122, :139-140): a magic of 0 is 0 here, 1 there.
            case Outbound.Stats s -> {
                for (int i = 0; i < 16; i++) {
                    o.writeByte(s.current()[i]);
                }
                for (int i = 0; i < 16; i++) {
                    o.writeByte(s.max()[i]);
                }
                o.writeByte(s.questPoints());
            }
            case Outbound.PrivateMessage m -> {
                o.writeLong(Logins.usernameToHash(m.name()));
                text(o, m.message());
            }
            case Outbound.GlobalPrivateMessage m -> {
                o.writeLong(Logins.usernameToHash("Global"));
                text(o, "@ora@[@gre@" + m.sender() + "@ora@]:@cya@ " + m.message());
            }
            case Outbound.ShopOpen s -> {
                o.writeByte(s.ids().length).writeByte(s.general() ? 1 : 0).writeByte(s.sellModifier()).writeByte(s.buyModifier());
                for (int i = 0; i < s.ids().length; i++) {
                    o.writeShort(s.ids()[i]).writeShort(s.amounts()[i])
                            .writeByte(Math.max(-127, Math.min(s.baseAmounts()[i] - s.amounts()[i], 127)));
                }
            }
            case Outbound.Menu m -> {
                int n = Math.min(m.options().size(), 5);
                o.writeByte(n);
                for (int i = 0; i < n; i++) {
                    String option = m.options().get(i);
                    o.writeByte(option.length());
                    text(o, option);
                }
            }
            default -> throw new fastrsc.server.Unreachable(p.getClass().getSimpleName() + " for a 69 client: every payload"
                    + " the family has an opcode for is written above, and send drops the rest before write");
        }
        return true;
    }

    /** {@code onlineStatusConverter} (Payload69Generator.java:392-409). */
    private static int status(int modern) {
        return switch ((modern & 6) >> 1) {
            case 3 -> 2;
            case 2 -> 1;
            default -> 0;
        };
    }

    /** SEND_SERVER_MESSAGE (Payload69Generator.java:276-279): the text alone, "@que@" before a quest line (ActionSender.java:1255-1259). */
    private static void message(Outbox o, int type, String message) {
        text(o, type == QUEST ? "@que@" + message : message);
    }

    /** {@code PacketBuilder.writeNonTerminatedString}: the bytes, no end (PacketBuilder.java:315-317). */
    private static void text(Outbox o, String s) {
        o.write(s.getBytes(StandardCharsets.UTF_8));
    }

    /** {@code PacketBuilder.writeBits} from bit 0 of an empty payload, which ends at the last byte a bit reached (PacketBuilder.java:208-241). */
    private static final class Bits {
        private byte[] b = new byte[16];
        private int bit;

        void write(int value, int n) {
            for (int i = n - 1; i >= 0; i--) {
                int at = bit >> 3;
                if (at >= b.length) {
                    b = java.util.Arrays.copyOf(b, b.length * 2);
                }
                if ((value >> i & 1) != 0) {
                    b[at] |= (byte) (0x80 >> (bit & 7));
                }
                bit++;
            }
        }

        byte[] bytes() {
            return java.util.Arrays.copyOf(b, (bit + 7) / 8);
        }
    }
}
