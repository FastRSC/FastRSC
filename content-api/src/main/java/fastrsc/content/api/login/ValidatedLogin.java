package fastrsc.content.api.login;

/**
 * Upstream's {@code ValidatedLogin} (com/openrsc/server/login/ValidatedLogin.java), kept for the signature of
 * {@code ::simlogin}; none is ever made ({@link LoginRequest}).
 */
public final class ValidatedLogin {

    private ValidatedLogin() {}

    public int responseCode;
}
