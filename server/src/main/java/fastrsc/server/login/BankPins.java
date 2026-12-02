package fastrsc.server.login;

import fastrsc.server.model.player.Player;

/**
 * The login executor's bank PIN requests, which content's {@code Functions} asks for (Functions.java:868-985) and
 * waits on a tick at a time until {@link GenericRequest#processed()}: in each pass after the saves and before the
 * logins, the bcrypt off the game thread live and at the tick boundary in lockstep.
 */
public interface BankPins {

    /** {@code new BankPinVerifyRequest(server, player, pin)} added to the executor. */
    GenericRequest verifyBankPin(Player p, String pin);

    /** {@code new BankPinChangeRequest(server, player, oldPin, newPin)} added to the executor. */
    GenericRequest changeBankPin(Player p, String oldPin, String newPin);
}
