package fastrsc.server.protocol.rev203;

import fastrsc.server.login.Logins;
import fastrsc.server.player.Xp;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * {@code Payload203Generator.generate} (generators/impl/Payload203Generator.java:118-668) under a family's map, as the 196
 * to 202 generators hand it their packets, with {@code Payload202Generator}'s friend packets for 196 to 202
 * (Payload202Generator.java:113-137). An {@code OpcodeOut} the family does not map is not sent at all (:109-116,
 * ActionSender.java:93-111).
 *
 * <p>As for 235, a record carries what the custom generator writes; what {@code ActionSender} puts in a struct for an
 * authentic client is the caller's to build. What it builds differently for a client of 204 or below is this generator's:
 * "@que@" before a quest message (ActionSender.java:1255-1259), the trade request's text (PlayerTradeHandler.java:175-176),
 * the friend list in one packet and its same-world number (ActionSender.java:510-557, :604), and the global chat's name
 * (ActionSender.java:1315-1316).
 */
public final class Generator implements fastrsc.server.protocol.Generator {

    private static final Generator[] BY_REVISION = new Generator[Revision.values().length];

    static {
        for (Revision r : Revision.values()) {
            BY_REVISION[r.ordinal()] = new Generator(r);
        }
    }

    /** {@code ItemId.maxAuthentic}. */
    private static final int MAX_AUTHENTIC_ITEM = 1289;
    /** {@code Player.MAX_FATIGUE} over 750 (Payload203Generator.java:268-270). */
    private static final int FATIGUE_UNIT = 150000 / 750;
    /** {@code MessageType.QUEST}'s id. */
    private static final int QUEST = 3;
    /** 196 to 202's this world (ActionSender.java:604). */
    private static final int SAME_WORLD = 99;
    /** The world a friend is said to be on whose world the client cannot show as its number: 196 to 202's, 203's. */
    private static final int UNNUMBERED = 255;
    private static final int UNNUMBERED_203 = 219;
    /** The highest world 203 shows as its number, sent plus 9 below 200. */
    private static final int LAST_NUMBERED_203 = 190;

    private final Revision revision;
    /**
     * The world a friend on this world is said to be on: 255 for 203, 99 for the others, in the bulk list and in an update
     * alike for these versions (ActionSender.java:512, :604).
     */
    private final int sameWorld;

    private Generator(Revision revision) {
        this.revision = revision;
        this.sameWorld = revision == Revision.R203 ? 255 : SAME_WORLD;
    }

    public static Generator of(Revision r) {
        return BY_REVISION[r.ordinal()];
    }

    /** The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611). */
    @Override
    public int opcode(Outbound p) {
        if (p instanceof Outbound.TickEnd) {
            return 248;
        }
        return revision.wireOf(p instanceof Outbound.ExperienceChange ? 33 : p.opcode());
    }

    @Override
    public boolean write(Outbound p, Outbox o) {
        switch (p) {
            case Outbound.Built b -> o.write(b.payload());
            case Outbound.TickEnd x -> {}
            case Outbound.LogoutConfirm x -> {}
            case Outbound.StopSleep x -> {}
            case Outbound.CantLogout x -> {}
            case Outbound.TradeClose x -> {}
            case Outbound.DuelClose x -> {}
            case Outbound.Quests q -> quests(o, q.ids(), q.stages());
            case Outbound.QuestUpdate q -> {
                // The whole list once the quest is complete, and nothing before (ActionSender.java:1183-1198).
                if (q.list() == null) {
                    return false;
                }
                quests(o, q.list().ids(), q.list().stages());
            }
            case Outbound.InventoryAfterWithdraw x -> {
                return false;
            }
            case Outbound.ExperienceChange e -> o.writeByte(e.skill()).writeInt(Xp.authenticWire(e.xp()));
            case Outbound.WorldInfo w -> o.writeShort(w.serverIndex()).writeShort(w.planeWidth()).writeShort(w.planeHeight())
                    .writeShort(w.planeFloor()).writeShort(w.distanceBetweenFloors());
            case Outbound.TeleBubble t -> o.writeByte(t.grab() ? 1 : 0).writeByte(t.dx()).writeByte(t.dy());
            case Outbound.BankOpen b -> {
                // The counts as bytes capped at 255, every item after them (Payload203Generator.java:471-481).
                int stored = b.items().size();
                o.writeByte(stored > 255 ? 255 : stored & 0xFF);
                o.writeByte(b.maxBankSize() > 255 ? 255 : b.maxBankSize() & 0xFF);
                for (int[] i : b.items()) {
                    o.writeShort(i[0]).writeUnsignedByteInt(i[1]);
                }
            }
            // Whether each blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            case Outbound.PrivacySettings s -> o.writeByte(s.blockChat() != 0 ? 1 : 0).writeByte(s.blockPrivate() != 0 ? 1 : 0)
                    .writeByte(s.blockTrade() != 0 ? 1 : 0).writeByte(s.blockDuel() != 0 ? 1 : 0);
            case Outbound.Inventory i -> {
                o.writeByte(i.items().size());
                for (Outbound.Shown s : i.items()) {
                    o.writeShort((s.wielded() ? 1 << 15 : 0) | s.id());
                    if (s.amount() > 0) {
                        o.writeUnsignedByteInt(s.amount());
                    }
                }
            }
            case Outbound.InventoryUpdateItem u -> {
                o.writeByte(u.slot());
                Outbound.Shown s = u.item();
                if (s.id() == 0 && s.amount() == 0) {
                    o.writeShort(0).writeShort(0).writeInt(0);
                } else {
                    o.writeShort(s.id() + (s.wielded() ? 32768 : 0));
                    if (s.amount() > 0) {
                        o.writeUnsignedByteInt(s.amount());
                    }
                }
            }
            case Outbound.IgnoreList l -> {
                o.writeByte(l.names().size());
                for (String name : l.names()) {
                    o.writeLong(Logins.usernameToHash(name));
                }
            }
            case Outbound.Fatigue f -> o.writeShort(f.serverFatigue() / FATIGUE_UNIT);
            case Outbound.SleepFatigue f -> o.writeShort(f.serverFatigue() / FATIGUE_UNIT);
            case Outbound.InventoryRemoveItem r -> o.writeByte(r.slot());
            case Outbound.ServerMessage m -> message(o, m.type(), m.message());
            case Outbound.ServerMessageFrom m -> message(o, m.type(), m.message());
            case Outbound.ServerMessageColoured m -> message(o, m.type(), m.message());
            // An INVENTORY message, before the TRADE type (PlayerTradeHandler.java:175-176).
            case Outbound.TradeRequest t -> text(o, t.sender() + ": wishes to trade with you");
            case Outbound.Box b -> text(o, b.message().length() > 4975 ? b.message().substring(0, 4975) : b.message());
            case Outbound.TradeWindow t -> o.writeShort(t.serverIndex());
            case Outbound.TradeAccept a -> o.writeByte(a.accepted() ? 1 : 0);
            case Outbound.TradeItems t -> offer(o, t.theirs());
            case Outbound.TradeConfirm t -> {
                // A traded id past the authentic items fails the generator, and the packet is not sent
                // (Payload203Generator.java:315-323, ActionSender.java:97-110).
                for (Outbound.Offered i : t.theirs()) {
                    if (i.id() > MAX_AUTHENTIC_ITEM) {
                        return false;
                    }
                }
                o.writeLong(Logins.usernameToHash(t.with()));
                offer(o, t.theirs());
                offer(o, t.mine());
            }
            case Outbound.DuelWindow d -> o.writeShort(d.serverIndex());
            case Outbound.DuelSettings s -> {
                for (boolean b : s.options()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.DuelAccept a -> o.writeByte(a.accepted() ? 1 : 0);
            case Outbound.DuelOpponentItems d -> offer(o, d.items());
            case Outbound.DuelConfirm d -> {
                o.writeLong(Logins.usernameToHash(d.with()));
                offer(o, d.theirs());
                offer(o, d.mine());
                for (boolean b : d.options()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.FriendUpdate f -> o.writeLong(Logins.usernameToHash(f.name())).writeByte(world(f));
            case Outbound.FriendList l -> {
                o.writeByte(l.friends().size());
                for (Outbound.FriendUpdate f : l.friends()) {
                    o.writeLong(Logins.usernameToHash(f.name())).writeByte(world(f));
                }
            }
            case Outbound.EquipmentStats e -> o.writeByte(e.armour()).writeByte(e.aim()).writeByte(e.power()).writeByte(e.magic())
                    .writeByte(e.prayer());
            case Outbound.Stats s -> stats(o, s);
            case Outbound.Stat s -> o.writeByte(s.skill()).writeByte(s.current()).writeByte(s.max()).writeInt(Xp.authenticWire(s.xp()));
            case Outbound.Experience e -> o.writeByte(e.skill()).writeInt(Xp.authenticWire(e.xp()));
            case Outbound.PrivateMessage m -> o.writeLong(Logins.usernameToHash(m.name())).writeInt(m.sentCount())
                    .write(ChatCompression.compress(m.message()));
            // Global chat as a private message from "Global$" and the sender's name (ActionSender.java:1315-1316).
            case Outbound.GlobalPrivateMessage m -> o.writeLong(Logins.usernameToHash("Global$" + m.sender())).writeInt(m.sentCount())
                    .write(ChatCompression.compress(m.message()));
            case Outbound.WelcomeInfo w -> welcome(o, w);
            case Outbound.ShopOpen s -> {
                // No stock sensitivity; each item's stock off its base, a byte (Payload203Generator.java:490-502).
                o.writeByte(s.ids().length).writeByte(s.general() ? 1 : 0).writeByte(s.sellModifier()).writeByte(s.buyModifier());
                for (int i = 0; i < s.ids().length; i++) {
                    o.writeShort(s.ids()[i]).writeShort(s.amounts()[i])
                            .writeByte(Math.max(-127, Math.min(s.baseAmounts()[i] - s.amounts()[i], 127)));
                }
            }
            case Outbound.PlaySound s -> text(o, s.name());
            case Outbound.PrayersActive a -> {
                for (boolean b : a.active()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.BankUpdate b -> o.writeByte(b.slot()).writeShort(b.id()).writeUnsignedByteInt(b.amount());
            case Outbound.GameSettings g -> o.writeByte(g.camera()).writeByte(g.mouse()).writeByte(g.sound());
            case Outbound.Menu m -> {
                int n = Math.min(m.options().size(), 5);
                o.writeByte(n);
                for (int i = 0; i < n; i++) {
                    String option = m.options().get(i);
                    o.writeByte(option.length());
                    text(o, option);
                }
            }
            // A deliberate deviation (design §2, U46), catalogue P7 as 235's: the ticks left, falling by exactly ten a send.
            // Upstream converts the truncated whole seconds (Payload203Generator.java:160-163), which drift.
            case Outbound.SystemUpdate u -> o.writeShort(u.ticksLeft());
            default -> throw new fastrsc.server.Unreachable(p.getClass().getSimpleName() + " for a " + revision + " client:"
                    + " every payload the family has an opcode for is written above, and send drops the rest before write");
        }
        return true;
    }

    /**
     * The world a friend is shown on (ActionSender.java:532-547, :606-619): none offline, this world's number online here,
     * another world's online there; 203 adds 9 to any but 0 and 255 (Payload203Generator.java:409-412), the others send it
     * as it is (Payload202Generator.java:124-130). A 204 client, rsc-c's port of it, reads the byte as the friend's status:
     * 0 offline, 255 this world, below 200 "is on world" it less 9, from 200 "is on classic" it less 219 (rsc-c
     * {@code src/ui/social-tab.c:252-268}, {@code social-tab.h:29-33}). No 196 to 203 client is at hand; upstream sends 196
     * to 202 the world as it is, with 99 for this world, as 177's, whose client shows any other value as "is on world" it.
     *
     * <p>Another world goes out as its number only where the client shows that number: 203's 1 to 190, plus 9; 196 to
     * 202's 1 to 254 but 99. Any other goes out as 203's 219, "is on classic 0", or the others' 255, "is on world 255":
     * online and on a world the client cannot number, never offline, this world nor a lower world's number.
     * A deliberate deviation (design §2, D-friend-world-number): upstream knows one world and casts its number into the
     * byte (Payload203Generator.java:419-422, Payload202Generator.java:132).
     */
    private int world(Outbound.FriendUpdate f) {
        if ((f.onlineStatus() & 6) == 0) {
            return 0;
        }
        int world = f.worldNumber();
        if (world == 0) {
            return sameWorld;
        }
        if (revision == Revision.R203) {
            return world <= LAST_NUMBERED_203 ? world + 9 : UNNUMBERED_203;
        }
        return world >= UNNUMBERED || world == SAME_WORLD ? UNNUMBERED : world;
    }

    /** SEND_SERVER_MESSAGE (Payload203Generator.java:504-507): the text alone, "@que@" before a quest line. */
    private static void message(Outbox o, int type, String message) {
        text(o, type == QUEST ? "@que@" + message : message);
    }

    /** {@code PacketBuilder.writeNonTerminatedString}: the bytes, no end (PacketBuilder.java:315-317). */
    private static void text(Outbox o, String s) {
        o.write(s.getBytes(StandardCharsets.UTF_8));
    }

    /** The completed flags of the first fifty quest ids (Payload203Generator.java:253-258, ActionSender.java:1158-1178). */
    private static void quests(Outbox o, int[] ids, int[] stages) {
        int[] completed = new int[ids.length];
        for (int i = 0; i < ids.length; i++) {
            completed[ids[i]] = stages[i] < 0 ? 1 : 0;
        }
        for (int i = 0; i < 50; i++) {
            o.writeByte(completed[i]);
        }
    }

    /** An offer's count, then each item's id and amount (Payload203Generator.java:325-345, :354-360). */
    private static void offer(Outbox o, List<Outbound.Offered> items) {
        o.writeByte(items.size());
        for (Outbound.Offered i : items) {
            o.writeShort(i.id()).writeInt(i.amount());
        }
    }

    /**
     * SEND_STATS (Payload203Generator.java:165-228): the authentic eighteen's levels, maxima and experience, the quest points;
     * the prayer and the magic the struct's getters' (:173-174, :193-194).
     */
    private static void stats(Outbox o, Outbound.Stats s) {
        for (int i = 0; i < 18; i++) {
            o.writeByte(s.shownCurrent(i));
        }
        for (int i = 0; i < 18; i++) {
            o.writeByte(s.shownMax(i));
        }
        for (int i = 0; i < 18; i++) {
            o.writeInt(Xp.authenticWire(s.xp()[i]));
        }
        o.writeByte(s.questPoints());
    }

    /** SEND_WELCOME_INFO (Payload203Generator.java:516-579), as 235's. */
    private static void welcome(Outbox o, Outbound.WelcomeInfo w) {
        String ip = w.lastIp();
        if (!ip.contains(":")) {
            String[] split = ip.split("\\.");
            if (split.length == 4) {
                for (int i = 0; i < 4; i++) {
                    o.writeByte(Integer.parseInt(split[i]) & 0xFF);
                }
            } else {
                o.writeInt(0);
            }
        } else {
            o.writeByte(6);
            String[] groups = ip.split(":");
            byte[] low = new byte[3];
            int at = low.length - 1;
            for (int i = groups.length - 1; i > 0 && at > 0; i--) {
                try {
                    low[at--] = (byte) (Integer.parseInt(groups[i], 16) & 0xFF);
                } catch (NumberFormatException e) {
                    // the byte stays 0
                }
            }
            o.write(low);
        }
        o.writeShort(w.daysSinceLogin());
        int recovery = w.daysSinceRecoveryChange();
        o.writeByte(recovery == -1 ? 200 : recovery < 14 ? recovery : 201);
        o.writeShort(1);
    }
}
