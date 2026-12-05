package fastrsc.content.api.util;

import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.persist.StaffIndex;
import java.util.function.Consumer;

/**
 * A staff command's write to a stored character, which upstream makes to any character its one world does not hold
 * (Event.java:439-446, Admins.java:1738-1754). In a deployment another world may hold it, and that world's next save
 * would write its own play over the change, so the store makes the write only while no world holds the character, under
 * its session's lock, and refuses it otherwise, this world's own claim whose player has not joined yet among them, on a
 * world on its own too; a target the staff member's world sees online on another world takes the command's own not-found
 * line at once, and a write the store refused takes it once answered.
 * A deliberate deviation (design §2, D-stored-writes-held).
 */
public final class StoredWrites {

    private StoredWrites() {}

    /** Whether {@code name}'s character is online on another world, as {@code staff}'s world sees it: not here to write. */
    public static boolean heldElsewhere(Player staff, String name) {
        return Elsewhere.online(staff, name);
    }

    /**
     * Whether the store refused a removal from {@code name}'s stored character the running plugin asked for, a world
     * having taken the character since {@link #heldElsewhere} looked; once every one is answered.
     */
    public static boolean removalsRefused(Player staff, String name) {
        fastrsc.content.api.database.WorldDatabase db = (fastrsc.content.api.database.WorldDatabase) staff.getWorld().getServer().getDatabase();
        int id = db.playerIdFromUsername(name);
        return id != -1 && db.settled(id);
    }

    /** What became of a write. */
    public enum Written {
        WRITTEN,
        /** Refused: a world held the character. */
        HELD,
        /** The store failed, as upstream's statement would throw. */
        FAILED
    }

    /**
     * {@code updatePlayerLocation} (GameDatabase.java:1141-1143) of the character {@code playerId}: {@code then} on the
     * game thread once the store has answered.
     */
    public static void move(Player staff, int playerId, Point to, Consumer<Written> then) {
        fastrsc.server.model.GameWorld engine = staff.getWorld().engine();
        StaffIndex.Entry e = engine.staffIndex.byId(playerId);
        if (e == null) {
            then.accept(Written.WRITTEN);
            return;
        }
        engine.sql.writeAnswered(engine.sql.store().moveCharacter(e.username, e.id, to.getX(), to.getY()), failure -> {
            if (failure != null && !(failure instanceof fastrsc.server.persist.SessionHeld)) {
                engine.log("could not write a moved character: " + failure);
            }
            then.accept(failure == null ? Written.WRITTEN : failure instanceof fastrsc.server.persist.SessionHeld ? Written.HELD : Written.FAILED);
        });
    }
}
