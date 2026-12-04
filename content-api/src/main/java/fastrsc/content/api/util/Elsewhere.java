package fastrsc.content.api.util;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.server.persist.CharacterStore;
import java.util.List;
import java.util.function.Consumer;

/**
 * An account command whose target is online on another world of the deployment, in any realm (docs/account-changes.md
 * §4.9). Upstream is one world, where such a target is offline and takes the offline path's reply. Here it takes the
 * online path's: the change goes to the store, which tests upstream's rank rules on the stored values and tells the
 * world holding the target, whose player takes it with the lines upstream's online path gives the target; the staff
 * member's lines come once the change commits. A deliberate deviation (design §2, D-account-target-elsewhere).
 */
public final class Elsewhere {

    /** Told once, before the reply, when the change waits for the database (docs/account-changes.md §4.7). */
    public static final String OUT_OF_REACH = "The database is out of reach: the change is made when it answers.";

    private Elsewhere() {}

    /** Whether {@code name}'s player is online on another world of the deployment, as {@code staff}'s world sees it. */
    public static boolean online(Player staff, String name) {
        return staff.getWorld().engine().onlineElsewhere.test(DataConversions.usernameToHash(name));
    }

    /**
     * The account named {@code name}, its case aside, as {@code staff}'s world knows it: its name, former name and rank.
     * The name is read as its hash reads it, so {@code big_bob} is "big bob", as {@link #online} reads it.
     */
    public static fastrsc.server.social.Backbone.Account account(Player staff, String name) {
        return staff.getWorld().engine().account.apply(DataConversions.hashToUsername(DataConversions.usernameToHash(name)));
    }

    /**
     * The change {@code change}, then {@code then} on the game thread with its outcome once it commits; {@code staff} is
     * told {@link #OUT_OF_REACH} first when the change waits for the database.
     */
    public static void change(Player staff, CharacterStore.AccountChange change, Consumer<CharacterStore.ChangeOutcome> then) {
        staff.getWorld().engine().sql.change(change, () -> staff.message(OUT_OF_REACH), then);
    }

    /**
     * A staff command's change of the account {@code name}: {@code issuerGroup}'s rank test made on its stored rank,
     * {@code lines} told to the target where it plays.
     */
    public static CharacterStore.AccountChange command(Player staff, String name, Integer rank, Long banned,
            List<CharacterStore.FlagChange> keys, boolean kick, String action, Integer issuerGroup, boolean heldOnly, List<String> lines) {
        return new CharacterStore.AccountChange(name, rank, banned, keys, kick, staff.getUsername(), action, null,
                new CharacterStore.Command(issuerGroup, heldOnly, lines));
    }

    /**
     * {@code r}, parked with the world holding the target until its logout, its player told {@code lines} there, or made
     * now when no world holds it then; {@code then} on the game thread with what became of it. {@code staff} is told
     * {@link #OUT_OF_REACH} first when the rename waits for the database.
     */
    public static void rename(Player staff, CharacterStore.Rename r, List<String> lines, Consumer<CharacterStore.Renamed> then) {
        // The rename logs its own failure; its future is for a caller that waits on it.
        var _ = staff.getWorld().engine().sql.rename(r, CharacterStore.Renaming.park(lines, staff.getUsername()),
                () -> staff.message(OUT_OF_REACH), then);
    }

    /**
     * A mute's {@code lines} for the account {@code name}'s user's other characters, wherever a world holds them: the mute
     * is the user's, a deliberate deviation (design §2, D-user-state).
     */
    public static void tellOtherCharacters(Player staff, String name, List<String> lines) {
        if (lines.isEmpty()) {
            return;
        }
        var sql = staff.getWorld().engine().sql;
        sql.write(sql.store().tellOtherCharacters(name, lines), "a mute's lines to the user's other characters");
    }

    /** {@code ::ban} and {@code ::unban} ({@code banPlayer}, GameDatabase.java:464-482): {@code reply} once it is made. */
    public static void ban(Player staff, String name, long minutes, Consumer<String> reply) {
        ((fastrsc.content.api.database.WorldDatabase) staff.getWorld().getServer().getDatabase()).banElsewhere(name, staff, minutes, reply);
    }

    /** {@code Player.isDev} of a player of {@code group} (Player.java:1998-2000, :2014-2016). */
    public static boolean isDev(int group) {
        return group == 5 || group == 1 || group == 0;
    }
}
