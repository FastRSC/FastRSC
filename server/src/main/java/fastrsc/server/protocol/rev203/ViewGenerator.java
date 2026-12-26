package fastrsc.server.protocol.rev203;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Encoded;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.PlayerUpdateFrame;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.function.Function;

/**
 * The view updates as {@code GameStateUpdater} builds them for a client of 69 to 204 and its generator packs them
 * (Payload203Generator.java:590-664, Payload177Generator.java:583-656), under each family's {@link Layout}. As for 235:
 * 5-bit mob offsets, the authentic appearance layout, scenery without directions, no boundary removals, no noted byte.
 * Unlike it, for versions 61 to 204: an added player's known-player bit (GameStateUpdater.java:441-443), each
 * appearance named by its username hash (:855-857), and chat in the family's code after its length, with no icon
 * (:787-797). As 235's, its player updates send every appearance first (design §2, U103), and an appearance's tail
 * and a chat entry are encoded once an epoch.
 */
public final class ViewGenerator implements fastrsc.server.protocol.ViewGenerator {

    /**
     * What a family's view packets differ by: their opcodes; the viewer's own position's width in bits, x then y two more
     * (GameStateUpdater.java:386-393); an added NPC's index and id widths (:266-276); the chat code an {@code RSCString}
     * is written in, or null for the text ({@link #writeChat}); NPC chat as its length and text,
     * {@code ActionSender.isRetroClient}'s (GameStateUpdater.java:516-518); and the highest scenery, boundary and item ids
     * the generator writes, -1 for any (Payload38Generator.java:303-345).
     */
    public record Layout(int playerCoords, int npcCoords, int updatePlayers, int updateNpc, int scenery, int boundaries, int groundItems,
            int clearLocations, int ownXBits, int npcIndexBits, int npcIdBits, Function<String, byte[]> chat, boolean npcChatAsText,
            int maxScenery, int maxBoundary, int maxItem) {

        /** 196 to 203's, under the family's map. */
        public static Layout of(Revision r) {
            return new Layout(r.playerCoords, r.npcCoords, r.updatePlayers, r.updateNpc, r.scenery, r.boundaries, r.groundItems,
                    r.clearLocations, 11, 12, 10, ChatCompression::compress, false, -1, -1, -1);
        }

        /**
         * An {@code RSCString} (Payload203Generator.java:616-620): its code's length, then the code. With no code, the text
         * after its length, as an NPC's chat is (GameStateUpdater.java:516-518). A 69 client's player chat is written with its
         * text, a deliberate deviation (design §2, U49).
         */
        public void writeChat(Outbox o, String message) {
            if (chat == null) {
                text(o, message);
                return;
            }
            byte[] b = chat.apply(message);
            o.writeByte(b.length).write(b);
        }
    }

    /** {@code (byte) length()} then {@code writeNonTerminatedString} (GameStateUpdater.java:516-518, PacketBuilder.java:315-317). */
    private static void text(Outbox o, String message) {
        o.writeByte(message.length()).write(message.getBytes(StandardCharsets.UTF_8));
    }

    /** {@code AppearanceId} sprites an authentic client is shown an invisible or invulnerable player in (AppearanceId.java). */
    private static final int SHADOW_WARRIOR_BOOTS = 227;
    private static final int DRAGON_SQUARE_SHIELD = 225;
    private static final int RUNE_SQUARE_SHIELD = 103;
    private static final int LEATHER_GLOVES = 47;
    private static final int LARGE_BLACK_HELMET = 19;
    private static final int SHADOW_WARRIOR_ROBE = 228;
    private static final int SHADOW_WARRIOR_SKIRT = 159;
    private static final int COLOURED_PANTS = 3;
    private static final int FEMALE_BODY = 5;
    private static final int ICE_GLOVES = 156;
    private static final int PENDANT_OF_LUCIEN = 172;

    private final GameWorld world;
    private final Layout layout;
    /** Per player: the appearance after its username hash. */
    private final Encoded tails = new Encoded();
    private final Encoded chats = new Encoded();
    private final Encoded staffChats = new Encoded();
    private final Encoded npcChats = new Encoded();
    private final PlayerUpdateFrame frame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame npcFrame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame.AppearanceWriter appearanceWriter = this::appearance;

    public ViewGenerator(GameWorld world, Revision revision) {
        this(world, Layout.of(revision));
    }

    public ViewGenerator(GameWorld world, Layout layout) {
        this.world = world;
        this.layout = layout;
    }

    /** {@code DataConversions.getMobCoordOffset}: a byte, plus 64 when negative (DataConversions.java:398-404). */
    private static int offset(int d) {
        byte o = (byte) d;
        if (o < 0) {
            o += 64;
        }
        return o;
    }

    /** SEND_APPEARANCE_KEEPALIVE is none of these families' (GameStateUpdater.java:63-76). */
    @Override
    public void appearanceKeepalive(Outbox o) {}

    @Override
    public void playersBegin(Outbox o, int x, int y, int sprite, int known) {
        o.begin(layout.playerCoords());
        o.startBits();
        o.writeBits(x, layout.ownXBits()).writeBits(y, layout.ownXBits() + 2).writeBits(sprite, 4).writeBits(known, 8);
    }

    /** And whether the viewer's client said it knows the player (GameStateUpdater.java:441-443, Player.java:4096-4103). */
    @Override
    public void playerAdded(Outbox o, Player viewer, int index, int dx, int dy, int sprite) {
        o.writeBits(index, 11).writeBits(offset(dx), 5).writeBits(offset(dy), 5).writeBits(sprite, 4)
                .writeBits(viewer.knownPlayer(index) ? 1 : 0, 1);
    }

    @Override
    public void npcsBegin(Outbox o, int known) {
        o.begin(layout.npcCoords());
        o.startBits();
        o.writeBits(known, 8);
    }

    @Override
    public void npcAdded(Outbox o, int index, int dx, int dy, int sprite, int id) {
        o.writeBits(index, layout.npcIndexBits()).writeBits(offset(dx), 5).writeBits(offset(dy), 5).writeBits(sprite, 4)
                .writeBits(id, layout.npcIdBits());
    }

    @Override
    public void kept(Outbox o) {
        o.writeBits(0, 1);
    }

    @Override
    public void moved(Outbox o, int sprite) {
        o.writeBits(2 << 3 | sprite & 7, 5);
    }

    @Override
    public void turned(Outbox o, int sprite) {
        o.writeBits(3 << 4 | sprite & 15, 6);
    }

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
     * SEND_UPDATE_PLAYERS ({@code issuePlayerAppearanceUpdatePacket}, GameStateUpdater.java:677-1043). The count is every
     * update in the packet, a muted line a non-staff viewer is never sent included (:799). Each appearance carries the
     * viewer's appearance id, not its player's (:856), then its player's username hash. Every appearance goes before
     * every other update, as Jagex's server sent them, a deliberate deviation (design §2, U103); the others follow, grouped
     * by type. The packet stays within the client's buffer,
     * and the appearances past it wait for a later tick, a deliberate deviation (design §2, U101).
     */
    @Override
    public void playerUpdates(Outbox o, Player viewer, PlayerUpdates u) {
        int epoch = world.viewEpoch;
        PlayerUpdateFrame f = frame;
        Outbox e = f.events();
        for (Player b : u.bubbles) {
            e.writeShort(b.index).writeByte(0).writeShort(b.actionBubble);
            f.eventEnd();
        }
        boolean staff = viewer.hasElevatedPrivileges();
        Encoded chatCache = staff ? staffChats : chats;
        for (int i = 0, n = u.chats.size(); i < n; i++) {
            Player s = u.chats.get(i);
            Mob.ChatLine waited = u.waited(i);
            if (waited != null) {
                // A line that waited for room over the viewer's mobs, not the speaker's now: a deliberate deviation (design §2, U256).
                chat(e, s, waited, staff);
            } else if (!chatCache.writeTo(e, s.index, epoch)) {
                int from = e.position();
                chat(e, s, s.chat, staff);
                chatCache.keep(e, from, s.index, epoch);
            }
            f.eventEnd();
        }
        for (Player d : u.damages) {
            e.writeShort(d.index).writeByte(2).writeByte(d.damageUpdate).writeByte(d.level[3]).writeByte(d.maxLevel[3]);
            f.eventEnd();
        }
        for (Mob caster : u.projectiles) {
            Mob victim = caster.projectile.victim();
            e.writeShort(caster.index()).writeByte(victim.isNpc() ? 3 : 4).writeShort(caster.projectile.type()).writeShort(victim.index());
            f.eventEnd();
        }
        f.begin(o, layout.updatePlayers(), viewer.profile.maxPacketLength());
        f.appearances(viewer, u, epoch, f.eventsLength(), appearanceWriter);
        f.appendEvents();
        f.end();
    }

    /** An appearance entry (GameStateUpdater.java:831-1023). */
    private void appearance(Outbox o, Player viewer, Player a, int epoch) {
        o.writeShort(a.index).writeByte(5).writeShort(viewer.appearanceId).writeLong(a.usernameHash);
        if (!tails.writeTo(o, a.index, epoch)) {
            int from = o.position();
            tail(o, a, viewer.profile);
            tails.keep(o, from, a.index, epoch);
        }
    }

    /**
     * A chat entry (GameStateUpdater.java:722-802): muted chat is shown staff with "(Muted) " before it as public or quest
     * chat, and is nobody else's; no icon outside 233 to 235 (:787).
     */
    private void chat(Outbox o, Player s, Mob.ChatLine line, boolean staff) {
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
            o.writeShort(s.index).writeByte(type);
            layout.writeChat(o, message);
        }
    }

    /** The appearance after the username hash (GameStateUpdater.java:866-1008), as 235's. */
    private void tail(Outbox o, Player a, ClientProfile viewer) {
        boolean invisible = a.cacheBool("invisible", false);
        boolean invulnerable = a.cacheBool("invulnerable", false);
        int[] worn = a.wornItems;
        if (a.possessing != null) {
            // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
            o.writeByte(0);
        } else if (invisible || invulnerable) {
            int boots = worn[9] == 0 ? SHADOW_WARRIOR_BOOTS : worn[9];
            int shield = 0;
            if (invulnerable) {
                shield = worn[3] == DRAGON_SQUARE_SHIELD ? RUNE_SQUARE_SHIELD : DRAGON_SQUARE_SHIELD;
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
                body = SHADOW_WARRIOR_ROBE;
                legs = SHADOW_WARRIOR_SKIRT;
                pants = COLOURED_PANTS;
                shirt = FEMALE_BODY;
                gloves = ICE_GLOVES;
                amulet = PENDANT_OF_LUCIEN;
            }
            o.writeByte(11);
            for (int sprite : new int[] {head, shirt, pants, shield, worn[4], hat, body, legs, gloves, boots, amulet}) {
                o.writeByte(viewer.worn(sprite) & 0xFF);
            }
        } else {
            o.writeByte(worn.length);
            for (int w : worn) {
                o.writeByte(viewer.worn(w) & 0xFF);
            }
        }
        // Colours and worn sprites the client lacks are sent as ones it has, a deliberate deviation (design §2, U260).
        o.writeByte(ClientProfile.hairColour(a.shownHairColour())).writeByte(ClientProfile.clothingColour(a.shownTopColour()))
                .writeByte(ClientProfile.clothingColour(a.shownTrouserColour())).writeByte(a.shownSkinColour(viewer));
        o.writeByte(fastrsc.server.view.ViewUpdater.combatLevel(world, a)).writeByte(a.skulled() ? 1 : 0);
    }

    /** Chat (type 1, with whom it speaks to, the line coded after its length), then damage (type 2), as 235's (:508-531). */
    @Override
    public void npcUpdates(Outbox o, Player viewer, List<Npc> chats, List<Mob.ChatLine> waited, List<Npc> damaged, List<Npc> projectiles) {
        int count = chats.size() + damaged.size();
        if (count == 0) {
            return;
        }
        int epoch = world.viewEpoch;
        // An update past the client's buffer goes on in another, a deliberate deviation (design §2, U258).
        PlayerUpdateFrame f = npcFrame;
        f.begin(o, layout.updateNpc(), viewer.profile.maxPacketLength());
        for (int i = 0, size = chats.size(); i < size; i++) {
            f.mark();
            Npc n = chats.get(i);
            Mob.ChatLine line = fastrsc.server.protocol.ViewGenerator.line(chats, waited, i);
            o.writeShort(viewer.profile.npcIndex(n.index)).writeByte(1);
            o.writeShort(line.recipient() == null ? -1 : line.recipient().index());
            if (line != n.chat) {
                // A line that waited for room over the viewer's mobs: a deliberate deviation (design §2, U256).
                if (layout.npcChatAsText()) {
                    text(o, line.message());
                } else {
                    layout.writeChat(o, line.message());
                }
            } else if (!npcChats.writeTo(o, n.index, epoch)) {
                int from = o.position();
                if (layout.npcChatAsText()) {
                    text(o, n.chat.message());
                } else {
                    layout.writeChat(o, n.chat.message());
                }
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
        f.end();
    }

    @Override
    public void sceneryBegin(Outbox o) {
        o.begin(layout.scenery());
    }

    @Override
    public void sceneryAdded(Outbox o, int id, int dx, int dy, int direction) {
        if (layout.maxScenery() < 0 || id <= layout.maxScenery()) {
            o.writeShort(id).writeByte(dx).writeByte(dy);
        }
    }

    @Override
    public void sceneryRemoved(Outbox o, int dx, int dy, int direction) {
        o.writeShort(60000).writeByte(dx).writeByte(dy);
    }

    @Override
    public void boundariesBegin(Outbox o) {
        o.begin(layout.boundaries());
    }

    @Override
    public void boundaryAdded(Outbox o, int id, int dx, int dy, int direction) {
        if (layout.maxBoundary() < 0 || id <= layout.maxBoundary()) {
            o.writeShort(id).writeByte(dx).writeByte(dy).writeByte(direction);
        }
    }

    /** Never sent, nor counted a change (GameStateUpdater.java:1186-1221). */
    @Override
    public boolean boundaryRemoved(Outbox o, int dx, int dy, int direction) {
        return false;
    }

    @Override
    public void itemsBegin(Outbox o) {
        o.begin(layout.groundItems());
    }

    /** Whether the generator writes an item of {@code id}: 38 and 69's skip one past 306 (Payload69Generator.java:357-360). */
    private boolean writes(int id) {
        return layout.maxItem() < 0 || (id & 0x7FFF) <= layout.maxItem();
    }

    @Override
    public void itemAdded(Outbox o, int id, int dx, int dy, boolean noted) {
        if (writes(id)) {
            o.writeShort(id).writeByte(dx).writeByte(dy);
        }
    }

    @Override
    public void itemRemoved(Outbox o, int id, int dx, int dy, boolean noted) {
        if (writes(id + 32768)) {
            o.writeShort(id + 32768).writeByte(dx).writeByte(dy);
        }
    }

    @Override
    public void itemOutOfRange(Outbox o, int id, int dx, int dy, boolean noted) {
        if (writes(id)) {
            o.writeByte(255).writeByte(dx).writeByte(dy);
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
        o.begin(layout.clearLocations());
    }

    @Override
    public void clear(Outbox o, int dx, int dy) {
        o.writeShort(dx).writeShort(dy);
    }

    @Override
    public void clearsEnd(Outbox o) {
        o.end();
    }
}
