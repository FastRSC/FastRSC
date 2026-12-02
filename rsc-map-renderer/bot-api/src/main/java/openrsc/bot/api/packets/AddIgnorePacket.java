package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * Refused for a name no account has and for staff (groups 0 to 3).
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/FriendHandler.java#L115">FriendHandler.process</a>
 */
public record AddIgnorePacket(@NotNull String name) implements Packet {}
