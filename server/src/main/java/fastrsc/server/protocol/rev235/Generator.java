package fastrsc.server.protocol.rev235;

import fastrsc.server.player.Xp;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.util.List;

/**
 * {@code Payload235Generator.generate} (generators/impl/Payload235Generator.java:106-689): each of the engine's
 * outbound packets as a 235 client is sent it. A packet whose opcode is not in the generator's map
 * (:25-93) is not sent at all (:96-103, ActionSender.java:93-111): the custom client's own packets.
 *
 * <p>The records carry what the custom generator writes; what upstream puts in a struct differently for an
 * authentic client (a noted item's placeholder id, a privacy setting's value, a whole quest list for a stage) is
 * the caller's to build, as {@code ActionSender} does. A record a caller must not send a 235 client throws.
 */
public enum Generator implements fastrsc.server.protocol.Generator {
    INSTANCE;

    /** The opcodes in {@code Payload235Generator.opcodeMap} (Payload235Generator.java:25-93). */
    private static final boolean[] MAPPED = new boolean[256];

    static {
        for (int op : new int[] {4, 5, 6, 15, 20, 25, 30, 33, 36, 42, 48, 51, 52, 53, 59, 79, 83, 84, 87, 89, 90, 91, 92, 97,
            99, 101, 104, 109, 111, 114, 117, 120, 123, 128, 131, 137, 149, 153, 156, 159, 162, 165, 172, 176, 182, 183, 189,
            191, 194, 203, 204, 206, 210, 211, 213, 222, 224, 225, 232, 234, 237, 240, 244, 245, 249, 252, 253}) {
            MAPPED[op] = true;
        }
    }

    /** {@code ItemId.maxAuthentic}. */
    private static final int MAX_AUTHENTIC_ITEM = 1289;
    /** {@code Player.MAX_FATIGUE} over 750 (Payload235Generator.java:269). */
    private static final int FATIGUE_UNIT = 150000 / 750;

    /** Whether upstream's 235 generator has the opcode. */
    public static boolean mapped(int opcode) {
        return opcode >= 0 && opcode < 256 && MAPPED[opcode];
    }

    /**
     * The opcode {@code p} goes out as: its own, but where a 235 client is sent another packet for it. The lockstep
     * bundle's end (248) is the reference's own and goes to every client (reference Player.java:2603-2612).
     */
    @Override
    public int opcode(Outbound p) {
        if (p instanceof Outbound.TickEnd) {
            return 248;
        }
        if (p instanceof Outbound.FriendList) {
            return EACH;
        }
        int opcode = p instanceof Outbound.ExperienceChange ? 33 : p.opcode();
        return mapped(opcode) ? opcode : -1;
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
            // One bubble a packet, where Jagex batched up to ten (Payload235Generator.java:277-282, catalogue P2 in
            // docs/authentic-replays.md §8).
            case Outbound.TeleBubble t -> o.writeByte(t.grab() ? 1 : 0).writeByte(t.dx()).writeByte(t.dy());
            case Outbound.BankOpen b -> bankOpen(o, b);
            // Whether each blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            case Outbound.PrivacySettings s -> o.writeByte(s.blockChat() != 0 ? 1 : 0).writeByte(s.blockPrivate() != 0 ? 1 : 0)
                    .writeByte(s.blockTrade() != 0 ? 1 : 0).writeByte(s.blockDuel() != 0 ? 1 : 0);
            case Outbound.Inventory i -> inventory(o, i.items());
            case Outbound.InventoryUpdateItem u -> inventoryUpdate(o, u);
            case Outbound.IgnoreList l -> ignoreList(o, l);
            case Outbound.OnTutorial t -> o.writeByte(t.onTutorial() ? 1 : 0);
            case Outbound.Fatigue f -> o.writeShort(f.serverFatigue() / FATIGUE_UNIT);
            case Outbound.InventoryRemoveItem r -> o.writeByte(r.slot());
            case Outbound.ServerMessage m -> message(o, m.type(), m.message(), null, null);
            case Outbound.ServerMessageFrom m -> message(o, m.type(), m.message(), m.sender(), null);
            case Outbound.ServerMessageColoured m -> message(o, m.type(), m.message(), m.sender(), m.colour());
            case Outbound.TradeRequest t -> message(o, 6, "", t.sender(), null);
            case Outbound.Box b -> o.writeZeroQuoted(b.message().length() > 4975 ? b.message().substring(0, 4975) : b.message());
            case Outbound.TradeWindow t -> o.writeShort(t.serverIndex());
            case Outbound.TradeAccept a -> o.writeByte(a.accepted() ? 1 : 0);
            case Outbound.TradeItems t -> offer(o, t.theirs());
            case Outbound.TradeConfirm t -> {
                // A traded id past the authentic items fails the generator, and the packet is not sent
                // (Payload235Generator.java:314-321, ActionSender.java:97-110).
                for (Outbound.Offered i : t.theirs()) {
                    if (i.id() > MAX_AUTHENTIC_ITEM) {
                        return false;
                    }
                }
                o.writeZeroQuoted(t.with());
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
                o.writeZeroQuoted(d.with());
                offer(o, d.theirs());
                offer(o, d.mine());
                for (boolean b : d.options()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.IgnoreRenamed r -> o.writeZeroQuoted(r.name()).writeZeroQuoted(r.name()).writeZeroQuoted(r.formerName())
                    .writeZeroQuoted(r.formerName()).writeByte(r.updateExisting() ? 1 : 0);
            case Outbound.FriendUpdate f -> {
                o.writeZeroQuoted(f.name()).writeZeroQuoted(f.formerName()).writeByte(f.onlineStatus());
                if (!f.worldName().equals("")) {
                    o.writeZeroQuoted(f.worldName());
                }
            }
            case Outbound.EquipmentStats e -> o.writeByte(e.armour()).writeByte(e.aim()).writeByte(e.power()).writeByte(e.magic())
                    .writeByte(e.prayer());
            case Outbound.Stats s -> stats(o, s);
            case Outbound.Stat s -> o.writeByte(s.skill()).writeByte(s.current()).writeByte(s.max()).writeInt(Xp.authenticWire(s.xp()));
            case Outbound.Experience e -> o.writeByte(e.skill()).writeInt(Xp.authenticWire(e.xp()));
            case Outbound.PrivateMessage m -> {
                o.writeZeroQuoted(m.name()).writeZeroQuoted(m.formerName()).writeByte(m.iconAuthentic());
                // The eight-byte message id: three bytes of padding, the world, a 24-bit count of the messages the
                // server has sent since it started (Payload235Generator.java:523-531).
                o.writeByte(0).writeByte(0).writeByte(0).writeShort(m.worldNumber());
                o.writeByte(m.sentCount() >> 16).writeByte(m.sentCount() >> 8).writeByte(m.sentCount());
                o.write(ChatCipher.encode(m.message()));
            }
            case Outbound.GlobalPrivateMessage m -> {
                o.writeZeroQuoted("Global$").writeZeroQuoted("Global$").writeByte(m.iconAuthentic());
                o.writeByte(0).writeByte(0).writeByte(0).writeShort(m.worldNumber());
                o.writeByte(m.sentCount() >> 16).writeByte(m.sentCount() >> 8).writeByte(m.sentCount());
                o.write(ChatCipher.encode("@ora@[@gre@" + m.sender() + "@ora@]:@cya@ " + m.message()));
            }
            case Outbound.PrivateMessageSent m -> o.writeZeroQuoted(m.name()).write(ChatCipher.encode(m.message()));
            case Outbound.WelcomeInfo w -> welcome(o, w);
            case Outbound.ShopOpen s -> {
                o.writeByte(s.ids().length).writeByte(s.general() ? 1 : 0).writeByte(s.sellModifier()).writeByte(s.buyModifier())
                        .writeByte(s.stockSensitivity());
                for (int i = 0; i < s.ids().length; i++) {
                    o.writeShort(s.ids()[i]).writeShort(s.amounts()[i]).writeShort(s.baseAmounts()[i]);
                }
            }
            case Outbound.PlaySound s -> o.writeZeroQuoted(s.name());
            case Outbound.PrayersActive a -> {
                for (boolean b : a.active()) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.BankUpdate b -> o.writeByte(b.slot()).writeShort(b.id()).writeUnsignedShortInt(b.amount());
            case Outbound.GameSettings g -> o.writeByte(g.camera()).writeByte(g.mouse()).writeByte(g.sound());
            case Outbound.Menu m -> {
                int n = Math.min(m.options().size(), 5);
                o.writeByte(n);
                for (int i = 0; i < n; i++) {
                    o.writeZeroQuoted(m.options().get(i));
                }
            }
            case Outbound.SleepFatigue f -> o.writeShort(f.serverFatigue() / FATIGUE_UNIT);
            // A deliberate deviation (design §2, U46), catalogue P7: the ticks left, falling by exactly ten a send, as Jagex's
            // servers sent them. Upstream converts the truncated whole seconds (Payload235Generator.java:161), which drift.
            case Outbound.SystemUpdate u -> o.writeShort(u.ticksLeft());
            default -> throw new fastrsc.server.Unreachable(p.getClass().getSimpleName() + " for a 235 client: every payload"
                    + " the family has an opcode for is written above, and send drops the rest before write");
        }
        return true;
    }

    /**
     * SEND_QUESTS (Payload235Generator.java:252-257): the completed flags of the first fifty quest ids, from an array as
     * long as the quest list and indexed by id (ActionSender.java:1158-1178): a list shorter than fifty overruns it.
     */
    private static void quests(Outbox o, int[] ids, int[] stages) {
        int[] completed = new int[ids.length];
        for (int i = 0; i < ids.length; i++) {
            completed[ids[i]] = stages[i] < 0 ? 1 : 0;
        }
        for (int i = 0; i < 50; i++) {
            o.writeByte(completed[i]);
        }
    }

    /** SEND_BANK_OPEN (Payload235Generator.java:468-478): the counts as bytes capped at 255, every item after them. */
    private static void bankOpen(Outbox o, Outbound.BankOpen b) {
        int stored = b.items().size();
        o.writeByte(stored > 255 ? 255 : stored & 0xFF);
        o.writeByte(b.maxBankSize() > 255 ? 255 : b.maxBankSize() & 0xFF);
        for (int[] i : b.items()) {
            o.writeShort(i[0]).writeUnsignedShortInt(i[1]);
        }
    }

    /** SEND_INVENTORY (Payload235Generator.java:432-444): the wielded flag in the id's top bit. */
    private static void inventory(Outbox o, List<Outbound.Shown> items) {
        o.writeByte(items.size());
        for (Outbound.Shown s : items) {
            o.writeShort((s.wielded() ? 1 << 15 : 0) | s.id());
            if (s.amount() > 0) {
                o.writeUnsignedShortInt(s.amount());
            }
        }
    }

    /** SEND_INVENTORY_UPDATEITEM (Payload235Generator.java:451-466). */
    private static void inventoryUpdate(Outbox o, Outbound.InventoryUpdateItem u) {
        o.writeByte(u.slot());
        Outbound.Shown s = u.item();
        if (s.id() == 0 && s.amount() == 0) {
            o.writeShort(0).writeShort(0).writeInt(0);
            return;
        }
        o.writeShort(s.id() + (s.wielded() ? 32768 : 0));
        if (s.amount() > 0) {
            o.writeUnsignedShortInt(s.amount());
        }
    }

    /** SEND_IGNORE_LIST (Payload235Generator.java:420-430): each name twice, each former name twice. */
    private static void ignoreList(Outbox o, Outbound.IgnoreList l) {
        o.writeByte(l.names().size());
        for (int i = 0; i < l.names().size(); i++) {
            o.writeZeroQuoted(l.names().get(i)).writeZeroQuoted(l.names().get(i)).writeZeroQuoted(l.formerNames().get(i))
                    .writeZeroQuoted(l.formerNames().get(i));
        }
    }

    /**
     * SEND_SERVER_MESSAGE (Payload235Generator.java:502-515, ActionSender.java:1241-1263): the type, what follows (1 a
     * sender, 2 a colour), the text, the sender's name twice, the colour. A colour code leading the text stays in it,
     * where Jagex sent it as the colour (catalogue P6).
     */
    private static void message(Outbox o, int type, String message, String sender, String colour) {
        boolean coloured = colour != null && !colour.equals("");
        int info = (sender != null ? 1 : 0) + (coloured ? 2 : 0);
        o.writeByte(type).writeByte(info).writeZeroQuoted(message);
        if (sender != null) {
            o.writeZeroQuoted(sender).writeZeroQuoted(sender);
        }
        if (coloured) {
            o.writeZeroQuoted(colour);
        }
    }

    /** An offer's count, then each item's id and amount (Payload235Generator.java:324-334, :339-345, :354-359). */
    private static void offer(Outbox o, List<Outbound.Offered> items) {
        o.writeByte(items.size());
        for (Outbound.Offered i : items) {
            o.writeShort(i.id()).writeInt(i.amount());
        }
    }

    /**
     * SEND_STATS (Payload235Generator.java:164-227): the authentic eighteen's levels, maxima and experience, the quest points;
     * the prayer and the magic the struct's getters' (:172-173, :192-193).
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

    /**
     * SEND_WELCOME_INFO (Payload235Generator.java:541-604): the last IP's four octets (0.0.0.0 when it does not split
     * into four; an IPv6 address as 6 and the low bytes of its last two groups), the days since the last login, the
     * recovery field (200 never, the days under fourteen, else 201), the unread messages plus one.
     */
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
