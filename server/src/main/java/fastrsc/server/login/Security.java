package fastrsc.server.login;

import fastrsc.server.model.player.Player;

/**
 * The security settings' requests (SecuritySettingsHandler.java:26-174): a password change and a recovery questions
 * change go to the login executor as generic requests; the pending change's cancel and test, and the contact details'
 * test and change, are answered on the game thread. Recovery questions and contact details are not kept, so each is
 * answered as for an account that has never set them (D-security-details-unkept).
 */
public interface Security {

    /** {@code shouldAllowLogin(ip, true)} with its answer unread, as the security settings' handler calls it. */
    void loginAttempt(String ip);

    /**
     * CHANGE_PASS: {@code new PasswordChangeRequest(server, channel, player, oldPassword, newPassword)} added to the executor;
     * the request, which says when it has run.
     */
    GenericRequest changePassword(Player p, String oldPassword, String newPassword);

    /**
     * SET_RECOVERY: {@code new RecoveryChangeRequest(server, channel, player, questions, answers)} added to the executor; the
     * request, which says when it has run.
     */
    GenericRequest changeRecovery(Player p, String[] questions, String[] answers);

    /** CANCEL_RECOVERY_REQUEST (SecuritySettingsHandler.java:43-60): no pending change to remove. */
    void cancelRecoveryChange(Player p);

    /**
     * CHANGE_RECOVERY_REQUEST's test (SecuritySettingsHandler.java:66-72): with no pending change, {@code screen}.
     */
    void recoveryScreen(Player p, Runnable screen);

    /**
     * CHANGE_DETAILS_REQUEST's test (SecuritySettingsHandler.java:75-84): with no contact details, {@code screen}.
     */
    void detailsScreen(Player p, Runnable screen);

    /** SET_DETAILS (SecuritySettingsHandler.java:111-172), once the flag's test has passed: the four lines as read. */
    void setDetails(Player p, String[] details);
}
