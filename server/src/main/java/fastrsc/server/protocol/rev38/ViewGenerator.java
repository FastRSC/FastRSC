package fastrsc.server.protocol.rev38;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Encoded;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.PlayerUpdateFrame;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * The retro view a client of 38 to 40 is given ({@code ClientProfile.retroView}), as {@code GameStateUpdater} builds it
 * for one (GameStateUpdater.java:147-198, :303-382, :687-1043) and {@code Payload38Generator} writes the bytes and shorts
 * it puts in its lists (Payload38Generator.java:270-301). The NPC updates, scenery, boundaries, ground items and
 * location clears are 69's, the shared generator's under 38's map.
 *
 * <ul>
 *   <li>Each mob shown is a short of its index above 6 bits, its 5-bit x offset and the top bit of its y offset, then a
 *       byte of the y offset's low four bits and the sprite; an NPC then its id in a byte (:163-171, :330-345).
 *   <li>The player updates are two packets: SEND_UPDATE_PLAYERS with the bubbles, chat, damage and projectiles, then
 *       SEND_UPDATE_PLAYERS_RETRO with the appearances (:693-699, :1036-1043). A chat line is type 1 whatever it is, a
 *       quest line "@que@" before it, its length in a byte, no icon (:786-795).
 *   <li>An appearance is its player's index twice and username hash (:836-839), the worn sprites in their retro ids
 *       ({@code AppearanceRetroConverter}), the colours, the PK mode, the combat level and the skull (:993-1000).
 * </ul>
 */
public final class ViewGenerator implements fastrsc.server.protocol.ViewGenerator {

    /** {@code AppearanceId} sprites a retro client is shown an invisible or invulnerable player in, before conversion. */
    private static final int LEATHER_BOOTS = 12;
    private static final int ADAMANTITE_SQUARE_SHIELD = 102;
    private static final int WOODEN_SHIELD = 106;
    private static final int LEATHER_GLOVES = 47;
    private static final int LARGE_BLACK_HELMET = 19;
    private static final int DARKWIZARDS_ROBE = 83;
    private static final int BLACK_SKIRT = 89;
    private static final int COLOURED_PANTS = 3;
    private static final int FEMALE_BODY = 5;
    private static final int SILVER_NECKLACE = 80;

    /**
     * {@code AppearanceRetroConverter}'s map (AppearanceRetroConverter.java:12-154): each {@code AppearanceId} that has an
     * {@code AppearanceId38}, by pairs; any other converts to 0, {@code NOTHING} (:156-158).
     */
    private static final int[] RETRO_PAIRS = {
        0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 16, 17, 17,
        18, 18, 19, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24, 24, 25, 25, 26, 25, 27, 31, 28, 26, 29, 27, 30, 28, 31, 29, 32, 30,
        33, 31, 34, 30, 35, 32, 37, 33, 38, 34, 39, 35, 40, 36, 41, 37, 42, 37, 43, 38, 44, 39, 46, 40, 47, 41, 48, 42, 49, 43,
        50, 44, 51, 45, 52, 46, 53, 47, 55, 26, 56, 27, 57, 28, 58, 29, 59, 30, 60, 30, 61, 31, 62, 48, 63, 49, 64, 50, 65, 51,
        66, 51, 67, 49, 68, 49, 69, 50, 70, 52, 71, 53, 72, 54, 73, 55, 74, 56, 75, 56, 76, 19, 77, 57, 78, 58, 79, 59, 80, 60,
        81, 60, 82, 61, 83, 62, 84, 63, 85, 64, 88, 65, 89, 66, 90, 67, 91, 68, 92, 69, 93, 70, 94, 71, 95, 72, 96, 73, 97, 73,
        98, 74, 99, 75, 100, 76, 101, 77, 102, 78, 103, 78, 105, 79, 106, 79, 107, 80, 108, 81, 109, 82, 110, 83, 111, 84,
        112, 85, 113, 86, 114, 87, 116, 88, 117, 89, 118, 90, 119, 91, 120, 92, 121, 93, 123, 94, 124, 95, 125, 96, 126, 97,
        127, 98, 128, 99, 129, 100, 130, 101, 131, 102, 132, 103, 133, 104, 134, 105, 135, 106, 136, 107, 137, 108, 138, 109,
        139, 110, 140, 111, 141, 112, 142, 113, 143, 114, 144, 115, 181, 114, 225, 78, 226, 51
    };

    private static final int[] RETRO = new int[256];

    static {
        for (int i = 0; i < RETRO_PAIRS.length; i += 2) {
            RETRO[RETRO_PAIRS[i]] = RETRO_PAIRS[i + 1];
        }
    }

    /** {@code AppearanceRetroConverter.convert} (AppearanceRetroConverter.java:156-158). */
    public static int retroAppearance(int id) {
        return id >= 0 && id < RETRO.length ? RETRO[id] : 0;
    }

    private final GameWorld world;
    private final fastrsc.server.protocol.rev203.ViewGenerator shared;
    /** Per player: the appearance after its index, index and username hash. */
    private final Encoded tails = new Encoded();
    private final Encoded chats = new Encoded();
    private final Encoded staffChats = new Encoded();
    private final PlayerUpdateFrame frame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame.AppearanceWriter appearanceWriter = this::appearance;

    public ViewGenerator(GameWorld world) {
        this.world = world;
        this.shared = new fastrsc.server.protocol.rev203.ViewGenerator(world, Revision.layout());
    }

    /** {@code DataConversions.getMobCoordOffset}: a byte, plus 64 when negative (DataConversions.java:398-404). */
    private static int offset(int d) {
        byte o = (byte) d;
        if (o < 0) {
            o += 64;
        }
        return o;
    }

    /** A mob's entry (GameStateUpdater.java:163-170, :341-344): the index, the x offset and the top bit of the y offset. */
    private static void position(Outbox o, int index, int dx, int dy, int sprite) {
        int x = offset(dx);
        int y = offset(dy);
        o.writeShort(index << 6 | (x & 0x1F) << 1 | (y & 0x1F) >> 4).writeByte((y & 0xF) << 4 | sprite & 0xF);
    }

    @Override
    public void appearanceKeepalive(Outbox o) {
        shared.appearanceKeepalive(o);
    }

    /** Never called: the view is retro, {@link #retroPlayersBegin}. */
    @Override
    public void playersBegin(Outbox o, int x, int y, int sprite, int known) {
        throw new fastrsc.server.Unreachable("a 38 view is retro, and the view updater takes its retro path before any modern step");
    }

    /** The viewer's index, tile and sprite (GameStateUpdater.java:311-314). */
    @Override
    public void retroPlayersBegin(Outbox o, int index, int x, int y, int sprite) {
        o.begin(Revision.wireOf(191));
        o.writeShort(index).writeShort(x).writeShort(y).writeByte(sprite);
    }

    /** A player shown, kept or new (GameStateUpdater.java:340-345, :368-373). */
    @Override
    public void playerAdded(Outbox o, Player viewer, int index, int dx, int dy, int sprite) {
        position(o, index, dx, dy, sprite);
    }

    /** No count of the NPCs known (GameStateUpdater.java:150-198). */
    @Override
    public void npcsBegin(Outbox o, int known) {
        o.begin(Revision.wireOf(79));
    }

    /** An NPC shown, kept or new, and its id in a byte (GameStateUpdater.java:163-171, :183-191). */
    @Override
    public void npcAdded(Outbox o, int index, int dx, int dy, int sprite, int id) {
        position(o, index, dx, dy, sprite);
        o.writeByte(id);
    }

    @Override
    public void kept(Outbox o) {
        throw new fastrsc.server.Unreachable("a 38 view is retro, and the view updater takes its retro path before any modern step");
    }

    @Override
    public void moved(Outbox o, int sprite) {
        throw new fastrsc.server.Unreachable("a 38 view is retro, and the view updater takes its retro path before any modern step");
    }

    @Override
    public void turned(Outbox o, int sprite) {
        throw new fastrsc.server.Unreachable("a 38 view is retro, and the view updater takes its retro path before any modern step");
    }

    @Override
    public void removed(Outbox o) {
        throw new fastrsc.server.Unreachable("a 38 view is retro, and the view updater takes its retro path before any modern step");
    }

    @Override
    public void mobsEnd(Outbox o) {
        o.end();
    }

    /** Each index in a short (Payload38Generator.java:355-361). */
    @Override
    public void mobsCleared(Outbox o, boolean npcs, int[] indices, int count) {
        o.begin(npcs ? Revision.REMOVE_WORLD_NPC : Revision.REMOVE_WORLD_PLAYER);
        for (int i = 0; i < count; i++) {
            o.writeShort(indices[i]);
        }
        o.end();
    }

    /**
     * SEND_UPDATE_PLAYERS_RETRO with the appearances, when there is one (:697-699, :1041-1043), then SEND_UPDATE_PLAYERS
     * with every other update, counted, when there is one (:694-696, :1038-1040); a muted line a non-staff viewer is never
     * sent is counted all the same (:799). The appearances' packet goes first, as every authentic client is sent its
     * appearances first, a deliberate deviation (design §2, U103). Each packet stays
     * within the client's buffer, the appearances past it waiting, a deliberate deviation (design §2, U101).
     */
    @Override
    public void playerUpdates(Outbox o, Player viewer, PlayerUpdates u) {
        int epoch = world.viewEpoch;
        int limit = viewer.profile.maxPacketLength();
        PlayerUpdateFrame f = frame;
        if (!u.appearances.isEmpty()) {
            f.begin(o, Revision.UPDATE_PLAYERS_RETRO, limit);
            f.appearances(viewer, u, epoch, 0, appearanceWriter);
            f.end();
        }
        if (u.count() - u.appearances.size() > 0) {
            f.begin(o, Revision.wireOf(234), limit);
            for (Player b : u.bubbles) {
                f.mark();
                o.writeShort(b.index).writeByte(0).writeShort(b.actionBubble);
                f.entry();
            }
            boolean staff = viewer.hasElevatedPrivileges();
            Encoded chatCache = staff ? staffChats : chats;
            for (int i = 0, n = u.chats.size(); i < n; i++) {
                Player s = u.chats.get(i);
                Mob.ChatLine waited = u.waited(i);
                f.mark();
                if (waited != null) {
                    // A line that waited for room over the viewer's mobs, not the speaker's now: a deliberate deviation (design §2, U256).
                    chat(o, s, waited, staff);
                } else if (!chatCache.writeTo(o, s.index, epoch)) {
                    int from = o.position();
                    chat(o, s, s.chat, staff);
                    chatCache.keep(o, from, s.index, epoch);
                }
                f.entry();
            }
            for (Player d : u.damages) {
                f.mark();
                o.writeShort(d.index).writeByte(2).writeByte(d.damageUpdate).writeByte(d.level[3]).writeByte(d.maxLevel[3]);
                f.entry();
            }
            for (Mob caster : u.projectiles) {
                f.mark();
                Mob victim = caster.projectile.victim();
                o.writeShort(caster.index()).writeByte(victim.isNpc() ? 3 : 4).writeShort(caster.projectile.type()).writeShort(victim.index());
                f.entry();
            }
            f.end();
        }
    }

    /** A retro appearance entry (GameStateUpdater.java:836-839): the index twice, the username hash, the appearance. */
    private void appearance(Outbox o, Player viewer, Player a, int epoch) {
        if (!tails.writeTo(o, a.index, epoch)) {
            int from = o.position();
            o.writeShort(a.index).writeShort(a.index).writeLong(a.usernameHash);
            tail(o, a, viewer.profile);
            tails.keep(o, from, a.index, epoch);
        }
    }

    /**
     * A chat entry (GameStateUpdater.java:722-802): muted chat is shown staff with "(Muted) " before it, and is nobody
     * else's; every line is type 1 to a retro client, a quest line with "@que@" before it (:786-794).
     */
    private static void chat(Outbox o, Player s, Mob.ChatLine line, boolean staff) {
        boolean tutorialPlayer = s.inBounds(190, 720, 240, 770) && !s.hasElevatedPrivileges();
        boolean muted = line.muted();
        Mob recipient = line.recipient();
        int type;
        if (recipient == null) {
            type = tutorialPlayer || muted ? 7 : 1;
        } else {
            type = recipient.isPlayer() && (tutorialPlayer || muted) ? 7 : 6;
        }
        String message = line.message();
        if (type == 7 && staff) {
            message = "(Muted) " + message;
            type = recipient == null ? 1 : 6;
        }
        if (type != 7) {
            String shown = type == 6 ? "@que@" + message : message;
            o.writeShort(s.index).writeByte(1).writeByte(shown.length()).write(shown.getBytes(StandardCharsets.UTF_8));
        }
    }

    /**
     * The appearance after the hash (GameStateUpdater.java:871-1000): an invisible or invulnerable player in 11 sprites of
     * the era's (:876-959), else the worn sprites (:977-984), each converted; the colours, the skin within the player's own
     * client's limit; the PK mode as {@code getPkMode} reads the cache (Player.java:558-560), the combat level and the
     * skull. {@code writeAppearanceByte(b, 38)} lets every byte through, its limit, {@code AppearanceId.SCORPION}'s 144
     * (AppearanceId.java:326-329), being above any signed byte (PacketBuilder.java:326-333).
     */
    private void tail(Outbox o, Player a, ClientProfile viewer) {
        boolean invisible = a.cacheBool("invisible", false);
        boolean invulnerable = a.cacheBool("invulnerable", false);
        int[] worn = a.wornItems;
        if (a.possessing != null) {
            // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
            o.writeByte(0);
        } else if (invisible || invulnerable) {
            int boots = worn[9] == 0 ? LEATHER_BOOTS : worn[9];
            int shield = 0;
            if (invulnerable) {
                shield = worn[3] == ADAMANTITE_SQUARE_SHIELD ? WOODEN_SHIELD : ADAMANTITE_SQUARE_SHIELD;
            }
            int gloves = worn[8] == 0 && worn[4] != 0 ? LEATHER_GLOVES : worn[8];
            int head = 0;
            int hat = 0;
            int body = 0;
            int legs = 0;
            int pants = 0;
            int shirt = 0;
            int amulet = worn[10];
            if (!invisible) {
                head = worn[0];
                if (worn[5] == 0) {
                    hat = LARGE_BLACK_HELMET;
                    head = 0;
                } else {
                    hat = worn[5];
                }
                body = DARKWIZARDS_ROBE;
                legs = BLACK_SKIRT;
                pants = COLOURED_PANTS;
                shirt = FEMALE_BODY;
                gloves = LEATHER_GLOVES;
                amulet = SILVER_NECKLACE;
            }
            o.writeByte(11);
            for (int sprite : new int[] {head, shirt, pants, shield, worn[4], hat, body, legs, gloves, boots, amulet}) {
                o.writeByte(retroAppearance(sprite));
            }
        } else {
            o.writeByte(worn.length);
            for (int w : worn) {
                o.writeByte(retroAppearance(w));
            }
        }
        // Colours the client lacks are sent as ones it has, a deliberate deviation (design §2, U260).
        o.writeByte(ClientProfile.hairColour(a.shownHairColour())).writeByte(ClientProfile.clothingColour(a.shownTopColour()))
                .writeByte(ClientProfile.clothingColour(a.shownTrouserColour())).writeByte(a.shownSkinColour(viewer));
        // A pk_mode that is not an Integer, as a staff member's ::setcache stores it (a Long, a Boolean, or a String that is
        // no number), is sent as 0 (docs/unbuilt.md B10).
        o.writeByte(a.cacheInt("pk_mode", 0)).writeByte(fastrsc.server.view.ViewUpdater.combatLevel(world, a)).writeByte(a.skulled() ? 1 : 0);
    }

    @Override
    public void npcUpdates(Outbox o, Player viewer, List<Npc> chats, List<Mob.ChatLine> waited, List<Npc> damaged, List<Npc> projectiles) {
        shared.npcUpdates(o, viewer, chats, waited, damaged, projectiles);
    }

    @Override
    public void sceneryBegin(Outbox o) {
        shared.sceneryBegin(o);
    }

    @Override
    public void sceneryAdded(Outbox o, int id, int dx, int dy, int direction) {
        shared.sceneryAdded(o, id, dx, dy, direction);
    }

    @Override
    public void sceneryRemoved(Outbox o, int dx, int dy, int direction) {
        shared.sceneryRemoved(o, dx, dy, direction);
    }

    @Override
    public void boundariesBegin(Outbox o) {
        shared.boundariesBegin(o);
    }

    @Override
    public void boundaryAdded(Outbox o, int id, int dx, int dy, int direction) {
        shared.boundaryAdded(o, id, dx, dy, direction);
    }

    @Override
    public boolean boundaryRemoved(Outbox o, int dx, int dy, int direction) {
        return shared.boundaryRemoved(o, dx, dy, direction);
    }

    @Override
    public void itemsBegin(Outbox o) {
        shared.itemsBegin(o);
    }

    @Override
    public void itemAdded(Outbox o, int id, int dx, int dy, boolean noted) {
        shared.itemAdded(o, id, dx, dy, noted);
    }

    @Override
    public void itemRemoved(Outbox o, int id, int dx, int dy, boolean noted) {
        shared.itemRemoved(o, id, dx, dy, noted);
    }

    @Override
    public void itemOutOfRange(Outbox o, int id, int dx, int dy, boolean noted) {
        shared.itemOutOfRange(o, id, dx, dy, noted);
    }

    @Override
    public void handlerEnd(Outbox o, boolean changed) {
        shared.handlerEnd(o, changed);
    }

    @Override
    public void clearsBegin(Outbox o) {
        shared.clearsBegin(o);
    }

    @Override
    public void clear(Outbox o, int dx, int dy) {
        shared.clear(o, dx, dy);
    }

    @Override
    public void clearsEnd(Outbox o) {
        shared.clearsEnd(o);
    }
}
