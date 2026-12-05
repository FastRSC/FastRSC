package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * Ignores {@code name} for 150,000 ms of game time, then lifts it.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/FriendHandler.java#L203">FriendHandler.process</a>
 */
public record AddDelayedIgnorePacket(@NotNull String name) implements Packet {}
