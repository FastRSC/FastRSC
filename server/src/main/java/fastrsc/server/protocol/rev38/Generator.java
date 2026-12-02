package fastrsc.server.protocol.rev38;

import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;

/**
 * {@code Payload38Generator.generate} (generators/impl/Payload38Generator.java:72-366) under 38's map. It is 69's
 * (Payload69Generator.java:77-390, {@code rev69.Generator}) but for four packets, and an {@code OpcodeOut} the map lacks
 * is not sent at all (:61-69, ActionSender.java:93-111).
 *
 * <ul>
 *   <li>The inventory is the player's: per item its id with the wielded flag in bit 15, then its amount in a short, 0
 *       for an item neither stackable nor noted (:227-235, ActionSender.java:967-997). No SEND_INVENTORY_SIZE goes
 *       before it, which 69 alone is sent (ActionSender.java:970-974).
 *   <li>The stats are nineteen skills by their retro names, the current levels then the maxima, no experience and no
 *       quest points (:108-152), as {@code sendStats} fills them by the world's skill names (ActionSender.java:1382-1657),
 *       {@code StatInfoStruct}'s getters reading them: see {@code stats}.
 *   <li>The equipment stats end with the hiding points (:161), always 1 (Player.java:1645-1650).
 *   <li>The world info has no server index (:262-268).
 * </ul>
 */
public enum Generator implements fastrsc.server.protocol.Generator {
    INSTANCE;

    /** The authentic eighteen skills' ids (constants/Skills.java:210-238), the only table a login is served with. */
    private static final int ATTACK = 0;
    private static final int DEFENSE = 1;
    private static final int STRENGTH = 2;
    private static final int HITS = 3;
    private static final int RANGED = 4;
    private static final int COOKING = 7;
    private static final int WOODCUT = 8;
    private static final int FIREMAKING = 11;
    private static final int CRAFTING = 12;
    private static final int SMITHING = 13;
    private static final int MINING = 14;
    private static final int HERBLAW = 15;
    private static final int THIEVING = 17;

    /**
     * The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611), after a bundle
     * holding a wire 79, which 38's map never sends.
     */
    @Override
    public int opcode(Outbound p) {
        if (p instanceof Outbound.TickEnd) {
            return 248;
        }
        if (p instanceof Outbound.LogoutConfirm) {
            return Revision.wireOf(131);
        }
        return Revision.wireOf(p.opcode());
    }

    @Override
    public boolean write(Outbound p, Outbox o) {
        switch (p) {
            case Outbound.Inventory i -> {
                for (Outbound.Shown s : i.items()) {
                    o.writeShort((s.wielded() ? 1 << 15 : 0) | s.id()).writeShort(s.amount() & 0xFFFF);
                }
            }
            case Outbound.WorldInfo w -> o.writeShort(w.planeWidth()).writeShort(w.planeHeight()).writeShort(w.planeFloor())
                    .writeShort(w.distanceBetweenFloors());
            case Outbound.EquipmentStats e -> o.writeByte(e.armour()).writeByte(e.aim()).writeByte(e.power()).writeByte(e.magic())
                    .writeByte(e.prayer()).writeByte(1);
            case Outbound.Stats s -> stats(o, s);
            default -> {
                // 69's, for every packet the two write alike.
                return fastrsc.server.protocol.rev69.Generator.writeShared(p, o);
            }
        }
        return true;
    }

    /**
     * SEND_STATS (:108-152) of the authentic eighteen as {@code sendStats} files them by name: attack to ranged, then
     * thieving; influence, the quest points' (ActionSender.java:1651-1653), there being no influence skill
     * (StatInfoStruct.java:162-164); the good and the evil prayer each {@code getCurrentPrayGood}'s mix of the default 1
     * and the prayer level, which is {@code getCurrentPrayer}'s (:132-148); the good and the evil magic each the magic
     * level, at least 1 (:150-160); cooking, tailoring at its default 1, woodcutting, firemaking, crafting, smithing,
     * mining and herblaw. The maxima take the higher of the default 1 and the level for the prayers and magics
     * (:166-188).
     */
    private static void stats(Outbox o, Outbound.Stats s) {
        int[] c = s.current();
        int prayer = s.shownCurrentPrayer();
        int magic = s.shownCurrentMagic();
        o.writeByte(c[ATTACK]).writeByte(c[DEFENSE]).writeByte(c[STRENGTH]).writeByte(c[HITS]).writeByte(c[RANGED]).writeByte(c[THIEVING]);
        o.writeByte(s.influence()).writeByte(prayer).writeByte(prayer).writeByte(magic).writeByte(magic);
        o.writeByte(c[COOKING]).writeByte(1).writeByte(c[WOODCUT]).writeByte(c[FIREMAKING]).writeByte(c[CRAFTING]).writeByte(c[SMITHING])
                .writeByte(c[MINING]).writeByte(c[HERBLAW]);
        int[] m = s.max();
        int maxPrayer = s.shownMaxPrayer();
        int maxMagic = s.shownMaxMagic();
        o.writeByte(m[ATTACK]).writeByte(m[DEFENSE]).writeByte(m[STRENGTH]).writeByte(m[HITS]).writeByte(m[RANGED]).writeByte(m[THIEVING]);
        o.writeByte(s.influence()).writeByte(maxPrayer).writeByte(maxPrayer).writeByte(maxMagic).writeByte(maxMagic);
        o.writeByte(m[COOKING]).writeByte(1).writeByte(m[WOODCUT]).writeByte(m[FIREMAKING]).writeByte(m[CRAFTING]).writeByte(m[SMITHING])
                .writeByte(m[MINING]).writeByte(m[HERBLAW]);
    }
}
