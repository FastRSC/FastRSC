package fastrsc.server.protocol;

/** What upstream's parsers read beyond the packet: the player's state at parse time, the world's flags, the RSA key. */
public interface ParseContext {

    /** {@code player.isLoggedIn()}: opcodes 4 and 8 (PayloadCustomParser.java:312-325). */
    boolean loggedIn();

    /** A duel decline is possible: opcode 197 (PayloadCustomParser.java:326-334). */
    boolean duelDeclinable();

    /** {@code WANT_BANK_NOTES}. */
    boolean wantBankNotes();

    /** {@code WANT_DROP_X}. */
    boolean wantDropX();

    /** {@code WANT_EQUIPMENT_TAB}. */
    boolean wantEquipmentTab();

    /** {@code Crypto.decryptRSA} over the login pair: the authentic security blocks. */
    byte[] decryptRsa(byte[] block);

    /**
     * The player may ask for this security change now, CHANGE_PASS or SET_RECOVERY (D-change-password-rate): when not, an
     * authentic client's RSA blocks are read past undeciphered, as the handler refuses the packet anyway.
     */
    default boolean securityChangeAllowed(Inbound.Op op) {
        return true;
    }

    /**
     * {@code player.sessionId}: the session id a client of 93 to 177 logged in with, which its security blocks carry
     * (Payload177Parser.java:555, LoginPacketHandler.java:389); 0 for any other.
     */
    default int sessionId() {
        return 0;
    }

    /** The jag words a 115 client's chat is decoded with (Payload115Parser.java:688, :796). */
    default JagWords jagWords() {
        return JagWords.NONE;
    }
}
