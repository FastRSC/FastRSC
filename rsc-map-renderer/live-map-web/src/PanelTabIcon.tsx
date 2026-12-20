import {ObjectIcon} from "@rsc-map-renderer/world3d/NpcIcon.tsx";
import {SpriteIcon} from "@rsc-map-renderer/world3d/SkillIcon.tsx";

/** A game panel a tab shows. */
export type PanelKind = "stats" | "inventory" | "equipment" | "bank";

/**
 * The bank chest, scenery object 942, whose preview stands for the bank: the client has no bank tab.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/conf/server/defs/GameObjectDef.xml#L10365">GameObjectDef.xml: Bank Chest</a>
 */
export const BANK_CHEST = 942;

/**
 * A panel's tab icon from the game's own graphics, fit to a `box`-pixel square: the client's stats and inventory tabs
 * and the custom client's equipment toggle (the sheet's `tab-stats`, `tab-inventory` and `tab-equipment`, which the
 * bake cuts from its tab bars), and the bank chest's preview for the bank.
 */
export function PanelTabIcon({kind, box}: {kind: PanelKind; box: number}) {
    return kind === "bank" ? (
        <ObjectIcon id={BANK_CHEST} box={box} />
    ) : (
        <SpriteIcon name={`tab-${kind}`} box={box} shrink />
    );
}
