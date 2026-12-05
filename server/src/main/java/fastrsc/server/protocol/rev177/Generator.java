package fastrsc.server.protocol.rev177;

import fastrsc.server.login.Logins;
import fastrsc.server.player.Xp;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * {@code Payload177Generator.generate} (generators/impl/Payload177Generator.java:120-661) and the 115 and 140 generators it
 * was copied from, each under its family's map. An {@code OpcodeOut} the family does not map is not sent at all
 * (:110-117, ActionSender.java:93-111).
 *
 * <p>Against 203's: no private message count, the friend's world a byte as it is, the welcome screen's days as ints and
 * no unread messages, and no system update. 140 sends an inventory id past the client's items as 0 (Payload140Generator.java:
 * 432-435). 115 has neither the sleep packets, the message boxes, the sounds, the bubbles nor the welcome screen, sends
 * sixteen skills and two game settings, no bank size, a friend on this world as world 10, and codes chat in
 * {@link Chat115} (Payload115Generator.java:150-206, :246-250, :358-372, :419-428, :455-459).
 *
 * <p>What {@code ActionSender} builds differently for these clients is this generator's: "@que@" before a quest message
 * (ActionSender.java:1255-1259), the trade request's text (PlayerTradeHandler.java:175-176), the friend list in one
 * packet with 99 for this world (ActionSender.java:510-557, :604), and the global chat's name: 177's "Global" with the
 * sender in brackets, 115 and 140's "Global$" and the sender (ActionSender.java:1304-1316).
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
    /** {@code Player.MAX_FATIGUE} over 750 (Payload177Generator.java:267-271). */
    private static final int FATIGUE_UNIT = 150000 / 750;
    /** {@code MessageType.QUEST}'s id. */
    private static final int QUEST = 3;
    /** The world a friend on this world is said to be on, in the bulk list and in an update (ActionSender.java:512, :604). */
    private static final int SAME_WORLD = 99;
    /** 115's own value for this world (Payload115Generator.java:364, :371). */
    private static final int SAME_WORLD_115 = 10;
    /** The world a friend is said to be on whose world the client cannot show as its number. */
    private static final int UNNUMBERED = 255;

    private final Revision revision;

    private Generator(Revision revision) {
        this.revision = revision;
    }

    public static Generator of(Revision r) {
        return BY_REVISION[r.ordinal()];
    }

    /**
     * The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611), after a bundle
     * holding a wire 79, which none of these families' maps sends.
     */
    @Override
    public int opcode(Outbound p) {
        if (p instanceof Outbound.TickEnd) {
            return 248;
        }
        return revision.wireOf(p instanceof Outbound.ExperienceChange ? 33 : p.opcode());
    }

    @Override
    public boolean write(Outbound p, Outbox o) {
        boolean r115 = revision == Revision.R115;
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
                // The counts as bytes capped at 255, 115 without the bank's size (Payload177Generator.java:464-474).
                int stored = b.items().size();
                o.writeByte(stored > 255 ? 255 : stored & 0xFF);
                if (!r115) {
                    o.writeByte(b.maxBankSize() > 255 ? 255 : b.maxBankSize() & 0xFF);
                }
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
                    int id = revision == Revision.R140 && s.id() > 736 ? 0 : s.id();
                    o.writeShort((s.wielded() ? 1 << 15 : 0) | id);
                    if (s.amount() > 0) {
                        o.writeUnsignedByteInt(r115 ? s.amount() & 0xFFFF : s.amount());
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
                // (Payload177Generator.java:315-322, ActionSender.java:97-110).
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
            case Outbound.Stats s -> stats(o, s, r115 ? 16 : 18);
            case Outbound.Stat s -> o.writeByte(s.skill()).writeByte(s.current()).writeByte(s.max()).writeInt(Xp.authenticWire(s.xp()));
            case Outbound.Experience e -> o.writeByte(e.skill()).writeInt(Xp.authenticWire(e.xp()));
            case Outbound.PrivateMessage m -> o.writeLong(Logins.usernameToHash(m.name())).write(chat(m.message()));
            case Outbound.GlobalPrivateMessage m -> {
                // ActionSender.java:1304-1316: 177's "Global" with the sender in brackets, the others' "Global$" and the sender.
                if (revision == Revision.R177) {
                    o.writeLong(Logins.usernameToHash("Global")).write(chat("[" + m.sender() + "]: " + m.message()));
                } else {
                    o.writeLong(Logins.usernameToHash("Global$" + m.sender())).write(chat(m.message()));
                }
            }
            case Outbound.WelcomeInfo w -> welcome(o, w);
            case Outbound.ShopOpen s -> {
                // No stock sensitivity; each item's stock off its base, a byte (Payload177Generator.java:483-495).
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
            case Outbound.GameSettings g -> {
                o.writeByte(g.camera()).writeByte(g.mouse());
                if (!r115) {
                    o.writeByte(g.sound());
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
            default -> throw new fastrsc.server.Unreachable(p.getClass().getSimpleName() + " for a " + revision + " client:"
                    + " every payload the family has an opcode for is written above, and send drops the rest before write");
        }
        return true;
    }

    /** The family's chat code: 115's words (Payload115Generator.java:458), else {@link ChatCompression}'s. */
    byte[] chat(String message) {
        return revision == Revision.R115 ? Chat115.encode(message, Chat115.GENERATOR_WORDS) : ChatCompression.compress(message);
    }

    /**
     * The world a friend is shown on (ActionSender.java:532-547, :606-619): none offline, 99 online here, another world's
     * online there; 115 shows 99 as 10 (Payload115Generator.java:364, :371). The 177 client reads the byte as the friend's
     * status: 0 offline, 99 this world, any other "is on world" that number (mudclient177-deob {@code GameConnection.java:463},
     * :506, {@code mudclient.java:11138-11146}); no 115 or 140 client is at hand, and upstream sends them alike.
     *
     * <p>Another world goes out as its number only where the client shows that number: 1 to 254, but the value the
     * family reads as this world. Any other goes out as 255, "is on world 255", online and on a world the client cannot
     * number: never offline, which would also bar a message (:11239), nor this world, nor a lower world's number. A
     * deliberate deviation (design §2, D-friend-world-number): upstream knows one world and casts its number into the byte
     * (Payload177Generator.java:416).
     */
    private int world(Outbound.FriendUpdate f) {
        if ((f.onlineStatus() & 6) == 0) {
            return 0;
        }
        int here = revision == Revision.R115 ? SAME_WORLD_115 : SAME_WORLD;
        int world = f.worldNumber();
        if (world == 0) {
            return here;
        }
        return world >= UNNUMBERED || world == here || world == SAME_WORLD ? UNNUMBERED : world;
    }

    /** SEND_SERVER_MESSAGE (Payload177Generator.java:497-500): the text alone, "@que@" before a quest line. */
    private static void message(Outbox o, int type, String message) {
        text(o, type == QUEST ? "@que@" + message : message);
    }

    /** {@code PacketBuilder.writeNonTerminatedString}: the bytes, no end (PacketBuilder.java:315-317). */
    private static void text(Outbox o, String s) {
        o.write(s.getBytes(StandardCharsets.UTF_8));
    }

    /** The completed flags of the first fifty quest ids (Payload177Generator.java:253-258, ActionSender.java:1158-1178). */
    private static void quests(Outbox o, int[] ids, int[] stages) {
        int[] completed = new int[ids.length];
        for (int i = 0; i < ids.length; i++) {
            completed[ids[i]] = stages[i] < 0 ? 1 : 0;
        }
        for (int i = 0; i < 50; i++) {
            o.writeByte(completed[i]);
        }
    }

    /** An offer's count, then each item's id and amount (Payload177Generator.java:326-345, :354-360). */
    private static void offer(Outbox o, List<Outbound.Offered> items) {
        o.writeByte(items.size());
        for (Outbound.Offered i : items) {
            o.writeShort(i.id()).writeInt(i.amount());
        }
    }

    /**
     * SEND_STATS (Payload177Generator.java:165-228): the first {@code skills} of the authentic eighteen's levels, maxima and
     * experience, 115 without agility and thieving; the quest points. The prayer and the magic are the struct's getters'
     * (Payload177Generator.java:173-174, :193-194, Payload140Generator.java:172-173, :192-193,
     * Payload115Generator.java:158-159, :176-177).
     */
    private static void stats(Outbox o, Outbound.Stats s, int skills) {
        for (int i = 0; i < skills; i++) {
            o.writeByte(s.shownCurrent(i));
        }
        for (int i = 0; i < skills; i++) {
            o.writeByte(s.shownMax(i));
        }
        for (int i = 0; i < skills; i++) {
            o.writeInt(Xp.authenticWire(s.xp()[i]));
        }
        o.writeByte(s.questPoints());
    }

    /**
     * SEND_WELCOME_INFO (Payload177Generator.java:508-572): the days since the last login and to the recovery questions'
     * change as ints, then the last IP as four bytes, 203's way.
     */
    private static void welcome(Outbox o, Outbound.WelcomeInfo w) {
        o.writeInt(w.daysSinceLogin());
        int recovery = w.daysSinceRecoveryChange();
        o.writeInt(recovery == -1 ? -1 : recovery < 14 ? 14 - recovery : -1);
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
    }
}
