package openrsc.bot.api.packets;

import java.util.Set;
import openrsc.bot.api.ExtendedOnly;
import openrsc.bot.api.Extension;
import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * The custom client's inventory drag, slots counted from 0: {@code insert} sends its insert option, else
 * its swap option. The server runs each as the other's container method, so the insert option swaps the
 * two items and the swap option moves the item in {@code slot} to {@code to}, shifting those between.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/InterfaceOptionHandler.java#L120-L133">InterfaceOptionHandler.handleInventoryInsert and handleInventorySwap</a>
 */
@ExtendedOnly(Extension.CUSTOM_BANKS)
public record InventorySwapPacket(int slot, int to, boolean insert) implements Packet {
    @Override
    public @NotNull Set<Extension> requires() {
        return InterfaceOption.INVENTORY_SWAP.requires();
    }
}
