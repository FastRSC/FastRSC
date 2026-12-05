import type {NpcSpawnInfo} from "./api";
import type {PickedEntity} from "./picked";
import type {Selection} from "./npcFocus";
import {boundaryCentre, footCentre, type Footprint, footprint} from "./footprint.ts";
import type {LitRoute, TransportKind, TransportPlace, TransportRoute} from "./transportPlaces";

/** A boundary as placed: its definition, its tile (z absolute) and the edge it stands on. */
export interface BoundaryAt {
    id: number;
    x: number;
    z: number;
    dir: number;
}

/**
 * What a transport place is a property of: the scenery object at its tile, the NPC who takes the player (by the spawn
 * whose wander box holds the place, else the nearest of its kind), the boundary on its tile, or, with none of these,
 * the tile itself, one owner for every such place on it. `key` is the owner's, shared by every place it has.
 */
export type TransportOwner =
    | {kind: "object"; key: string; id: number; dir: number; x: number; z: number}
    | {kind: "npc"; key: string; spawn: NpcSpawnInfo}
    | {kind: "boundary"; key: string; id: number; dir: number; x: number; z: number}
    | {kind: "place"; key: string; x: number; z: number; title: string};

const objectKey = (x: number, z: number, id: number) => `obj:${x},${z},${id}`;
const npcKey = (serverIndex: number) => `npc:${serverIndex}`;
const wallKey = (x: number, z: number) => `wall:${x},${z}`;
const placeKey = (x: number, z: number) => `place:${x},${z}`;

/** One way on a dot draws: its place and its index among the place's routes. */
export interface DotRoute {
    place: TransportPlace;
    index: number;
}

/**
 * A dot an owner is drawn as (z absolute), holding its places. Most owners are one dot at their middle, drawing every
 * route. A two-sided crossing (a door, a gate, a wall crossed) is a dot on each side it is taken from, at that side's
 * tile, drawing the routes taken there. Where dots would share a point (a guard on his gate) they are set apart from
 * it by a fraction of a tile, so none hides another. `key` is the owner's, `id` the dot's own; `kind` is its routes'
 * kind, null when they mix kinds.
 */
export interface TransportDot {
    key: string;
    id: string;
    x: number;
    z: number;
    floor: number;
    kind: TransportKind | null;
    places: readonly TransportPlace[];
    routes: readonly DotRoute[];
    /** The tile a two-sided crossing's dot stands for, the side its routes are taken from; null for an owner's one dot. */
    side: {x: number; z: number} | null;
}

/**
 * Every place's owner, by place key; every owner's places and dots, by owner key, the first of them its card's anchor
 * (`dotOf`); and every dot.
 */
export interface TransportOwners {
    ownerOf: ReadonlyMap<string, TransportOwner>;
    placesOf: ReadonlyMap<string, readonly TransportPlace[]>;
    dotOf: ReadonlyMap<string, TransportDot>;
    dotsOf: ReadonlyMap<string, readonly TransportDot[]>;
    dots: readonly TransportDot[];
}

// How far from its tile's middle, in tiles, a dot of a tile shared with other owners is drawn.
const SPREAD_TILES = 0.3;

/** The owners of `places`, from the NPC spawns and the boundaries the viewer is shown. */
export function transportOwners(
    places: readonly TransportPlace[],
    spawns: Iterable<NpcSpawnInfo>,
    boundaries: readonly BoundaryAt[],
    footOf: (id: number, x: number, z: number, dir: number) => Footprint = (_id, x, z) => footprint(x, z, 0, 1, 1),
): TransportOwners {
    const spawnsOf = new Map<number, NpcSpawnInfo[]>();
    for (const s of spawns) {
        const list = spawnsOf.get(s.id);
        if (list) list.push(s);
        else spawnsOf.set(s.id, [s]);
    }
    const wallAt = new Map<string, BoundaryAt>();
    for (const b of boundaries) wallAt.set(`${b.x},${b.z}`, b);
    const ownerOf = new Map<string, TransportOwner>();
    const placesOf = new Map<string, TransportPlace[]>();
    for (const p of places) {
        const o = ownerOfPlace(p, spawnsOf, wallAt);
        ownerOf.set(p.key, o);
        const list = placesOf.get(o.key);
        if (list) list.push(p);
        else placesOf.set(o.key, [p]);
    }
    // Each owner's dots before they are set apart: a two-sided crossing's one per side it is taken from, at that
    // side's tile; any other's one at its middle (an object's footprint's, a boundary's edge's, else its first place's
    // tile).
    const planned: {
        key: string;
        id: string;
        x: number;
        z: number;
        routes: DotRoute[];
        side: {x: number; z: number} | null;
    }[] = [];
    for (const [key, ps] of placesOf) {
        const o = ownerOf.get(ps[0].key);
        const all = ps.flatMap((place) => place.routes.map((_r, index) => ({place, index})));
        if (o && twoSided(o, ps)) {
            const sides = new Map<string, DotRoute[]>();
            for (const dr of all) {
                const from = dr.place.routes[dr.index].from;
                const side = `${from.x},${from.z}`;
                const list = sides.get(side);
                if (list) list.push(dr);
                else sides.set(side, [dr]);
            }
            for (const [side, routes] of sides) {
                const from = routes[0].place.routes[routes[0].index].from;
                planned.push({key, id: `${key}@${side}`, x: from.x, z: from.z, routes, side: from});
            }
            continue;
        }
        const c =
            o?.kind === "object"
                ? footCentre(footOf(o.id, o.x, o.z, o.dir))
                : o?.kind === "boundary"
                  ? boundaryCentre(o.x, o.z, o.dir)
                  : {x: ps[0].x, z: ps[0].z};
        planned.push({key, id: key, x: c.x, z: c.z, routes: all, side: null});
    }
    // The dots of one point spread around it.
    const byPoint = new Map<string, number[]>();
    planned.forEach((d, i) => {
        const point = `${d.x},${d.z}`;
        const list = byPoint.get(point);
        if (list) list.push(i);
        else byPoint.set(point, [i]);
    });
    const dots: TransportDot[] = [];
    for (const at of byPoint.values()) {
        at.forEach((n, i) => {
            const d = planned[n];
            const kinds = new Set(d.routes.map((dr) => dr.place.kind));
            const turn = (2 * Math.PI * i) / at.length - Math.PI / 2;
            const spread = at.length > 1 ? SPREAD_TILES : 0;
            dots.push({
                key: d.key,
                id: d.id,
                x: d.x + spread * Math.cos(turn),
                z: d.z + spread * Math.sin(turn),
                floor: Math.floor(d.z / FLOOR_TILES),
                kind: kinds.size === 1 ? d.routes[0].place.kind : null,
                places: placesOf.get(d.key) ?? [],
                routes: d.routes,
                side: d.side,
            });
        });
    }
    const dotsOf = new Map<string, TransportDot[]>();
    for (const d of dots) {
        const list = dotsOf.get(d.key);
        if (list) list.push(d);
        else dotsOf.set(d.key, [d]);
    }
    const dotOf = new Map<string, TransportDot>();
    for (const [key, list] of dotsOf) dotOf.set(key, list[0]);
    return {ownerOf, placesOf, dotOf, dotsOf, dots};
}

const FLOOR_TILES = 944;

/**
 * Whether an owner is crossed from either side, a dot on each: a boundary (a door, a wall crossed), or a thing whose
 * every place is a door or gate. A ladder, an NPC or an object stood at in one place is one dot.
 */
function twoSided(o: TransportOwner, ps: readonly TransportPlace[]): boolean {
    if (o.kind === "npc") return false;
    return o.kind === "boundary" || ps.every((p) => p.kind === "door");
}

function ownerOfPlace(
    p: TransportPlace,
    spawnsOf: ReadonlyMap<number, NpcSpawnInfo[]>,
    wallAt: ReadonlyMap<string, BoundaryAt>,
): TransportOwner {
    if (p.object) {
        return {
            kind: "object",
            key: objectKey(p.x, p.z, p.object.id),
            id: p.object.id,
            dir: p.object.dir,
            x: p.x,
            z: p.z,
        };
    }
    if (p.npc != null) {
        const spawns = spawnsOf.get(p.npc) ?? [];
        const holds = spawns.find((s) => p.x >= s.minX && p.x <= s.maxX && p.z >= s.minZ && p.z <= s.maxZ);
        let best = holds ?? null;
        if (!best) {
            let bestD = Infinity;
            for (const s of spawns) {
                const d = Math.hypot(s.x - p.x, s.z - p.z);
                if (d < bestD) {
                    bestD = d;
                    best = s;
                }
            }
        }
        if (best) return {kind: "npc", key: npcKey(best.serverIndex), spawn: best};
    }
    const wall = p.npc == null ? wallAt.get(`${p.x},${p.z}`) : undefined;
    if (wall) return {kind: "boundary", key: wallKey(p.x, p.z), id: wall.id, dir: wall.dir, x: p.x, z: p.z};
    return {kind: "place", key: placeKey(p.x, p.z), x: p.x, z: p.z, title: p.title};
}

/** The owner key a selection's transports are filed under; null for a selection that can own none. */
export function ownerKeyOf(sel: Selection | null): string | null {
    if (!sel) return null;
    if (sel.npc) return npcKey(sel.npc.npc);
    const t = sel.thing;
    const at = t.at ?? (t.foot ? {x: t.foot.x0, z: t.foot.z0} : null);
    if (!at) return null;
    if (t.kind === "object" && t.npcId != null) return objectKey(at.x, at.z, t.npcId);
    if (t.kind === "boundary") return wallKey(at.x, at.z);
    if (t.kind === "place") return placeKey(at.x, at.z);
    return null;
}

/** One way on of a selection's, with the place it is taken at and its index there, which name it lit. */
export interface OwnedRoute {
    place: TransportPlace;
    index: number;
    route: TransportRoute;
}

/** The ways on a selection owns, in its places' order and each place's own. */
export function routesOf(owners: TransportOwners, sel: Selection | null): OwnedRoute[] {
    const key = ownerKeyOf(sel);
    const places = key ? (owners.placesOf.get(key) ?? []) : [];
    return places.flatMap((place) => place.routes.map((route, index) => ({place, index, route})));
}

/** Whether `lit` names route `r`. */
export const isLit = (lit: LitRoute | null | undefined, r: OwnedRoute): boolean =>
    lit?.place === r.place.key && lit.route === r.index;

/**
 * The pick a click on `place`'s dot makes: of its owner, the object, the NPC by its spawn's index, the boundary, or
 * the place alone. `name` names an object or a boundary by its definition, the place's title when it has none.
 */
export function ownerPick(
    owner: TransportOwner,
    name: (kind: "object" | "boundary", id: number) => string | null,
    foot: (id: number, x: number, z: number, dir: number) => PickedEntity["foot"],
): PickedEntity {
    switch (owner.kind) {
        case "object":
            return {
                kind: "object",
                name: name("object", owner.id),
                npcId: owner.id,
                inCombat: false,
                dir: owner.dir,
                foot: foot(owner.id, owner.x, owner.z, owner.dir),
                at: {x: owner.x, z: owner.z},
            };
        case "npc":
            return {
                kind: "npc",
                name: owner.spawn.name,
                npcId: owner.spawn.id,
                serverIndex: owner.spawn.serverIndex,
                inCombat: false,
            };
        case "boundary":
            return {
                kind: "boundary",
                name: name("boundary", owner.id),
                npcId: owner.id,
                inCombat: false,
                dir: owner.dir,
                at: {x: owner.x, z: owner.z},
            };
        case "place":
            return {kind: "place", name: owner.title, npcId: null, inCombat: false, at: {x: owner.x, z: owner.z}};
    }
}

/**
 * The dots drawn, each with its lines: every one with `overview` (the layer on), else only those named, what the
 * pointer is over and what is selected, so a thing's ways on show whatever the layer says. Each is named by its owner's
 * key (all its dots) or by a dot's id (that one: a side of a two-sided crossing).
 */
export function dotsToDraw(
    owners: TransportOwners,
    overview: boolean,
    shown: readonly (string | null)[],
): readonly TransportDot[] {
    if (overview) return owners.dots;
    const drawn = new Map<string, TransportDot>();
    for (const k of shown) {
        if (k == null) continue;
        const all = owners.dotsOf.get(k);
        const one = all ? null : owners.dots.find((d) => d.id === k);
        for (const d of all ?? (one ? [one] : [])) drawn.set(d.id, d);
    }
    return [...drawn.values()];
}

/**
 * The places of the owners that never move, by every tile each covers, `"x,z"` (z absolute): an object's whole
 * footprint as it is turned, both tiles a boundary's edge parts, a bare place's tile, and the tile of each side of a
 * two-sided crossing where nothing else covers it. An NPC's tile moves with it; see {@link npcOwnerTiles}.
 */
export function ownerTiles(
    owners: TransportOwners,
    footOf: (id: number, x: number, z: number, dir: number) => Footprint,
): Map<string, TransportPlace> {
    const at = new Map<string, TransportPlace>();
    for (const ps of owners.placesOf.values()) {
        const p = ps[0];
        const owner = owners.ownerOf.get(p.key);
        if (!owner || owner.kind === "npc") continue;
        if (owner.kind === "object") {
            const f = footOf(owner.id, owner.x, owner.z, owner.dir);
            for (let x = f.x0; x <= f.x1; x++) for (let z = f.z0; z <= f.z1; z++) at.set(`${x},${z}`, p);
        } else if (owner.kind === "boundary") {
            // Its middle is half way between the two.
            const c = boundaryCentre(owner.x, owner.z, owner.dir);
            at.set(`${owner.x},${owner.z}`, p);
            at.set(`${2 * c.x - owner.x},${2 * c.z - owner.z}`, p);
        } else {
            at.set(`${owner.x},${owner.z}`, p);
        }
    }
    for (const d of owners.dots) {
        const p = owners.placesOf.get(d.key)?.[0];
        const k = d.side && `${d.side.x},${d.side.z}`;
        if (p && k && !at.has(k)) at.set(k, p);
    }
    return at;
}

/** The owner keys of the NPCs with ways on, by the tile each stands on now, `"x,z"` (z absolute). */
export function npcOwnerTiles(
    owners: TransportOwners,
    npcs: Iterable<{serverIndex: number; x: number; z: number}>,
): Map<string, string> {
    const at = new Map<string, string>();
    for (const n of npcs) {
        const key = npcKey(n.serverIndex);
        if (owners.placesOf.has(key)) at.set(`${n.x},${n.z}`, key);
    }
    return at;
}
