package openrsc.bot.api.packets;

import java.util.Set;
import openrsc.bot.api.ExtendedOnly;
import openrsc.bot.api.Extension;
import openrsc.bot.api.Packet;
import org.jetbrains.annotations.NotNull;

/**
 * Wields the item in bank slot {@code bankSlot}, counted from 0, straight from the open bank.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/ItemEquip.java#L41-L54">ItemEquip.process</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/container/Equipment.java#L447-L525">Equipment.equipItemFromBank</a>
 */
@ExtendedOnly(Extension.EQUIPMENT_TAB)
public record ItemEquipFromBankPacket(int bankSlot) implements Packet {
    @Override
    public @NotNull Set<Extension> requires() {
        return Set.of(Extension.EQUIPMENT_TAB);
    }
}
