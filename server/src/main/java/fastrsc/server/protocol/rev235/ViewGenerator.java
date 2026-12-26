package fastrsc.server.protocol.rev235;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Encoded;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.PlayerUpdateFrame;
import fastrsc.server.view.ViewUpdater;
import java.util.List;

/**
 * The view updates as {@code GameStateUpdater} builds them for a 235 client and {@code Payload235Generator} packs them
 * (generators/impl/Payload235Generator.java): 5-bit mob offsets (GameStateUpdater.java:269-271, :437-439), enciphered
 * chat, the authentic appearance layout, no NPC projectiles, scenery without directions, no boundary removals, no
 * noted byte. Its player updates send every appearance first (design §2, U103), then upstream's grouping by type
 * (catalogue P3 and P5 in docs/authentic-replays.md §8). An appearance's tail and a chat entry are each the same for
 * every viewer, or for every staff and every other viewer, so each is encoded once an epoch.
 */
public final class ViewGenerator implements fastrsc.server.protocol.ViewGenerator {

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
    /** Per player: the username zero-quoted, twice. */
    private final Encoded names = new Encoded();
    /** Per player: the appearance after its usernames. */
    private final Encoded tails = new Encoded();
    private final Encoded chats = new Encoded();
    private final Encoded staffChats = new Encoded();
    private final Encoded npcChats = new Encoded();
    private final PlayerUpdateFrame frame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame npcFrame = new PlayerUpdateFrame();
    private final PlayerUpdateFrame.AppearanceWriter appearanceWriter = this::appearance;

    public ViewGenerator(GameWorld world) {
        this.world = world;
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
        o.writeBits(index, 11).writeBits(offset(dx), 5).writeBits(offset(dy), 5).writeBits(sprite, 4);
    }

    @Override
    public void npcsBegin(Outbox o, int known) {
        o.begin(79);
        o.startBits();
        o.writeBits(known, 8);
    }

    @Override
    public void npcAdded(Outbox o, int index, int dx, int dy, int sprite, int id) {
        o.writeBits(index, 12).writeBits(offset(dx), 5).writeBits(offset(dy), 5).writeBits(sprite, 4).writeBits(id, 10);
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
     * 234 ({@code issuePlayerAppearanceUpdatePacket}, GameStateUpdater.java:677-1043). The count is every update in the
     * packet, a muted line a non-staff viewer is never sent included (:799). Chat is enciphered, with the sender's
     * authentic icon but for quest chat. Each appearance carries the viewer's appearance id, not its player's (:844,
     * catalogue P4), its username twice, each worn sprite a byte ({@code writeAppearanceByte}, PacketBuilder.java:326-333,
     * which lets every byte through at 235's limit of 229), and no clan, state or icon after the skull. No party hits.
     *
     * <p>Every appearance goes before every other update, as Jagex's server sent them, a deliberate deviation (design §2, U103),
     * so a player who comes into view as it speaks is named on a 235 client, which names a speaker from its appearance
     * (docs/real-client.md §4.2). The other updates keep their grouping by type after them (catalogue P3). The packet
     * stays within the client's 5,000 bytes, and the appearances past it wait for a later tick,
     * a deliberate deviation (design §2, U101). Every second name is whole, a deliberate deviation (design §2, U102).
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
        f.begin(o, 234, viewer.profile.maxPacketLength());
        f.appearances(viewer, u, epoch, f.eventsLength(), appearanceWriter);
        f.appendEvents();
        f.end();
    }

    /** An appearance entry (GameStateUpdater.java:831-1023). */
    private void appearance(Outbox o, Player viewer, Player a, int epoch) {
        o.writeShort(a.index).writeByte(5).writeShort(viewer.appearanceId);
        if (!names.writeTo(o, a.index, epoch)) {
            int from = o.position();
            o.writeZeroQuoted(a.username);
            o.writeZeroQuoted(a.username);
            names.keep(o, from, a.index, epoch);
        }
        if (!tails.writeTo(o, a.index, epoch)) {
            int from = o.position();
            tail(o, a, viewer.profile);
            tails.keep(o, from, a.index, epoch);
        }
    }

    /**
     * A chat entry (GameStateUpdater.java:722-802): muted chat is shown staff with "(Muted) " before it as public or
     * quest chat, and is nobody else's.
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
            o.writeShort(s.index).writeByte(type);
            if (type != 6) {
                o.writeByte(ViewUpdater.iconAuthentic(s));
            }
            o.write(ChatCipher.encode(message));
        }
    }

    /** The appearance after the usernames (GameStateUpdater.java:846-1023). */
    private void tail(Outbox o, Player a, ClientProfile viewer) {
        boolean invisible = a.cacheBool("invisible", false);
        boolean invulnerable = a.cacheBool("invulnerable", false);
        int[] worn = a.wornItems;
        if (a.possessing != null) {
            // GameStateUpdater.java:863-870: a moderator possessing a mob shows no sprites of its own.
            o.writeByte(0);
        } else if (invisible || invulnerable) {
            // GameStateUpdater.java:871-974: shadow boots unless the player wears boots, a shield only while
            // invulnerable, gloves with a weapon, and dark robes over an invisible body while only invulnerable.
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
        o.writeByte(ViewUpdater.combatLevel(world, a)).writeByte(a.skulled() ? 1 : 0);
    }

    /**
     * Chat (type 1, with whom it speaks to, the line enciphered), then damage (type 2, the hits read as the packet is
     * written); chat before damage stays upstream's grouping (catalogue P5). Projectiles are the custom client's.
     */
    @Override
    public void npcUpdates(Outbox o, Player viewer, List<Npc> chats, List<Mob.ChatLine> waited, List<Npc> damaged, List<Npc> projectiles) {
        int count = chats.size() + damaged.size();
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
                o.write(ChatCipher.encode(line.message()));
            } else if (!npcChats.writeTo(o, n.index, epoch)) {
                int from = o.position();
                o.write(ChatCipher.encode(n.chat.message()));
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
        o.begin(48);
    }

    /** No direction (Payload235Generator.java:646-653). */
    @Override
    public void sceneryAdded(Outbox o, int id, int dx, int dy, int direction) {
        o.writeShort(id).writeByte(dx).writeByte(dy);
    }

    @Override
    public void sceneryRemoved(Outbox o, int dx, int dy, int direction) {
        o.writeShort(60000).writeByte(dx).writeByte(dy);
    }

    @Override
    public void boundariesBegin(Outbox o) {
        o.begin(91);
    }

    /** Payload235Generator.java:655-663. */
    @Override
    public void boundaryAdded(Outbox o, int id, int dx, int dy, int direction) {
        o.writeShort(id).writeByte(dx).writeByte(dy).writeByte(direction);
    }

    /** Never sent, nor counted a change (GameStateUpdater.java:1186-1221, catalogue P1). */
    @Override
    public boolean boundaryRemoved(Outbox o, int dx, int dy, int direction) {
        return false;
    }

    @Override
    public void itemsBegin(Outbox o) {
        o.begin(99);
    }

    /** No noted byte (Payload235Generator.java:665-676). */
    @Override
    public void itemAdded(Outbox o, int id, int dx, int dy, boolean noted) {
        o.writeShort(id).writeByte(dx).writeByte(dy);
    }

    @Override
    public void itemRemoved(Outbox o, int id, int dx, int dy, boolean noted) {
        o.writeShort(id + 32768).writeByte(dx).writeByte(dy);
    }

    @Override
    public void itemOutOfRange(Outbox o, int id, int dx, int dy, boolean noted) {
        o.writeByte(255).writeByte(dx).writeByte(dy);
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

    @Override
    public void clear(Outbox o, int dx, int dy) {
        o.writeShort(dx).writeShort(dy);
    }

    @Override
    public void clearsEnd(Outbox o) {
        o.end();
    }
}
