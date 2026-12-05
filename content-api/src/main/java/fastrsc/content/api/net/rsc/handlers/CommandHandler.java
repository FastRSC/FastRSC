package fastrsc.content.api.net.rsc.handlers;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.PayloadProcessor;
import fastrsc.content.api.net.rsc.enums.OpcodeIn;
import fastrsc.content.api.net.rsc.struct.incoming.CommandStruct;

/** Upstream's {@code CommandHandler} (com/openrsc/server/net/rsc/handlers/CommandHandler.java), as ported content reaches it. */
public final class CommandHandler implements PayloadProcessor<CommandStruct, OpcodeIn> {

    /**
     * CommandHandler.java:20-130, as the engine's command packet runs it ({@code Commands.handle}): the command up to
     * its first space, the rest split at spaces, handed to the command plugins lower-cased. A staff member's line to
     * Discord's staff channel is Discord's, which neither path sends.
     */
    public static void handleCommandString(Player player, String s) {
        int firstSpace = s.indexOf(' ');
        String cmd = s;
        String[] args = new String[0];
        if (firstSpace != -1) {
            cmd = s.substring(0, firstSpace).trim();
            args = s.substring(firstSpace + 1).trim().split(" ");
        }
        player.getWorld().triggers().handle(fastrsc.server.action.Triggers.Trigger.COMMAND, player.engine(), cmd.toLowerCase(), args);
    }
}
