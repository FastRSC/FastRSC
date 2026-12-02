package openrsc.mapbake;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.IntFunction;
import openrsc.gamedata.defs.ItemDef;
import openrsc.gamedata.defs.ItemDefs;

/** The world's items as the pages read them, by id: {@code api/items/defs} and {@code api/items/defs-full}. */
public final class ItemViews {

    private ItemViews() {}

    /**
     * The equipment tab's slot of each worn position, as the worn-items wire names them: the game's client draws a
     * medium helm, a chain body and a skirt in the large helm's, the plate body's and the plate legs' slots.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L1713-L1720">PacketHandler.updateEquipment</a>
     */
    static final String[] SLOT_OF_POSITION = {
        "head", "body", "legs", "shield", "weapon", "head", "body", "legs", "gloves", "boots", "amulet", "cape", "ammo",
        "ring"
    };

    /** Each item's name. */
    public static Map<Integer, String> names(ItemDefs defs) {
        Map<Integer, String> out = new LinkedHashMap<>();
        for (int id = 0; id < defs.size(); id++) {
            if (defs.get(id) != null) {
                out.put(id, defs.nameOf(id));
            }
        }
        return out;
    }

    /**
     * Each item's name and base price, its command, and whether it stacks, trades, is worn or wielded; a worn one's
     * slot, and the slots it leaves no use for while worn ({@code blocks}): those whose every item would take it off,
     * or be taken off by it, as {@code affected} says of each wearable type.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/container/Item.java#L243-L253">Item.wieldingAffectsItem</a>
     */
    public static Map<Integer, Map<String, Object>> full(ItemDefs defs, IntFunction<List<Integer>> affected) {
        // The wearable types each slot holds.
        Map<String, Set<Integer>> typesOf = new LinkedHashMap<>();
        for (int id = 0; id < defs.size(); id++) {
            ItemDef e = defs.get(id);
            String slot = e != null && e.wearable() ? slotOf(e) : null;
            if (slot != null) {
                typesOf.computeIfAbsent(slot, k -> new LinkedHashSet<>()).add(e.wearableId());
            }
        }
        Map<Integer, Map<String, Object>> out = new LinkedHashMap<>();
        for (int id = 0; id < defs.size(); id++) {
            ItemDef e = defs.get(id);
            if (e == null) {
                continue;
            }
            Map<String, Object> row = new LinkedHashMap<>();
            row.put("name", defs.nameOf(id));
            row.put("basePrice", e.basePrice());
            if (e.stackable()) {
                row.put("stackable", true);
            }
            if (e.untradable()) {
                row.put("untradeable", true);
            }
            if (e.command() != null && !e.command().isBlank()) {
                row.put("command", e.command());
            }
            if (e.wearable()) {
                row.put("wearable", true);
                if ((e.wearableId() & 24) != 0) {
                    row.put("wield", true);
                }
                String own = slotOf(e);
                if (own != null) {
                    row.put("slot", own);
                    List<String> blocks = new ArrayList<>();
                    typesOf.forEach((slot, types) -> {
                        if (!slot.equals(own) && types.stream().allMatch(t -> clash(e.wearableId(), t, affected))) {
                            blocks.add(slot);
                        }
                    });
                    if (!blocks.isEmpty()) {
                        row.put("blocks", blocks);
                    }
                }
            }
            out.put(id, row);
        }
        return out;
    }

    private static String slotOf(ItemDef e) {
        int p = e.wearSlot();
        return p >= 0 && p < SLOT_OF_POSITION.length ? SLOT_OF_POSITION[p] : null;
    }

    // Whether wearing one of types a and b takes the other off.
    private static boolean clash(int a, int b, IntFunction<List<Integer>> affected) {
        return affected.apply(a).contains(b) || affected.apply(b).contains(a);
    }
}
