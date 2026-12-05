package fastrsc.server.login;

import fastrsc.server.model.player.Player;

/**
 * One of the login executor's generic requests (LoginExecutor.java:49-63), which upstream runs on its login thread in
 * each pass after the saves and before the logins: a bank PIN's check or change. A script asks for one and waits until
 * {@link #processed()}, a tick at a time, as {@code Functions} polls {@code isProcessed()} (Functions.java:887-889,
 * :980-982); what the request decides is on the player by then (its messages, its cache, its {@code bankpin} attribute).
 */
public abstract sealed class GenericRequest implements Laned permits GenericRequest.BankPinVerify, GenericRequest.BankPinChange,
        GenericRequest.PasswordChange, GenericRequest.RecoveryChange, GenericRequest.RecoveryAttempt {

    final Player player;
    final long arrival;
    private boolean processed;

    GenericRequest(Player player, long arrival) {
        this.player = player;
        this.arrival = arrival;
    }

    /** {@code LoginExecutorProcess.isProcessed}: the request has run. */
    public boolean processed() {
        return processed;
    }

    void markProcessed() {
        processed = true;
    }

    /** The executor's sort key before its shuffle (reference LoginExecutor.java:224-238): "" but for a recovery attempt. */
    String orderKey() {
        return "";
    }

    /** {@code BankPinVerifyRequest}: the PIN entered against the one the cache keeps. */
    static final class BankPinVerify extends GenericRequest {
        final String pin;

        BankPinVerify(Player player, String pin, long arrival) {
            super(player, arrival);
            this.pin = pin;
        }
    }

    /** {@code BankPinChangeRequest}: a PIN set (no old one), changed (both) or removed (no new one). */
    static final class BankPinChange extends GenericRequest {
        final String oldPin;
        final String newPin;

        BankPinChange(Player player, String oldPin, String newPin, long arrival) {
            super(player, arrival);
            this.oldPin = oldPin;
            this.newPin = newPin;
        }
    }

    /** {@code PasswordChangeRequest}: the current password, then the new one. */
    static final class PasswordChange extends GenericRequest {
        final String oldPassword;
        final String newPassword;

        PasswordChange(Player player, String oldPassword, String newPassword, long arrival) {
            super(player, arrival);
            this.oldPassword = oldPassword;
            this.newPassword = newPassword;
        }
    }

    /** {@code RecoveryChangeRequest}: five questions and their answers as the packet carried them. */
    static final class RecoveryChange extends GenericRequest {
        final String[] questions;
        final String[] answers;

        RecoveryChange(Player player, String[] questions, String[] answers, long arrival) {
            super(player, arrival);
            this.questions = questions.clone();
            this.answers = answers.clone();
        }
    }

    /**
     * {@code RecoveryAttemptRequest} from a connection with no player (LoginPacketHandler.java:953-966): the account, the
     * old and the new password, the five answers.
     */
    static final class RecoveryAttempt extends GenericRequest {
        final Session session;
        final String username;
        final String oldPassword;
        final String newPassword;
        final String[] answers;

        RecoveryAttempt(Session session, String username, String oldPassword, String newPassword, String[] answers, long arrival) {
            super(null, arrival);
            this.session = session;
            this.username = username;
            this.oldPassword = oldPassword;
            this.newPassword = newPassword;
            this.answers = answers.clone();
        }

        @Override
        String orderKey() {
            return username;
        }
    }
}
