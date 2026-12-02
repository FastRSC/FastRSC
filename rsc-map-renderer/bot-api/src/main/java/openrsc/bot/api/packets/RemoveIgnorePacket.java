package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/FriendHandler.java#L154">FriendHandler.process</a>
 */
public record RemoveIgnorePacket(@NotNull String name) implements Packet {}
