package fastrsc.web.map;

import java.io.IOException;
import java.time.Duration;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Where the map's sessions are kept: the website's users, in its process ({@code fastrsc.web.WebSessions}), whose
 * sessions a provider's sign-in starts. Which users it takes is its own setting (staff's, or every one's), and so is how
 * long a session lasts: it keeps each session, by a hash of its token, from its sign-in to its logout, its expiry or its
 * revocation, so a session outlives the map service. Each call throws {@link IOException} when the store cannot be
 * reached or answers what it never should. Its methods may be called from any thread.
 */
public interface StaffLogins {

    /**
     * A session the API started, and the account it is of: whether it is sent the staff's view ({@link fastrsc.map.StaffScope}, and
     * then what of it its group's capabilities let it read, {@code reads}), and the names of the characters it owns,
     * which a session that is not staff's is sent in full; whether it is a View as session, which a staff member
     * started to use the website as this account, in a tab of their own ({@link StaffAuth#HEADER}); and whether its user
     * is banned now, whose session plays no character from the map (docs/2026-11-24-world-map.md §7.8).
     */
    record Login(
            String session,
            String username,
            int group,
            String groupName,
            boolean staff,
            List<String> characters,
            Reads reads,
            boolean viewAs,
            boolean banned) {

        public Login {
            reads = staff ? reads : Reads.NONE;
        }

        /** A session a sign-in started, of a user not banned. */
        public Login(String session, String username, int group, String groupName, boolean staff, List<String> characters, Reads reads) {
            this(session, username, group, groupName, staff, characters, reads, false, false);
        }
    }

    /**
     * What a staff session may read of the staff's view beyond the worlds' rows, by its group's capabilities
     * ({@code fastrsc.server.staff.StaffRules}): the public, global and clan lines ({@code logs_chat}), the private ones
     * ({@code see_private}), and each player's inventory and bank ({@code character}).
     */
    record Reads(boolean chat, boolean pms, boolean details) {

        /** None: a session that is not staff's. */
        public static final Reads NONE = new Reads(false, false, false);

        /** Every one. */
        public static final Reads ALL = new Reads(true, true, true);
    }

    /**
     * A session as the API answered for it: its account, and when it ends unless used again (epoch ms).
     *
     * @param login the account as it stands
     */
    record Live(Login login, long expiresMs) {}

    /** A session a sign-in started: the token the browser's cookie holds, which the API hands out at the sign-in alone. */
    record Started(String token, Live live) {}

    /**
     * The live session whose token is {@code token}, renewed by the asking; null when it has none: a token no login handed
     * out, or a session that expired, ended, or was revoked (its login unlinked, its user staff's when it was not or the
     * other way).
     */
    @Nullable
    Live resolve(String token) throws IOException;

    /** Ends the session whose token is {@code token}; a token no session has is left as it is. */
    void logout(String token) throws IOException;

    /**
     * How long, after the last answer for it, a session is held to that answer while these logins cannot be asked (one
     * answered for just before they could not be: {@link StaffAuth}): two minutes, since a change of group or an unlink
     * may reach the users behind them meanwhile. Logins whose sessions change only through the store they cannot reach
     * hold each to its end ({@link #UNTIL_ITS_END}).
     */
    default Duration heldWhileUnreachable() {
        return Duration.ofMinutes(2);
    }

    /** {@link #heldWhileUnreachable} of logins that hold a session to its end. */
    Duration UNTIL_ITS_END = Duration.ofMillis(Long.MAX_VALUE);
}
