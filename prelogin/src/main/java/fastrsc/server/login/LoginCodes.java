package fastrsc.server.login;

/** The login's answers ({@code LoginResponse}, LoginResponse.java) and the codes the clients of 204 and below are sent. */
public final class LoginCodes {

    private LoginCodes() {}

    public static final int RECONNECT_SUCCESSFUL = 1;
    public static final int INVALID_CREDENTIALS = 3;
    public static final int ACCOUNT_LOGGEDIN = 4;
    public static final int CLIENT_UPDATED = 5;
    public static final int IP_IN_USE = 6;
    public static final int LOGIN_ATTEMPTS_EXCEEDED = 7;
    public static final int SERVER_REJECT = 8;
    public static final int USERNAME_ALREADY_IN_USE = 10;
    public static final int ACCOUNT_TEMP_DISABLED = 11;
    public static final int ACCOUNT_PERM_DISABLED = 12;
    public static final int WORLD_IS_FULL = 14;
    public static final int NEED_MEMBERS_ACCOUNT = 15;
    public static final int LOGINSERVER_OFFLINE = 16;
    public static final int WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS = 24;
    /** {@code RegisterLoginResponse.REGISTER_SUCCESSFUL}, which no login is answered. */
    public static final int REGISTER_SUCCESSFUL = 2;
    /** {@code RegisterLoginResponse.UNSUCCESSFUL}, also what a login of 93 to 204 is sent for a code it does not know. */
    public static final int REGISTER_UNSUCCESSFUL = 100;
    /** By group id (LoginResponse.java:53). */
    private static final int[] LOGIN_SUCCESSFUL = {87, 86, 83, 82, 89, 89, 88, 88, 85, 84, 64, 89};

    /**
     * The code a client of {@code version} is sent for {@code response}: past 204 the code itself, else {@link #legacy}
     * or {@link #retro} (LoginRequest.java:133-135).
     */
    public static int forVersion(int version, int response) {
        return version > 204 ? response : version < 93 ? retro(response) : legacy(response);
    }

    /**
     * {@code RegisterLoginResponse.translateNewToOld} for a login of 93 or above (RegisterLoginResponse.java:29-80, :119): a
     * success 0, the codes these clients know as they are, any other 100.
     */
    public static int legacy(int response) {
        for (int success : LOGIN_SUCCESSFUL) {
            if (response == success) {
                return 0;
            }
        }
        return switch (response) {
            case -1, RECONNECT_SUCCESSFUL, INVALID_CREDENTIALS, ACCOUNT_LOGGEDIN, CLIENT_UPDATED, IP_IN_USE, LOGIN_ATTEMPTS_EXCEEDED,
                    ACCOUNT_TEMP_DISABLED, ACCOUNT_PERM_DISABLED, WORLD_IS_FULL, NEED_MEMBERS_ACCOUNT -> response;
            default -> REGISTER_UNSUCCESSFUL;
        };
    }

    /**
     * {@code translateNewToOld} for a login below 93 (RegisterLoginResponse.java:81-119): a success or a reconnect 0, the
     * codes these clients know as theirs (a taken name 4, a full world 2), any other 100.
     */
    public static int retro(int response) {
        for (int success : LOGIN_SUCCESSFUL) {
            if (response == success) {
                return 0;
            }
        }
        return switch (response) {
            case RECONNECT_SUCCESSFUL, REGISTER_SUCCESSFUL -> 0;
            case CLIENT_UPDATED -> CLIENT_UPDATED;
            case INVALID_CREDENTIALS -> INVALID_CREDENTIALS;
            case ACCOUNT_LOGGEDIN, IP_IN_USE, USERNAME_ALREADY_IN_USE -> ACCOUNT_LOGGEDIN;
            case WORLD_IS_FULL -> 2;
            default -> REGISTER_UNSUCCESSFUL;
        };
    }
}
