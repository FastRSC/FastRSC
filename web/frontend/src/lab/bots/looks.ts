// What the lab draws of the game's art: its items and scenery, by id. A realm's bake makes a sheet of just these, its
// "lab" sheet, from lab-sprites.json, which lists them (looks.test.ts keeps it so).

import {ITEMS, SCENERY_IDS} from "./sim.ts";

/** The ids of everything the lab draws, by kind; it draws no NPC and no player. */
export function labSprites(): {items: number[]; npcs: number[]; objects: number[]; anims: number[]} {
    return {
        items: Object.values(ITEMS).map((d) => d.id),
        npcs: [],
        objects: Object.values(SCENERY_IDS),
        anims: [],
    };
}
