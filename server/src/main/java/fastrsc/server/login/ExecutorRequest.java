package fastrsc.server.login;

/**
 * What the login executor takes from a connection with no player yet: a login or a registration, which
 * share its queue and its per-tick cap (reference LoginExecutor.java:61-68).
 */
public sealed interface ExecutorRequest extends Laned permits LoginRequest, RegisterRequest, AuthenticRegisterRequest {

    Session session();

    long arrival();

    /** The batch's sort key ahead of the arrival: the username (reference LoginExecutor.java:206-220). */
    String orderKey();
}
