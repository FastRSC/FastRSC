import type {PickedEntity} from "./picked";

/** An entry a page adds to the 3D view's menu for a ground tile: its verb, what it names, and what choosing it does. */
export interface TileMenuEntry {
    verb: string;
    target?: string;
    run: () => void;
}

/**
 * A page's entries for a ground tile, its z absolute (the floor's 944 rows each), and for `under`, the NPC or player
 * (a spawn's ghost included) the pointer is on, null for none.
 */
export type TileMenu = (
    tile: {x: number; z: number; floor: number},
    under: PickedEntity | null,
) => readonly TileMenuEntry[];

/** The client's MenuItemAction value a page's entries rank at: after every action's, before Cancel's 4000. */
export const TILE_MENU_PRIO = 3500;

/** Whether the view's menu offers the selected bot's actions: one is selected and `menu`, `walkTool` or `useItem` ask. */
export function botMenu(p: {
    selectedBot?: string | null;
    menu?: boolean;
    walkTool?: boolean;
    useItem?: unknown;
}): boolean {
    return (
        p.selectedBot != null && p.selectedBot !== "" && (p.menu === true || p.walkTool === true || p.useItem != null)
    );
}

/** Whether a right click or a held finger opens the view's menu: for the selected bot's actions, or for `tileMenu`'s. */
export function menuWanted(p: Parameters<typeof botMenu>[0] & {tileMenu?: TileMenu}): boolean {
    return botMenu(p) || p.tileMenu != null;
}

/** `menu`'s entries for the floor-local tile (`x`, `z`) of floor `plane` and `under`, in the menu's yellow, ranked last. */
export function tileMenuEntries(
    menu: TileMenu | undefined,
    x: number,
    z: number,
    plane: number,
    under: PickedEntity | null,
): {verb: string; target?: string; tcolor: string; prio: number; run: () => void}[] {
    if (!menu) return [];
    return menu({x, z: z + plane * 944, floor: plane}, under).map((e) => ({
        verb: e.verb,
        target: e.target,
        tcolor: "#ff0",
        prio: TILE_MENU_PRIO,
        run: e.run,
    }));
}
