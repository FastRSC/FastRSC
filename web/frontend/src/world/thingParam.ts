import type {PickedEntity} from "@rsc-map-renderer/world3d";

/** The URL's parameter for a selected thing that never moves: `<kind>:<x>,<z>`, an object's or boundary's id and dir after. */
export const THING_PARAM = "thing";

const STILL: readonly string[] = ["object", "boundary", "item", "place"];

/** Writes `thing` to `p`, or takes it out for a selection that is no such thing. */
export function writeThing(p: URLSearchParams, thing: PickedEntity | null | undefined): void {
    const at = thing?.at ?? (thing?.foot ? {x: thing.foot.x0, z: thing.foot.z0} : null);
    if (!thing || !STILL.includes(thing.kind) || !at) {
        p.delete(THING_PARAM);
        return;
    }
    const tail = thing.kind === "object" || thing.kind === "boundary" ? `,${thing.npcId ?? ""},${thing.dir ?? 0}` : "";
    p.set(THING_PARAM, `${thing.kind}:${at.x},${at.z}${tail}`);
}

/**
 * The thing `q` names, as far as the URL says: its kind, tile (z absolute) and, for an object or boundary, its id
 * and dir; its name, footprint and pile are the page's to fill in. Null for none or a malformed one.
 */
export function readThing(q: URLSearchParams): PickedEntity | null {
    const v = q.get(THING_PARAM) ?? "";
    const withId = /^(object|boundary):(\d+),(\d+),(\d+),(\d+)$/.exec(v);
    if (withId) {
        const [, kind, x, z, id, dir] = withId;
        return {
            kind,
            name: null,
            npcId: Number(id),
            inCombat: false,
            at: {x: Number(x), z: Number(z)},
            dir: Number(dir),
        };
    }
    const plain = /^(item|place):(\d+),(\d+)$/.exec(v);
    if (!plain) return null;
    const [, kind, x, z] = plain;
    return {kind, name: null, npcId: null, inCombat: false, at: {x: Number(x), z: Number(z)}};
}
