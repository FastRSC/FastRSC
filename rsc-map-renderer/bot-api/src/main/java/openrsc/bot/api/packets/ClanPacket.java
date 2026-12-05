package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * A clan interface option, numbered as the server's {@code ClanOptions}. Each option carries only its own
 * fields: {@link #CREATE} the name and tag, {@link #INVITE} and {@link #KICK} the player, {@link #RANK} the
 * player and a rank, {@link #SETTINGS} a setting and its state; the rest none. Ignored unless {@code want_clans}.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/InterfaceOptionHandler.java#L356">InterfaceOptionHandler.handleClan</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/parsers/impl/PayloadCustomParser.java#L932">PayloadCustomParser, the clan option</a>
 */
public record ClanPacket(
        int option,
        @NotNull String name,
        @NotNull String tag,
        @NotNull String player,
        int value2,
        int value3) implements Packet {

    public static final int CREATE = 0;
    public static final int LEAVE = 1;
    public static final int INVITE = 2;
    public static final int ACCEPT = 3;
    public static final int DECLINE = 4;
    public static final int KICK = 5;
    public static final int RANK = 6;
    public static final int SETTINGS = 7;
    public static final int INFO = 8;
}
