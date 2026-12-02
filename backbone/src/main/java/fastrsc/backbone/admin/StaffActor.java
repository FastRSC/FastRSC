package fastrsc.backbone.admin;

/**
 * The staff member a read is made for, as their website session stands now: the account a password login named (0 for a
 * provider's login), the user, the name it is shown by, the user's group, the session's id, the address the request
 * came from, and the provider whose sign-in started the session (null for a password's) and when. Only {@link Accounts#staffActor} makes one, from a live session,
 * so a read's issuer is always a session's account and never a name the caller chose.
 */
public final class StaffActor {

    private final long accountId;
    private final long userId;
    private final String name;
    private final int group;
    private final String session;
    private final String peer;
    private final String provider;
    private final long signedInMs;

    StaffActor(long accountId, long userId, String name, int group, String session, String peer) {
        this(accountId, userId, name, group, session, peer, null, 0);
    }

    StaffActor(long accountId, long userId, String name, int group, String session, String peer, String provider, long signedInMs) {
        this.accountId = accountId;
        this.userId = userId;
        this.name = name;
        this.group = group;
        this.session = session;
        this.peer = peer;
        this.provider = provider;
        this.signedInMs = signedInMs;
    }

    /** The account a password login named; 0 for a session a provider's login started. */
    public long accountId() {
        return accountId;
    }

    /** The account's id as a staff row's issuer: null for none. */
    public Long issuerAccount() {
        return accountId == 0 ? null : accountId;
    }

    public long userId() {
        return userId;
    }

    public String name() {
        return name;
    }

    public int group() {
        return group;
    }

    /** The world map session's id, as its staff rows name it. */
    public String session() {
        return session;
    }

    /** The address the request came from. */
    public String peer() {
        return peer;
    }

    /** The provider whose sign-in started the session; null for a password login's. */
    public String provider() {
        return provider;
    }

    /** When the session's sign-in was, epoch ms. */
    public long signedInMs() {
        return signedInMs;
    }

    @Override
    public String toString() {
        return name + " (group " + group + ", session " + session + ")";
    }
}
