// What a click on a view names while the page plays, read from the played character's own view (own/view.ts), as its
// client would have it under the mouse; and the menus' scene from the same view. Tiles absolute, z (the view's `y`)
// with its floor's rows.
import type {MenuNpc, MenuPlayer, MenuScene} from "./worldMenu.ts";
import type {Under} from "./types.ts";

/** What of the character's view this reads (own/view.ts's `OwnView` is one). */
export interface HeldWorld {
    readonly self: {readonly index: number; readonly x: number; readonly y: number};
    readonly players: readonly {readonly index: number; readonly x: number; readonly y: number}[];
    readonly npcs: readonly {readonly index: number; readonly x: number; readonly y: number; readonly id: number}[];
    readonly items: readonly {readonly x: number; readonly y: number; readonly id: number}[];
    readonly scenery: ReadonlyMap<
        number,
        {readonly x: number; readonly y: number; readonly id: number; readonly dir: number | null}
    >;
    readonly boundaries: ReadonlyMap<
        number,
        {readonly x: number; readonly y: number; readonly id: number; readonly dir: number | null}
    >;
    lookOf(index: number): {readonly name: string; readonly combat: number} | null;
}

/** What the view reported under the pointer, its kind and where it is, z absolute. */
export interface HoverPick {
    kind: "player" | "npc" | "object" | "boundary" | "item" | (string & {});
    x: number;
    z: number;
    /** An NPC's, scenery's or boundary's id. */
    id: number | null;
    /** A boundary's direction. */
    dir?: number | null;
}

/** The tiles a scenery at `x`, `z` stands on: rsc-map-renderer's `footprint` over the definition's size. */
export type FootOf = (
    x: number,
    z: number,
    dir: number,
    id: number,
) => {x0: number; z0: number; x1: number; z1: number};

/**
 * Everything on the hovered tile the character's view holds, the picked thing first as the client lists the model
 * nearest its mouse: the players (never the character itself) and NPCs standing there, the ground items there, the
 * boundaries on its four edges and across it, and the scenery whose footprint covers it.
 */
export function underOf(
    v: HeldWorld,
    pick: HoverPick | null,
    tile: {x: number; z: number} | null,
    foot: FootOf,
): Under {
    const mobs: {kind: "npc" | "player"; key: string}[] = [];
    const items: {id: number; x: number; z: number}[] = [];
    const walls: {id: number; x: number; z: number; dir: number}[] = [];
    const objects: {id: number; x: number; z: number; dir: number; w: number; h: number}[] = [];
    const addMob = (kind: "npc" | "player", index: number) => {
        const key = kind === "npc" ? `npc:${index}` : `pl:${index}`;
        if (!mobs.some((m) => m.key === key)) mobs.push({kind, key});
    };
    const mobsOn = (x: number, z: number, id: number | null, kind: "npc" | "player" | null) => {
        if (kind !== "npc") {
            for (const p of v.players)
                if (p.x === x && p.y === z && p.index !== v.self.index) addMob("player", p.index);
        }
        if (kind !== "player") {
            for (const n of v.npcs) if (n.x === x && n.y === z && (id === null || n.id === id)) addMob("npc", n.index);
        }
    };
    const addWall = (b: {x: number; y: number; id: number; dir: number | null}) => {
        const dir = b.dir ?? 0;
        if (!walls.some((w) => w.x === b.x && w.z === b.y && w.dir === dir))
            walls.push({id: b.id, x: b.x, z: b.y, dir});
    };
    const addObject = (o: {x: number; y: number; id: number; dir: number | null}) => {
        if (objects.some((h) => h.x === o.x && h.z === o.y)) return;
        const f = foot(o.x, o.y, o.dir ?? 0, o.id);
        objects.push({id: o.id, x: o.x, z: o.y, dir: o.dir ?? 0, w: f.x1 - f.x0 + 1, h: f.z1 - f.z0 + 1});
    };
    const itemsOn = (x: number, z: number) => {
        for (const t of v.items) if (t.x === x && t.y === z) items.push({id: t.id, x, z});
    };

    if (pick?.kind === "player") mobsOn(pick.x, pick.z, pick.id, "player");
    else if (pick?.kind === "npc") mobsOn(pick.x, pick.z, pick.id, "npc");
    else if (pick?.kind === "item" && (tile?.x !== pick.x || tile.z !== pick.z)) itemsOn(pick.x, pick.z);
    else if (pick?.kind === "boundary") {
        for (const b of v.boundaries.values()) {
            if (b.x === pick.x && b.y === pick.z && (pick.dir == null || (b.dir ?? 0) === pick.dir)) addWall(b);
        }
    } else if (pick?.kind === "object") {
        for (const o of v.scenery.values()) if (o.x === pick.x && o.y === pick.z) addObject(o);
    }
    if (tile) {
        const {x, z} = tile;
        mobsOn(x, z, null, null);
        itemsOn(x, z);
        for (const b of v.boundaries.values()) {
            const dir = b.dir ?? 0;
            const on =
                (b.x === x && b.y === z) ||
                (dir === 0 && b.x === x && b.y === z + 1) ||
                (dir === 1 && b.x === x + 1 && b.y === z);
            if (on) addWall(b);
        }
        for (const o of v.scenery.values()) {
            const f = foot(o.x, o.y, o.dir ?? 0, o.id);
            if (x >= f.x0 && x <= f.x1 && z >= f.z0 && z <= f.z1) addObject(o);
        }
    }
    return {mobs, items, walls, objects, tile};
}

/** The menus' scene: the character's tile and level, its base stats, and the mobs its view holds by their keys. */
export function sceneOf(v: HeldWorld, base: readonly number[], members: boolean, android: boolean): MenuScene {
    const self = v.lookOf(v.self.index);
    return {
        self: {x: v.self.x, z: v.self.y, level: self?.combat ?? 0},
        base,
        player: (key): MenuPlayer | null => {
            if (!key.startsWith("pl:")) return null;
            const index = Number(key.slice(3));
            const p = index === v.self.index ? undefined : v.players.find((m) => m.index === index);
            if (!p) return null;
            const look = v.lookOf(index);
            return {index, x: p.x, z: p.y, name: look?.name ?? "", level: look?.combat ?? 0};
        },
        npc: (key): MenuNpc | null => {
            if (!key.startsWith("npc:")) return null;
            const index = Number(key.slice(4));
            const n = v.npcs.find((m) => m.index === index);
            return n ? {index, x: n.x, z: n.y, id: n.id} : null;
        },
        members,
        android,
    };
}
