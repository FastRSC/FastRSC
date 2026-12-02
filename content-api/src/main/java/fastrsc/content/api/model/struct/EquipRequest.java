package fastrsc.content.api.model.struct;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;

/** Upstream's {@code EquipRequest} (model/struct/EquipRequest.java): what an equip asks for. */
public class EquipRequest {

    public Player player;
    public Item item;
    public int inventorySlot;
    public int bankSlot;
    public RequestType requestType;
    public boolean sound;

    public EquipRequest() {
    }

    public EquipRequest(Player player, Item item, RequestType type, Boolean sound) {
        this.player = player;
        this.item = item;
        this.requestType = type;
        this.sound = sound;
    }

    public enum RequestType {
        FROM_INVENTORY,
        FROM_BANK
    }
}
