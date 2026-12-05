package fastrsc.server.persist;

/**
 * A new account: registered (CharacterCreateRequest.java:200-204, GameDatabase.java:354-400), or one the
 * test capability creates at its first login, as the reference's {@code auto_create_accounts} does
 * (reference GameDatabase.java:410-420). Stats at their minimum levels; the rest the players table's
 * defaults (core.sqlite:234-275) but for what is given here.
 *
 * @param password the stored password: a bcrypt hash, or plain for an auto-created account
 * @param lastLogin game-time seconds of the last login: 0 for a registered account, which has not
 *     logged in, so its first login places it and opens the appearance screen
 * @param level the starting level per skill; {@code xp} the experience for it
 */
public record NewCharacter(String username, String password, String creationIp, String lastIp, int groupId, int x, int y,
        long createdAt, long lastLogin, int[] level, int[] xp) {}
