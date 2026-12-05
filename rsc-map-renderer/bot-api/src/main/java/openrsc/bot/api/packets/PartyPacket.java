package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * A party interface option, numbered as the server's {@code PartyOptions}. Each option carries only its own
 * fields: {@link #INVITE_INDEX} a player's server index with a name and tag, {@link #INVITE_NAME} a player's
 * name with a name and tag, {@link #KICK} the player, {@link #RANK} the player and a rank, {@link #SETTINGS} a
 * setting and its state; the rest none. Ignored unless {@code want_parties}.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/InterfaceOptionHandler.java#L507">InterfaceOptionHandler.handleParty</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/parsers/impl/PayloadCustomParser.java#L962">PayloadCustomParser, the party option</a>
 */
public record PartyPacket(
        int option,
        int index,
        @NotNull String name,
        @NotNull String tag,
        @NotNull String player,
        int value2,
        int value3)
        implements Packet {

    public static final int INIT = 0;
    public static final int LEAVE = 1;
    public static final int INVITE_INDEX = 2;
    public static final int ACCEPT = 3;
    public static final int DECLINE = 4;
    public static final int KICK = 5;
    public static final int RANK = 6;
    public static final int SETTINGS = 7;
    public static final int INFO = 8;
    public static final int INVITE_NAME = 9;
}
