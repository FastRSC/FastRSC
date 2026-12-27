package fastrsc.server.protocol.custom;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Encoded;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.PlayerUpdateFrame;
import fastrsc.server.view.ViewUpdater;
import java.util.List;

/**
 * The view updates as {@code GameStateUpdater} builds them for the custom client and {@code PayloadCustomGenerator}
 * packs them (generators/impl/PayloadCustomGenerator.java): 6-bit mob offsets, every NPC update kind, scenery with its
 * direction, a ground item's noted byte on a bank-notes world. A player's appearance and chat entries are each the
 * same for every viewer, or for every admin and every other viewer, so each is encoded once an epoch.
 */
public final class ViewGenerator implements fastrsc.server.protocol.ViewGenerator {

    /** {@code Point.onTutorialIsland} (Point.java:248-250), where a player's chat goes out as muted (GameStateUpdater.java:728). */
    private static final int[] TUTORIAL = {190, 720, 240, 770};

    private final GameWorld world;
    private final boolean notes;
    private final Encoded appearances = new Encoded();
    private final Encoded chats = new Encoded();
    private final Encoded adminChats = new Encoded();
    private final Encoded npcChats = new Encoded();
    private final PlayerUpdateFrame frame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame npcFrame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame.AppearanceWriter appearanceWriter = this::cachedAppearance;

    public ViewGenerator(GameWorld world) {
        this.world = world;
        this.notes = world.config.bank().wantBankNotes();
    }

    /** {@code DataConversions.getMobCoordOffset}: a byte, plus 64 when negative (DataConversions.java:398-404). */
    private static int offset(int d) {
        byte o = (byte) d;
        if (o < 0) {
            o += 64;
        }
        return o;
    }

    @Override
    public void appearanceKeepalive(Outbox o) {
        o.begin(213);
        o.end();
    }

    @Override
    public void playersBegin(Outbox o, int x, int y, int sprite, int known) {
        o.begin(191);
        o.startBits();
        o.writeBits(x, 11).writeBits(y, 13).writeBits(sprite, 4).writeBits(known, 8);
    }

    @Override
    public void playerAdded(Outbox o, Player viewer, int index, int dx, int dy, int sprite) {
        o.writeBits(index, 11).writeBits(offset(dx), 6).writeBits(offset(dy), 6).writeBits(sprite, 4);
    }

    @Override
    public void npcsBegin(Outbox o, int known) {
        o.begin(79);
        o.startBits();
        o.writeBits(known, 8);
    }

    @Override
    public void npcAdded(Outbox o, int index, int dx, int dy, int sprite, int id) {
        o.writeBits(index, 12).writeBits(offset(dx), 6).writeBits(offset(dy), 6).writeBits(sprite, 4).writeBits(id, 10);
    }

    /** Needs no update (GameStateUpdater.java:409-410; PayloadCustomGenerator.java:815-823 packs each pair in order). */
    @Override
    public void kept(Outbox o) {
        o.writeBits(0, 1);
    }

    /** Needs an update, a movement, the 3-bit direction. */
    @Override
    public void moved(Outbox o, int sprite) {
        o.writeBits(2 << 3 | sprite & 7, 5);
    }

    /** Needs an update, not moving, the 4-bit sprite. */
    @Override
    public void turned(Outbox o, int sprite) {
        o.writeBits(3 << 4 | sprite & 15, 6);
    }

    /** Needs an update, not moving, 3: removed. */
    @Override
    public void removed(Outbox o) {
        o.writeBits(15, 4);
    }

    @Override
    public void mobsEnd(Outbox o) {
        o.finishBits();
        o.end();
    }

    /**
     * The count takes in the party hits, which alone send nothing (GameStateUpdater.java:678-703). The updates keep
     * upstream's order, the appearances after the others (:714-842): only an authentic client is sent them first (design
     * §2, U103). The packet stays within the client's buffer, and the appearances past it wait for a later tick, a
     * deliberate deviation (design §2, U101).
     */
    @Override
    public void playerUpdates(Outbox o, Player viewer, PlayerUpdates u) {
        int epoch = world.viewEpoch;
        PlayerUpdateFrame f = frame;
        f.begin(o, 234, viewer.profile.maxPacketLength());
        // Update type 0, an action bubble (GameStateUpdater.java:714-720).
        for (int i = 0, n = u.bubbles.size(); i < n; i++) {
            Player b = u.bubbles.get(i);
            f.mark();
            o.writeShort(b.index).writeByte(0).writeShort(b.actionBubble);
            f.entry();
        }
        boolean admin = viewer.isAdmin();
        Encoded chatCache = admin ? adminChats : chats;
        for (int i = 0, n = u.chats.size(); i < n; i++) {
            Player s = u.chats.get(i);
            Mob.ChatLine waited = u.waited(i);
            f.mark();
            if (waited != null) {
                // A line that waited for room over the viewer's mobs, not the speaker's now: a deliberate deviation (design §2, U256).
                chat(o, s, waited, admin);
            } else if (!chatCache.writeTo(o, s.index, epoch)) {
                int from = o.position();
                chat(o, s, s.chat, admin);
                chatCache.keep(o, from, s.index, epoch);
            }
            f.entry();
        }
        // Update type 2, damage (GameStateUpdater.java:804-812): the hits read as the packet is written.
        for (int i = 0, n = u.damages.size(); i < n; i++) {
            Player d = u.damages.get(i);
            f.mark();
            o.writeShort(d.index).writeByte(2).writeByte(d.damageUpdate).writeByte(d.level[3]).writeByte(d.maxLevel[3]);
            f.entry();
        }
        for (int i = 0, n = u.projectiles.size(); i < n; i++) {
            Mob caster = u.projectiles.get(i);
            f.mark();
            projectile(o, caster);
            f.entry();
        }
        f.appearances(viewer, u, epoch, 0, appearanceWriter);
        // Update type 9, a party member's hits, the custom client's own (GameStateUpdater.java:1025-1034).
        for (int i = 0, n = u.hpUpdates.size(); i < n; i++) {
            Player h = u.hpUpdates.get(i);
            f.mark();
            o.writeShort(h.hpUpdate).writeByte(9).writeByte(h.level[SkillTable.HITS]).writeByte(h.maxLevel[SkillTable.HITS]);
            f.entry();
        }
        f.end();
    }

    /** {@link #appearance}, or the bytes kept for it this epoch. */
    private void cachedAppearance(Outbox o, Player viewer, Player a, int epoch) {
        // A custom client's limits are its own login's: a block it is sent changed for them, or an impersonating
        // player's, is the viewer's own (design §2, U260).
        boolean asIs = asIs(viewer.profile, a);
        if (!asIs || !appearances.writeTo(o, a.index, epoch)) {
            int from = o.position();
            appearance(o, a, viewer.profile);
            if (asIs) {
                appearances.keep(o, from, a.index, epoch);
            }
        }
    }

    /** Whether {@code a} is not impersonating and {@code viewer}'s client has its own skin colour and every sprite it wears. */
    private static boolean asIs(ClientProfile viewer, Player a) {
        if (a.impersonation.npc != null) {
            return false;
        }
        if (!viewer.knownLimits()) {
            return true;
        }
        if (a.skinColour > viewer.maxSkinColor()) {
            return false;
        }
        for (int w : a.wornItems) {
            if (viewer.worn(w) != w) {
                return false;
            }
        }
        return true;
    }

    /**
     * Update types 1, 6 and 7: public chat, a plugin's quest chat, muted chat (GameStateUpdater.java:722-775). Muted
     * chat's text is an admin's only.
     */
    private void chat(Outbox o, Player s, Mob.ChatLine line, boolean admin) {
        boolean tutorialPlayer = tutorialPlayer(s);
        Mob recipient = line.recipient();
        int type;
        if (recipient == null || recipient.isPlayer()) {
            type = tutorialPlayer || line.muted() ? 7 : recipient == null ? 1 : 6;
        } else {
            type = 6;
        }
        o.writeShort(s.index).writeByte(type);
        if (type == 1 || type == 7) {
            o.writeInt(ViewUpdater.icon(world, s));
        }
        if (type == 7) {
            o.writeByte(fastrsc.server.player.Mutes.isMuted(world, s) ? 1 : 0);
            o.writeByte(s.inBounds(TUTORIAL[0], TUTORIAL[1], TUTORIAL[2], TUTORIAL[3]) ? 1 : 0);
        }
        o.writeString(type != 7 || admin ? line.message() : "");
    }

    /** Whether {@code s}'s chat goes out as muted for where it stands: on Tutorial Island, not staff (GameStateUpdater.java:728). */
    public static boolean tutorialPlayer(Player s) {
        return s.inBounds(TUTORIAL[0], TUTORIAL[1], TUTORIAL[2], TUTORIAL[3]) && !s.hasElevatedPrivileges();
    }

    /** Update type 5, the appearance (GameStateUpdater.java:839-1023). */
    private void appearance(Outbox o, Player a, ClientProfile viewer) {
        o.writeShort(a.index).writeByte(5).writeString(a.username);
        if (a.possessing != null) {
            // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
            o.writeByte(0);
        } else {
            o.writeByte(a.wornItems.length);
            for (int w : a.wornItems) {
                o.writeShort(viewer.worn(w));
            }
        }
        // Colours and worn sprites the client lacks are sent as ones it has, a deliberate deviation (design §2, U260).
        o.writeByte(ClientProfile.hairColour(a.shownHairColour())).writeByte(ClientProfile.clothingColour(a.shownTopColour()))
                .writeByte(ClientProfile.clothingColour(a.shownTrouserColour())).writeByte(a.shownSkinColour(viewer));
        o.writeByte(ViewUpdater.combatLevel(world, a)).writeByte(a.skulled() ? 1 : 0);
        String clanTag = world.clanTag.apply(a);
        if (clanTag != null) {
            o.writeByte(1).writeString(clanTag);
        } else {
            o.writeByte(0);
        }
        o.writeByte(a.cacheBool("invisible", false) ? 1 : 0);
        o.writeByte(a.cacheBool("invulnerable", false) ? 1 : 0);
        o.writeByte(a.groupId);
        o.writeInt(ViewUpdater.icon(world, a));
    }

    /**
     * The bytes {@link #appearance} writes of {@code a}, with no viewer's limits applied: what the hosted engine counts
     * a seat's player updates against the custom client's buffer by (design §2, U101).
     */
    public static int appearanceBytes(fastrsc.server.model.GameWorld world, Player a) {
        String clanTag = world.clanTag.apply(a);
        int worn = a.possessing != null ? 0 : a.wornItems.length;
        return 3 + stringBytes(a.username) + 1 + 2 * worn + 4 + 2 + (clanTag != null ? 1 + stringBytes(clanTag) : 1) + 3 + 4;
    }

    /** The bytes {@code Outbox.writeString} writes of {@code s}: its UTF-8 and the line's end. */
    private static int stringBytes(String s) {
        for (int i = 0, n = s.length(); i < n; i++) {
            if (s.charAt(i) >= 0x80) {
                return s.getBytes(java.nio.charset.StandardCharsets.UTF_8).length + 1;
            }
        }
        return s.length() + 1;
    }

    /** Update types 3 and 4, a projectile at an NPC or a player (GameStateUpdater.java:814-829): caster, type, victim. */
    private static void projectile(Outbox o, Mob caster) {
        Mob victim = caster.projectile.victim();
        o.writeShort(caster.index()).writeByte(victim.isNpc() ? 3 : 4).writeShort(caster.projectile.type()).writeShort(victim.index());
    }

    /** Chat (type 1, with whom it speaks to), damage (type 2), projectiles (3 and 4), in that order (catalogue P5). */
    @Override
    public void npcUpdates(Outbox o, Player viewer, List<Npc> chats, List<Mob.ChatLine> waited, List<Npc> damaged, List<Npc> projectiles) {
        int count = chats.size() + damaged.size() + projectiles.size();
        if (count == 0) {
            return;
        }
        int epoch = world.viewEpoch;
        // An update past the client's buffer goes on in another, a deliberate deviation (design §2, U258).
        PlayerUpdateFrame f = npcFrame;
        f.begin(o, 104, viewer.profile.maxPacketLength());
        for (int i = 0, size = chats.size(); i < size; i++) {
            f.mark();
            Npc n = chats.get(i);
            Mob.ChatLine line = fastrsc.server.protocol.ViewGenerator.line(chats, waited, i);
            o.writeShort(viewer.profile.npcIndex(n.index)).writeByte(1);
            o.writeShort(line.recipient() == null ? -1 : line.recipient().index());
            if (line != n.chat) {
                // A line that waited for room over the viewer's mobs: a deliberate deviation (design §2, U256).
                o.writeString(line.message());
            } else if (!npcChats.writeTo(o, n.index, epoch)) {
                int from = o.position();
                o.writeString(n.chat.message());
                npcChats.keep(o, from, n.index, epoch);
            }
            f.entry();
        }
        for (Npc n : damaged) {
            f.mark();
            o.writeShort(viewer.profile.npcIndex(n.index)).writeByte(2).writeByte(n.damageUpdate).writeByte(n.level[Npc.HITS])
                    .writeByte(n.maxLevel[Npc.HITS]);
            f.entry();
        }
        for (Npc n : projectiles) {
            f.mark();
            projectile(o, n);
            f.entry();
        }
        f.end();
    }

    @Override
    public void sceneryBegin(Outbox o) {
        o.begin(48);
    }

    /** PayloadCustomGenerator.java:844-853. */
    @Override
    public void sceneryAdded(Outbox o, int id, int dx, int dy, int direction) {
        o.writeShort(id).writeByte(dx).writeByte(dy).writeByte(direction);
    }

    /** Id 60000 at the tile (GameStateUpdater.java:1062-1066). */
    @Override
    public void sceneryRemoved(Outbox o, int dx, int dy, int direction) {
        o.writeShort(60000).writeByte(dx).writeByte(dy).writeByte(direction);
    }

    @Override
    public void boundariesBegin(Outbox o) {
        o.begin(91);
    }

    @Override
    public void boundaryAdded(Outbox o, int id, int dx, int dy, int direction) {
        o.writeShort(id).writeByte(dx).writeByte(dy).writeByte(direction);
    }

    @Override
    public boolean boundaryRemoved(Outbox o, int dx, int dy, int direction) {
        o.writeShort(60000).writeByte(dx).writeByte(dy).writeByte(direction);
        return true;
    }

    @Override
    public void itemsBegin(Outbox o) {
        o.begin(99);
    }

    /** PayloadCustomGenerator.java:855-868: 255 for out of range, the noted byte on a bank-notes world. */
    @Override
    public void itemAdded(Outbox o, int id, int dx, int dy, boolean noted) {
        o.writeShort(id).writeByte(dx).writeByte(dy);
        noted(o, noted);
    }

    @Override
    public void itemRemoved(Outbox o, int id, int dx, int dy, boolean noted) {
        o.writeShort(id + 32768).writeByte(dx).writeByte(dy);
        noted(o, noted);
    }

    @Override
    public void itemOutOfRange(Outbox o, int id, int dx, int dy, boolean noted) {
        o.writeByte(255).writeByte(dx).writeByte(dy);
        noted(o, noted);
    }

    private void noted(Outbox o, boolean noted) {
        if (notes) {
            o.writeByte(noted ? 1 : 0);
        }
    }

    @Override
    public void handlerEnd(Outbox o, boolean changed) {
        if (changed) {
            o.end();
        } else {
            o.cancel();
        }
    }

    @Override
    public void clearsBegin(Outbox o) {
        o.begin(211);
    }

    /** PayloadCustomGenerator.java:870-876. */
    @Override
    public void clear(Outbox o, int dx, int dy) {
        o.writeShort(dx).writeShort(dy);
    }

    @Override
    public void clearsEnd(Outbox o) {
        o.end();
    }
}
