package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * Reports {@code name} for rule {@code reason}; {@code mute} asks a moderator's report to mute too.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/ReportHandler.java#L19">ReportHandler.process</a>
 */
public record ReportAbusePacket(@NotNull String name, int reason, int mute) implements Packet {}
