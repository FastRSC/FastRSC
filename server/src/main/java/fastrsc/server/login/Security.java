package fastrsc.server.login;

import fastrsc.server.model.player.Player;

/**
 * The security settings' requests that reach the account's rows (SecuritySettingsHandler.java:26-174): a password change
 * and a recovery questions change go to the login executor as generic requests; the pending change's cancel and test,
 * and the contact details' test and change, reach the store where upstream reads it on the game thread. With
 * {@code account_recovery} off the questions and contact details are not kept, and each is answered as for an account
 * that has never set them (D-security-details-unkept).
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

    /**
     * CANCEL_RECOVERY_REQUEST (SecuritySettingsHandler.java:43-60): a pending change of recent days removed; none kept with
     * {@code account_recovery} off.
     */
    void cancelRecoveryChange(Player p);

    /**
     * CHANGE_RECOVERY_REQUEST's test (SecuritySettingsHandler.java:66-72): with no pending change, or one fourteen days old,
     * {@code screen}; else "You have pending recovery questions to get applied". None is kept with {@code account_recovery}
     * off.
     */
    void recoveryScreen(Player p, Runnable screen);

    /**
     * CHANGE_DETAILS_REQUEST's test (SecuritySettingsHandler.java:75-84): with no contact details, or details a day old,
     * {@code screen}; else "You have modified your details within 24 hours". None are kept with {@code account_recovery}
     * off.
     */
    void detailsScreen(Player p, Runnable screen);

    /** SET_DETAILS (SecuritySettingsHandler.java:111-172), once the flag's test has passed: the four lines as read. */
    void setDetails(Player p, String[] details);
}
