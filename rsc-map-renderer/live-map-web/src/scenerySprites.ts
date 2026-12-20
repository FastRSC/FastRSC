import type {SceneryOverride} from "@rsc-map-renderer/world3d";
import type {SceneryAtlasEntry, SceneryPlacement} from "./api";

/** A sprite to draw: its atlas entry, the map point its footprint's centre falls on, its scale to fit the footprint. */
export interface SpriteItem {
    e: SceneryAtlasEntry;
    lat: number;
    lng: number;
    fit: number;
}

/** The atlas entries by `id/dir`, and by id the entries of every direction baked. */
export interface SpriteAtlas {
    byIdDir: ReadonlyMap<string, SceneryAtlasEntry>;
    byId: ReadonlyMap<number, readonly SceneryAtlasEntry[]>;
}

export function spriteAtlas(entries: readonly SceneryAtlasEntry[]): SpriteAtlas {
    const byIdDir = new Map<string, SceneryAtlasEntry>();
    const byId = new Map<number, SceneryAtlasEntry[]>();
    for (const e of entries) {
        byIdDir.set(`${e.id}/${e.dir}`, e);
        let l = byId.get(e.id);
        if (!l) byId.set(e.id, (l = []));
        l.push(e);
    }
    return {byIdDir, byId};
}

/**
 * The sprite of object `id` facing `dir`: its own, else one of the same id facing along the same axis (its footprint
 * the same), else any direction of it; undefined for an id the atlas lacks. The atlas holds every pair the bake places.
 */
export function spriteFor(atlas: SpriteAtlas, id: number, dir: number): SceneryAtlasEntry | undefined {
    const own = atlas.byIdDir.get(`${id}/${dir}`);
    if (own) return own;
    const all = atlas.byId.get(id);
    if (!all || all.length === 0) return undefined;
    return all.find((e) => e.dir % 4 === dir % 4) ?? all[0];
}

function item(e: SceneryAtlasEntry, x: number, z: number, width: number): SpriteItem {
    const fit = Math.min(1, e.tw / (e.w / e.ppt), e.th / (e.h / e.ppt));
    return {e, lat: z + e.th / 2, lng: width - (x + e.tw / 2), fit};
}

/**
 * One floor's sprites, back to front: each baked placement (floor-local, back to front) whose tile `live` does not
 * name, and each live object of `live` (keyed `x,z`, floor-local) in its place; a removal draws nothing. `width` is the
 * map's, which mirrors x.
 */
export function spriteItems(
    placements: readonly SceneryPlacement[],
    atlas: SpriteAtlas,
    width: number,
    live: ReadonlyMap<string, SceneryOverride>,
): SpriteItem[] {
    const placed: {x: number; z: number; e: SceneryAtlasEntry}[] = [];
    for (const p of placements) {
        if (live.size > 0 && live.has(`${p.x},${p.z}`)) continue;
        const e = atlas.byIdDir.get(`${p.id}/${p.dir}`);
        if (e) placed.push({x: p.x, z: p.z, e});
    }
    if (live.size > 0) {
        for (const [k, o] of live) {
            if (o.id < 0) continue;
            const [x, z] = k.split(",").map(Number);
            const e = spriteFor(atlas, o.id, o.dir);
            if (e) placed.push({x, z, e});
        }
        placed.sort((a, b) => a.z - b.z || a.x - b.x);
    }
    return placed.map((p) => item(p.e, p.x, p.z, width));
}

/** The overrides on floor `floor` of `overrides` (keyed `plane:x,z`), keyed `x,z`. */
export function onFloor(overrides: ReadonlyMap<string, SceneryOverride>, floor: number): Map<string, SceneryOverride> {
    const prefix = `${floor}:`;
    const out = new Map<string, SceneryOverride>();
    for (const [k, o] of overrides) {
        if (k.startsWith(prefix)) out.set(k.slice(prefix.length), o);
    }
    return out;
}
