package fastrsc.server.protocol;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;

/**
 * A family's encoding of the view updates (docs/protocol-layer.md §4.3), the bytes upstream's {@code GameStateUpdater}
 * puts in its structs for the viewer's client and its generator packs. The engine decides who and what is in view and
 * what changed; the generator writes each packet's frame into the viewer's outbox, its entries in the order the engine
 * gives them. One per world and family, for the game thread: an implementation may keep what it encoded for one viewer
 * for the next while the world's {@code viewEpoch} stands.
 *
 * <p>Offsets are the entity's tile less the viewer's. A mob's entries ({@link #kept}, {@link #moved}, {@link #turned},
 * {@link #removed}) go between a {@code playersBegin} or {@code npcsBegin} and {@link #mobsEnd}; a handler's between
 * its {@code begin} and {@link #handlerEnd}.
 */
public interface ViewGenerator {

    /** {@code sendAppearanceKeepalive} (GameStateUpdater.java:1255-1258): what the view is while the appearance screen is open. */
    void appearanceKeepalive(Outbox o);

    /** SEND_PLAYER_COORDS (GameStateUpdater.java:384-393): the viewer's tile and sprite, and how many it knew of. */
    void playersBegin(Outbox o, int x, int y, int sprite, int known);

    /** A player new to the view (GameStateUpdater.java:434-443); {@code viewer}'s, whose client may know it (:441-443). */
    void playerAdded(Outbox o, Player viewer, int index, int dx, int dy, int sprite);

    /** SEND_NPC_COORDS (GameStateUpdater.java:207): how many NPCs the viewer knew of, which a retro view does not send. */
    void npcsBegin(Outbox o, int known);

    /** An NPC new to the view (GameStateUpdater.java:262-276). */
    void npcAdded(Outbox o, int index, int dx, int dy, int sprite, int id);

    /** A known mob that has not moved or turned. */
    void kept(Outbox o);

    /** A known mob that took a step, facing {@code sprite}. */
    void moved(Outbox o, int sprite);

    /** A known mob that turned to {@code sprite} in place. */
    void turned(Outbox o, int sprite);

    /** A known mob the view drops. */
    void removed(Outbox o);

    void mobsEnd(Outbox o);

    /**
     * SEND_PLAYER_COORDS of a retro view (GameStateUpdater.java:306-382): the viewer's index, tile and sprite; then each
     * player shown, kept or new alike, by {@link #playerAdded}, and {@link #mobsEnd}. Only 38's view is retro.
     */
    default void retroPlayersBegin(Outbox o, int index, int x, int y, int sprite) {
        throw new fastrsc.server.Unreachable("only 38's profile has a retro view, and its generator writes a retro view's players");
    }

    /**
     * SEND_REMOVE_WORLD_PLAYER or SEND_REMOVE_WORLD_NPC (GameStateUpdater.java:283-285, :454-456): the first {@code count}
     * of {@code indices}, the mobs a retro view drops, sent before its positions.
     */
    default void mobsCleared(Outbox o, boolean npcs, int[] indices, int count) {
        throw new fastrsc.server.Unreachable("only 38's profile has a retro view, and its generator writes a retro view's clears");
    }

    /**
     * SEND_UPDATE_PLAYERS ({@code updatePlayerAppearances}, GameStateUpdater.java:580-704): the updates the viewer is
     * shown, at least one of the first five kinds, within the client's buffer ({@link PlayerUpdateFrame}). The
     * appearances that do not fit go into {@link PlayerUpdates#deferred}, but the {@link PlayerUpdates#pinned}.
     */
    void playerUpdates(Outbox o, Player viewer, PlayerUpdates u);

    /**
     * SEND_UPDATE_NPC ({@code updateNpcAppearances}, GameStateUpdater.java:460-578) of the known NPCs' chat, damage and
     * projectiles; nothing when the client is shown none of them. {@code waited} holds, by position in {@code chats}, a
     * line that waited for room over the viewer's mobs (U256), as {@link PlayerUpdates#chatLines} does.
     */
    void npcUpdates(Outbox o, Player viewer, List<Npc> chats, List<Mob.ChatLine> waited, List<Npc> damaged, List<Npc> projectiles);

    /** The line of NPC {@code chats}' entry {@code i}: one of {@code waited}, by position, or the NPC's own now. */
    static Mob.ChatLine line(List<Npc> chats, List<Mob.ChatLine> waited, int i) {
        Mob.ChatLine w = i < waited.size() ? waited.get(i) : null;
        return w != null ? w : chats.get(i).chat;
    }

    /** SEND_SCENERY_HANDLER (GameStateUpdater.java:1048-1108). */
    void sceneryBegin(Outbox o);

    void sceneryAdded(Outbox o, int id, int dx, int dy, int direction);

    /** A scenery the view drops within offset range. */
    void sceneryRemoved(Outbox o, int dx, int dy, int direction);

    /** SEND_BOUNDARY_HANDLER (GameStateUpdater.java:1173-1253). */
    void boundariesBegin(Outbox o);

    void boundaryAdded(Outbox o, int id, int dx, int dy, int direction);

    /** A boundary the view drops within offset range; whether the client is told, which makes the packet a change. */
    boolean boundaryRemoved(Outbox o, int dx, int dy, int direction);

    /** SEND_GROUND_ITEM_HANDLER (GameStateUpdater.java:1124-1171). */
    void itemsBegin(Outbox o);

    void itemAdded(Outbox o, int id, int dx, int dy, boolean noted);

    /** An item taken or hidden. */
    void itemRemoved(Outbox o, int id, int dx, int dy, boolean noted);

    /** An item the view drops out of grid range, within offset range; {@code id} is the item's, which no client is sent. */
    void itemOutOfRange(Outbox o, int id, int dx, int dy, boolean noted);

    /** A handler's end: sent when anything changed, else dropped (GameStateUpdater.java:1105-1107, :1168-1170, :1250-1252). */
    void handlerEnd(Outbox o, boolean changed);

    /** SEND_REMOVE_WORLD_ENTITY ({@code sendClearLocations}, GameStateUpdater.java:1260-1273). */
    void clearsBegin(Outbox o);

    void clear(Outbox o, int dx, int dy);

    void clearsEnd(Outbox o);

    /**
     * One viewer's player updates by kind, in upstream's lists' order (GameStateUpdater.java:580-704); the engine fills
     * them, cleared, for each viewer.
     */
    final class PlayerUpdates {
        public final List<Player> bubbles = new ArrayList<>();
        public final List<Player> chats = new ArrayList<>();
        /**
         * By position in {@link #chats}: a line its speaker said in an earlier tick, which waited for room over the
         * viewer's mobs (U256); null, or past the end, for the line the speaker says now.
         */
        public final List<Mob.ChatLine> chatLines = new ArrayList<>();
        public final List<Player> damages = new ArrayList<>();
        public final List<Mob> projectiles = new ArrayList<>();
        public final List<Player> appearances = new ArrayList<>();
        /** Those of {@link #appearances} the viewer is sent for the first time, the players new to its view. */
        public final List<Player> firstAppearances = new ArrayList<>();
        /** A party member's hits, the custom client's own (GameStateUpdater.java:1025-1034). */
        public final List<Player> hpUpdates = new ArrayList<>();
        /**
         * What the generator gives back: those of {@link #appearances} the client's buffer had no room for, in their
         * order, not sent, a deliberate deviation (design §2, U101). Once one does not fit, every later one but the
         * {@link #pinned} waits too.
         */
        public final List<Player> deferred = new ArrayList<>();

        public PlayerUpdates clear() {
            bubbles.clear();
            chats.clear();
            chatLines.clear();
            damages.clear();
            projectiles.clear();
            appearances.clear();
            firstAppearances.clear();
            hpUpdates.clear();
            deferred.clear();
            return this;
        }

        /** The line of {@link #chats}' entry {@code i}, if one that waited; else null. */
        public Mob.ChatLine waited(int i) {
            return i < chatLines.size() ? chatLines.get(i) : null;
        }

        /** The updates but the party hits. */
        public int count() {
            return bubbles.size() + chats.size() + damages.size() + projectiles.size() + appearances.size();
        }

        /**
         * The appearances never left for a later tick (design §2, U101): {@code viewer}'s own, which the client names
         * itself from, and the first appearance of a player that carries a chat line or a bubble this tick, which the
         * client would otherwise show with no name. Each goes in the tick, in a further packet if it must, as the
         * tick's events do.
         */
        public java.util.Set<Player> pinned(Player viewer) {
            java.util.Set<Player> carriers = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            carriers.addAll(chats);
            carriers.addAll(bubbles);
            java.util.Set<Player> out = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            out.add(viewer);
            for (Player a : firstAppearances) {
                if (carriers.contains(a)) {
                    out.add(a);
                }
            }
            return out;
        }
    }
}
