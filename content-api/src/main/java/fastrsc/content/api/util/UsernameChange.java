package fastrsc.content.api.util;

import fastrsc.content.api.Server;
import fastrsc.content.api.database.struct.UsernameChangeType;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.util.rsc.DataConversions;

/**
 * Upstream's {@code UsernameChange} (util/UsernameChange.java): a rename, which does nothing while the character named
 * {@code formerName} is online and not logging out (:35-41); else the socials of the players online here, the store's
 * rename and former-name rows, and the word to whoever asked (:43-81).
 */
public class UsernameChange {

    private final Player commandUser;
    private final int targetPlayerDatabaseId;
    private final String formerFormerName;
    private final String formerName;
    private final String newUsername;
    private final UsernameChangeType changeType;
    private final String reason;

    /** UsernameChange.java:23-32. */
    public UsernameChange(Player commandUser, Server server, int targetPlayerDatabaseId, String formerFormerName, String formerName,
            String newUsername, UsernameChangeType changeType, String reason) {
        this.commandUser = commandUser;
        this.targetPlayerDatabaseId = targetPlayerDatabaseId;
        this.formerFormerName = formerFormerName;
        this.formerName = formerName;
        this.newUsername = newUsername;
        this.changeType = changeType;
        this.reason = reason;
    }

    /**
     * UsernameChange.java:34-82. Upstream's statements run on the plugin thread before its line to the command user, and
     * the command's own line follows (:76-81, Moderator.java:479-480, :648-650): a plugin waits for the store's answer,
     * or until the store waits out an outage for it, after which the rename's line comes once it is made, and a failure
     * is upstream's statement's, a {@code GameDatabaseException} (MySqlGameDatabase.java:219-220, :2848-2851). A rename
     * run after a logout's save (Logins) waits for nothing.
     */
    public void doChangeUsername() {
        if (commandUser == null) {
            throw new fastrsc.server.Unreachable("every rename is a staff command's, with its command user (Moderator.java:440, :471, :607, :639)");
        }
        fastrsc.content.api.model.world.World world = commandUser.getWorld();
        Player shouldBeOffline = world.getPlayer(DataConversions.usernameToHash(formerName));
        if (shouldBeOffline != null && !shouldBeOffline.isUnregistering()) {
            world.log(formerName + " name change attempted to process while still online, aborted.");
            return;
        }
        world.log("Processing name change for " + formerName + " to " + newUsername);
        fastrsc.server.model.GameWorld engine = world.engine();
        fastrsc.server.persist.CharacterStore.Rename r = rename(targetPlayerDatabaseId, formerFormerName, formerName, newUsername,
                changeType, engine.wallTime() / 1000, commandUser.getUsername(), reason);
        // The store makes it only where upstream's would: for this world's player logging out, or a player no world holds,
        // a player online on another world being online (:37-41). The socials and the word once it is made.
        long hash = DataConversions.usernameToHash(formerName);
        fastrsc.server.persist.CharacterStore.Renaming how = shouldBeOffline != null
                ? fastrsc.server.persist.CharacterStore.Renaming.atLogout(engine.sql.store().epochOf(hash))
                : fastrsc.server.persist.CharacterStore.Renaming.offline();
        java.util.concurrent.atomic.AtomicBoolean outOfReach = new java.util.concurrent.atomic.AtomicBoolean();
        java.util.concurrent.CompletableFuture<Void> answered = engine.sql.rename(r, how, () -> outOfReach.set(true), o -> {
            switch (o) {
                case MADE -> {
                    renamedHere(engine, r);
                    commandUser.message("@red@" + formerName + "@whi@ was successfully renamed to @cya@" + newUsername);
                }
                case PARKED -> world.log(formerName + " name change parked with the world " + formerName + " plays on now.");
                case HELD -> world.log(formerName + " name change attempted to process while still online, aborted.");
                default -> world.log(formerName + " name change not made: " + o);
            }
        });
        fastrsc.content.runtime.Script script = fastrsc.content.runtime.Script.running();
        if (script == null) {
            return;
        }
        while (!answered.isDone() && !outOfReach.get()) {
            script.pause(1);
        }
        if (answered.isCompletedExceptionally()) {
            throw new fastrsc.content.api.database.GameDatabaseException(UsernameChange.class,
                    String.valueOf(answered.exceptionNow().getMessage()));
        }
    }

    /**
     * The store's rename of {@code formerName}: MySqlGameDatabase.java:192-208's former name the account and its friend
     * entries keep, and its ignore entries' former hash, by the kind of change.
     */
    public static fastrsc.server.persist.CharacterStore.Rename rename(int characterId, String formerFormerName, String formerName,
            String newUsername, UsernameChangeType changeType, long timeSec, String whoChanged, String reason) {
        String kept;
        long keptHash;
        switch (changeType) {
            case VOLUNTARY -> {
                kept = formerName;
                keptHash = DataConversions.usernameToHash(formerName);
            }
            case RELEASED -> {
                kept = "$" + formerName;
                keptHash = DataConversions.usernameToHash(formerName);
            }
            case REMOVE_FORMER_NAME -> {
                kept = "";
                keptHash = 0;
            }
            default -> {
                kept = formerFormerName;
                keptHash = DataConversions.usernameToHash(formerFormerName);
            }
        }
        return new fastrsc.server.persist.CharacterStore.Rename(characterId, formerName, newUsername, kept, keptHash, changeType.id(),
                timeSec, whoChanged, reason);
    }

    /** {@code r}'s part beyond the store on this world (UsernameChange.java:46-73): its players' socials and its indexes. */
    public static void renamedHere(fastrsc.server.model.GameWorld engine, fastrsc.server.persist.CharacterStore.Rename r) {
        engine.nameChanged.renamed(r.oldName(), r.newName(), r.formerName(), r.changeType() == UsernameChangeType.RELEASED.id());
        engine.staffIndex.renamed(r.characterId(), r.newName());
    }
}
