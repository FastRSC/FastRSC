package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import openrsc.bot.api.SentNotes;
import openrsc.bot.api.SessionTick;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

/**
 * An answer to the bank PIN screen: the four digits typed, or null to cancel it. A PIN of another length is
 * ignored. Ignored unless {@code want_bank_pins} or {@code tolerate_bank_pins}.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/InterfaceOptionHandler.java#L247-L257">InterfaceOptionHandler.handleBankPinEntry</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/plugins/Functions.java#L739-L865">Functions.showbankpin</a>
 */
public record BankPinPacket(@Nullable String pin) implements Packet {

    @Override
    public void noteSent(@NotNull SentNotes live, @NotNull SessionTick now) {
        live.noteBankPinAnswered();
    }
}
