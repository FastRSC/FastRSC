package fastrsc.content.api.model.struct;

import fastrsc.content.api.model.container.Equipment;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;

/** Upstream's {@code UnequipRequest} (model/struct/UnequipRequest.java): what an unequip asks for. */
public class UnequipRequest {

    public Player player;
    public Item item;
    public RequestType requestType;
    public Equipment.EquipmentSlot equipmentSlot;
    public int inventorySlot;
    public Boolean sound;

    public UnequipRequest() {
    }

    /** UnequipRequest.java:21-32: CHECK_IF_EQUIPMENT_TAB becomes the tab's request where the world has one. */
    public UnequipRequest(Player player, Item item, RequestType type, Boolean sound) {
        this.player = player;
        this.item = item;
        this.requestType = type;
        this.sound = sound;
        if (this.requestType == RequestType.CHECK_IF_EQUIPMENT_TAB) {
            if (player.getConfig().WANT_EQUIPMENT_TAB) {
                this.requestType = RequestType.FROM_EQUIPMENT;
            } else {
                this.requestType = RequestType.FROM_INVENTORY;
            }
        }
    }

    public enum RequestType {
        FROM_INVENTORY,
        FROM_EQUIPMENT,
        FROM_BANK,
        CHECK_IF_EQUIPMENT_TAB
    }
}
