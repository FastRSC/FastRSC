package fastrsc.server.model;

/**
 * What a player and an NPC share as upstream's {@code Mob} (model/entity/Mob.java): the tile, the
 * sprite and its update flags, the busy flag, following and the combat state. Timers are game-time
 * epoch ms, as upstream keeps them. Owned by the game thread.
 */
public abstract class Mob {

    public int x;
    public int y;
    /** The mob sprite: 0-7 facing, 8 and 9 fighting. */
    public int sprite;
    public boolean hasMoved;
    public boolean spriteChanged;
    public boolean teleporting;
    public boolean busy;
    /** {@code Entity.isRemoved}. */
    public boolean removed;
    /**
     * The world's count of moves into a region list when this mob last went to the end of its region's
     * ({@link Regions#moved}): the region's last-move order, as the hosted engine's feed carries it. Read by no game rule.
     */
    public long lastMove;
    /** {@code Mob.combatTimer}: game ms, 0 for never. */
    public long combatTimer;
    /** The content module's view of this mob, made the first time content reaches it. */
    public Object content;
    /** {@code Entity.attributes} (Entity.java:24): transient state core and content both set and read. */
    public final java.util.Map<String, Object> attributes = new java.util.HashMap<>();

    /** {@code Mob.following}, and its follow event while one runs. */
    public Mob following;
    public fastrsc.server.event.GameEvent followEvent;
    /** {@code Mob.endFollowRadius}: -1 for a follow that does not end on arrival. */
    public int endFollowRadius = -1;
    /**
     * Staff's possession (Mob.java:108-126): the mob possessed, its name as last taken, whether the moderator was told
     * its player left, the latest possession event and the automatic possession ({@code LAINEvent}); content makes the
     * events, the follow's reset ends them.
     */
    public Mob possessing;
    public String possessingUsername;
    public boolean knowsPossesseeLoggedOut;
    public fastrsc.server.event.GameEvent possessionEvent;
    public fastrsc.server.event.GameEvent lainEvent;

    /** {@code Mob.opponent} and its combat event while a fight runs. */
    public Mob opponent;
    public fastrsc.server.event.GameEvent combatEvent;
    /** {@code Mob.hitsMade}: rounds this mob has swung in the current fight. */
    public int hitsMade;
    /** {@code Mob.lastOpponent}. */
    public Mob lastOpponent;
    /** {@code Mob.lastCombatState}. */
    public CombatState combatState = CombatState.WAITING;
    /** {@code Mob.ranAwayTimer}: the tick of the last retreat, 0 for none (Mob.java:1137-1143). */
    public long ranAwayTimer;
    /** {@code Mob.lastMovementTime}: game ms of the last step taken with {@code want_custom_walking_speed} (Mob.java:43). */
    public long lastMovementTime;

    /**
     * {@code Mob.updatePosition}'s test (Mob.java:679-687): every step without {@code want_custom_walking_speed}; with it,
     * once {@code walking_tick} ms have passed since the last, which is then now.
     */
    public boolean stepDue(long now, boolean customWalkSpeed, int walkingTick) {
        if (customWalkSpeed && now < lastMovementTime + walkingTick) {
            return false;
        }
        lastMovementTime = now;
        return true;
    }
    /** {@code Mob.killType}. */
    public int killType;
    /** {@code Mob.poisonDamage}: the power the next poison event starts at. */
    public int poisonDamage;
    /** The {@code poisonEvent} attribute: the running poison event, null for none. */
    public fastrsc.server.event.GameEvent poisonEvent;
    /** {@code Mob.killed}: dying, until the respawn (an NPC) or "Reset Killed" (a player). */
    public boolean killed;
    /** {@code UpdateFlags.damage} has no damage this tick. */
    public static final int NO_DAMAGE = Integer.MIN_VALUE;
    /**
     * {@code UpdateFlags.damage}: the damage taken this tick, {@link #NO_DAMAGE} for none; reset at cleanup. It can be
     * below 0: {@code ::hp} raising the hits sets the difference as it is (Admins.java:1370), and the update writes it as
     * a byte (GameStateUpdater.java:804-811).
     */
    public int damageUpdate = NO_DAMAGE;
    /** {@code UpdateFlags.chatMessage}: this tick's chat line, null for none; a second replaces the first; reset at cleanup. */
    public ChatLine chat;
    /** {@code UpdateFlags.pluginChatMessage}: a plugin's {@code say} set the line; reset at cleanup. */
    public boolean pluginChat;
    /** {@code UpdateFlags.projectile}: the projectile this mob fired this tick, null for none; reset at cleanup. */
    public Projectile projectile;

    /**
     * {@code ChatMessage}: the line, who it is said to (null for public chat; a plugin's {@code say} and
     * {@code npcsay} name the other side), whether it was muted (tutorial island, a mute, baby mode), and whether
     * someone typed it. Only the world feed reads {@code typed}: it shows the public map a line the server or a plugin
     * says, and never one typed in public chat (ChatHandler.java:55-73), whoever's head it is over.
     */
    public record ChatLine(String message, Mob recipient, boolean muted, boolean typed) {

        /** A line typed in public chat, over the head of whoever said it or whatever a moderator possesses. */
        public static ChatLine typed(String message, Mob recipient, boolean muted) {
            return new ChatLine(message, recipient, muted, true);
        }

        /** A line the server or a plugin says for the mob: an NPC's, or a player's side of a dialogue. */
        public static ChatLine said(String message, Mob recipient) {
            return new ChatLine(message, recipient, false, false);
        }
    }

    /** {@code Projectile} as the mob that fired it keeps it: the victim, and the type (1 magic, 2 ranged). */
    public record Projectile(Mob victim, int type) {}

    /** {@code Entity.getIndex}: a player's server index (-1 out of the world), an NPC's index. */
    public abstract int index();

    /** {@code CombatState}. */
    public enum CombatState {
        WAITING, RUNNING, WON, LOST, ERROR
    }

    public abstract boolean isPlayer();

    /** {@code resetRange}: the shooting this mob does stops; an NPC's (Mob.java:878-883), a player's (Player.java:2679-2688). */
    public abstract void resetRange();

    public boolean isNpc() {
        return !isPlayer();
    }

    /** {@code Mob.inCombat}: an opponent and a sprite of 8 or 9 (Mob.java:1095-1097). */
    public boolean inCombat() {
        return opponent != null && (sprite == 8 || sprite == 9);
    }

    /** {@code Mob.isFollowing} (Mob.java:1107-1109). */
    public boolean isFollowing() {
        return followEvent != null && following != null;
    }

    /** {@code Mob.setSprite}: the flag only on a change. */
    public void setSprite(int s) {
        if (sprite != s) {
            spriteChanged = true;
            sprite = s;
        }
    }

    /** {@code Mob.face(x, y)} through {@code Formulae.getDirection} (Formulae.java:134-164). */
    public void face(int tx, int ty) {
        int dir = direction(x, y, tx, ty);
        if (dir != -1) {
            setSprite(dir);
        }
    }

    /** {@code Formulae.getDirection}: -1 for the mob's own tile. */
    public static int direction(int fromX, int fromY, int toX, int toY) {
        int deltaX = fromX - toX;
        int deltaY = fromY - toY;
        if (deltaX < 0) {
            return deltaY > 0 ? 1 : deltaY == 0 ? 2 : 3;
        } else if (deltaX > 0) {
            return deltaY < 0 ? 5 : deltaY == 0 ? 6 : 7;
        } else if (deltaY > 0) {
            return 0;
        } else if (deltaY < 0) {
            return 4;
        }
        return -1;
    }

    /** {@code Point.withinRange}: the truncated Euclidean distance (Point.java:210-217). */
    public static boolean withinRange(int x1, int y1, int x2, int y2, int radius) {
        int d = (int) Math.sqrt(Math.pow(x1 - x2, 2) + Math.pow(y1 - y2, 2));
        return d <= radius;
    }

    /**
     * {@code Entity.withinRange(entity, radius)}: within the radius on both axes (Entity.java:58-66), not
     * {@code Point.withinRange}'s distance, which a corner tile three or more away falls outside of.
     */
    public boolean withinRange(Mob other, int radius) {
        return Math.abs(x - other.x) <= radius && Math.abs(y - other.y) <= radius;
    }

    public boolean at(int tx, int ty) {
        return x == tx && y == ty;
    }
}
