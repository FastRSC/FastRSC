package openrsc.bot.api.packets;

import java.util.List;
import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * A request of the in-game security screens, {@code kind} one of: {@link #CHANGE_PASSWORD} (fields: the old
 * password, the new), {@link #RECOVERY_SCREEN} and {@link #DETAILS_SCREEN} (nothing; each opens its screen
 * unless a recent change is pending), {@link #SET_RECOVERY} (five questions, each followed by its answer),
 * {@link #SET_DETAILS} (full name, zip code, country, email) and {@link #CANCEL_RECOVERY} (nothing). The set
 * requests are refused unless their screen was opened first.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/SecuritySettingsHandler.java#L26-L157">SecuritySettingsHandler.process</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/parsers/impl/PayloadCustomParser.java#L284-L342">PayloadCustomParser, the security opcodes</a>
 */
public record SecurityPacket(int kind, @NotNull List<String> fields) implements Packet {

    public static final int CHANGE_PASSWORD = 0;
    public static final int RECOVERY_SCREEN = 1;
    public static final int DETAILS_SCREEN = 2;
    public static final int SET_RECOVERY = 3;
    public static final int SET_DETAILS = 4;
    public static final int CANCEL_RECOVERY = 5;
}
