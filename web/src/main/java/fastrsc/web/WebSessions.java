package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.server.staff.StaffRules.Capability;
import fastrsc.web.map.StaffLogins;
import java.io.IOException;
import java.time.Duration;
import org.jspecify.annotations.Nullable;

/**
 * The website's logins and sessions in its own process, every account's (any group, a banned one too, whose session is
 * a player's with no staff capability; staff alone if the operator turns {@code admin.map_player_logins} off): the admin module's sessions ({@link Accounts#mapLogin},
 * {@link Accounts#mapResolve}, {@link Accounts#mapLogoutByToken}, rows of {@code website_sessions}), as the admin API
 * serves them over HTTP to a map on its own. What a session may see is its group's staff capabilities ({@code
 * StaffRules}) and its own characters, never whether it may log in. A session is revoked, or loses its staff view, only
 * by a write to the database these read (a ban, a password change, a change of group, a logout), so while the database cannot be reached
 * none can have been, and the map holds each session it answered for just before to its end ({@link
 * StaffLogins#UNTIL_ITS_END}).
 */
final class WebSessions implements StaffLogins {

    private final Backend backend;
    private final Accounts.MapPolicy policy;

    WebSessions(Backend backend, Accounts.MapPolicy policy) {
        this.backend = backend;
        this.policy = policy;
    }

    @Override
    public @Nullable Started login(String name, String password, String peer, String userAgent) throws IOException {
        Accounts.MapSession s;
        try {
            s = backend.call(op -> op.accounts().mapLogin(name, password, peer, userAgent, policy));
        } catch (Accounts.Refused e) {
            if (e.kind() == Accounts.Refusal.DENIED) {
                return null;
            }
            throw new IOException("the login was refused: " + e.getMessage(), e);
        } catch (RuntimeException e) {
            throw failed(e);
        }
        return new Started(s.token(), live(s));
    }

    /**
     * A session of the user {@code user}'s provider login {@code login}, which a grant has just proved; null when the
     * logins refuse it (the login no longer the user's, or staff alone signing in).
     */
    @Nullable
    Started startUser(long user, long login, String peer, String userAgent) {
        Accounts.MapSession s;
        try {
            s = backend.call(op -> op.accounts().userLogin(user, login, peer, userAgent, policy));
        } catch (Accounts.Refused e) {
            return null;
        }
        return new Started(s.token(), live(s));
    }

    @Override
    public @Nullable Live resolve(String token) throws IOException {
        Accounts.MapSession s;
        try {
            s = backend.call(op -> op.accounts().mapResolve(token, policy));
        } catch (RuntimeException e) {
            throw failed(e);
        }
        return s == null ? null : live(s);
    }

    @Override
    public void logout(String token) throws IOException {
        try {
            backend.call(op -> op.accounts().mapLogoutByToken(token, "logout"));
        } catch (RuntimeException e) {
            throw failed(e);
        }
    }

    @Override
    public Duration heldWhileUnreachable() {
        return UNTIL_ITS_END;
    }

    /**
     * A call that failed, as {@link StaffLogins} reports one: the database out of reach, or any other failure, which the
     * map answers as one it cannot tell (a login 503, a session held or unchecked, a logout offered again).
     */
    private static IOException failed(RuntimeException e) {
        return new IOException(e.getMessage(), e);
    }

    /**
     * {@code s} as the map holds it: sent the staff's view while its group holds {@link Capability#WORLDS}, and of it
     * what its other capabilities let it read.
     */
    static Live live(Accounts.MapSession s) {
        java.util.Set<Capability> held = s.capabilities();
        StaffLogins.Reads reads = new StaffLogins.Reads(
                held.contains(Capability.LOGS_CHAT), held.contains(Capability.SEE_PRIVATE), held.contains(Capability.CHARACTER));
        return new Live(
                new Login(s.id(), s.username(), s.group(), s.groupName(), s.staff() && held.contains(Capability.WORLDS),
                        s.characters(), reads),
                s.expiresMs());
    }
}
