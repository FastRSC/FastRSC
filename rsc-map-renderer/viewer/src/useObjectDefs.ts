import {fetchObjectLibraryIndex} from "./api";
import {settled, useSettled} from "./settled";

/** An object definition as the bake's object library carries it: its footprint in tiles, and its commands. */
export interface ObjectDef {
    id: number;
    model: number;
    w: number;
    h: number;
    lift: number;
    name: string;
    cmd1?: string;
    cmd2?: string;
}

const EMPTY = new Map<number, ObjectDef>();

/** The object definitions by id, as {@link useObjectDefs} reads them. */
export const objectDefs = settled(() =>
    fetchObjectLibraryIndex().then((idx) => {
        const m = new Map<number, ObjectDef>();
        for (const o of (idx as {objects?: ObjectDef[]}).objects ?? []) m.set(o.id, o);
        return m;
    }),
);

/**
 * Every object definition by id, from the object library of the assets in use: at once once they have loaded, empty
 * until then (and when they fail to, consumers falling back to "#<id>").
 */
export function useObjectDefs(): Map<number, ObjectDef> {
    return useSettled(objectDefs) ?? EMPTY;
}
