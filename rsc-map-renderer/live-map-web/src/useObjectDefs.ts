import {fetchObjectLibraryIndex} from "@world3d";
import type {ObjectDef} from "./api";
import {settled, useSettled} from "./settled";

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
