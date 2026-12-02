package fastrsc.content.plugins.runtimetest;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.CommandTrigger;
import fastrsc.content.runtime.Script;

/**
 * A plugin of the registry's tests ({@code ErrorContainmentTest}), made by the registry from the upstream name
 * {@code com.openrsc.server.plugins.runtimetest.ThrowingCommands}: {@code ::blockerror}'s block throws a
 * {@code StackOverflowError}; {@code ::pluginerror} is blocked, and its plugin throws one.
 */
public final class ThrowingCommands implements CommandTrigger {

    @Override
    public boolean blockCommand(Player player, String cmd, String[] args) {
        if (cmd.equals("blockerror")) {
            throw new StackOverflowError();
        }
        return cmd.equals("pluginerror");
    }

    @Override
    public void onCommand(Script script, Player player, String cmd, String[] args) {
        throw new StackOverflowError();
    }
}
