package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;

/**
 * Runs the item's command at {@code commandIndex} of those its definition lists (a custom item's "Check",
 * "Break", "Configure"); an index past them marks the player suspicious and does nothing else.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/ItemActionHandler.java#L62-L91">ItemActionHandler.process</a>
 */
public record ItemCommandIndexPacket(int slot, int commandIndex) implements Packet {

    @Override
    public boolean restable() {
        return false;
    }
}
