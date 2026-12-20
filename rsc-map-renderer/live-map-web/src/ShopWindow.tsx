import type {InventoryItem, ItemDefs, ShopScreen} from "./api";
import {useItemDefsFull} from "./ItemSlots";
import {ShopView} from "./ShopView";

export interface ShopWindowProps {
    screen: ShopScreen;
    pack: readonly InventoryItem[];
    defs: ItemDefs;
}

/** The bot's open shop, priced by the items' definitions once they have loaded. */
export function ShopWindow(props: ShopWindowProps) {
    const defsFull = useItemDefsFull();
    return <ShopView {...props} basePrice={(id) => defsFull?.[String(id)]?.basePrice ?? 0} />;
}
