import type {InventoryItem, ItemDefs, ShopScreen} from "./api";
import {thousands} from "./format";
import {ItemSlot, SlotTips, useItemAtlas} from "./ItemGrid";
import {shopPrice} from "./shopPrice";
import "./windows.css";

export interface ShopViewProps {
    screen: ShopScreen;
    pack: readonly InventoryItem[];
    defs: ItemDefs;
    basePrice: (id: number) => number;
}

/**
 * A shop, shown: its stock in the shop's order, each stack's count in the game's green, and what one of it buys and
 * sells for at the stock it is at, as the game prices the one selected.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L3930-L3995">mudclient.drawDialogShop</a>
 */
export function ShopView({screen, pack, defs, basePrice}: ShopViewProps) {
    const atlas = useItemAtlas();
    const name = (id: number) => defs[String(id)] ?? `item ${id}`;
    const held = (id: number) => pack.filter((it) => it.id === id).reduce((n, it) => n + it.amount, 0);
    const price = (id: number, base: number, stock: number, buying: boolean) =>
        shopPrice(
            basePrice(id),
            base,
            buying ? screen.buyModifier : screen.sellModifier,
            buying,
            1,
            stock,
            screen.sensitivity,
        );
    return (
        <div className="item-window shop-window" role="dialog" aria-label="shop">
            <div className="item-window-head">
                <span className="item-window-title">{title(screen)}</span>
                <span className="item-window-meta">{thousands(held(10))} gp</span>
            </div>
            <div className="slot-grid shop-grid">
                {screen.items.map((s, i) => {
                    const buy =
                        s.amount > 0 ? `buy for ${thousands(price(s.id, s.base, s.amount, true))} gp` : "none to buy";
                    const sell = `sell for ${thousands(price(s.id, s.base, s.amount, false))} gp`;
                    const own = held(s.id);
                    return (
                        <ItemSlot
                            key={i}
                            atlas={atlas}
                            id={s.id}
                            name={name(s.id)}
                            count={s.amount}
                            banked
                            slot={i}
                            tip={`${name(s.id)}: ${buy}, ${sell} (${thousands(s.amount)} in stock${own > 0 ? `, ${thousands(own)} held` : ""})`}
                        />
                    );
                })}
                <SlotTips />
                {screen.items.length === 0 && <div className="slot-empty">empty</div>}
            </div>
        </div>
    );
}

function title({keeper, general}: ShopScreen): string {
    if (keeper == null) return general ? "General store" : "Shop";
    return general ? `${keeper} · general store` : keeper;
}
