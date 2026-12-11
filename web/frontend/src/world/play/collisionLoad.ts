// The client's collision as the page loads it: collision.json, then each floor's gzipped flags fetched on the first ask
// for that floor, from the files :stock-ui bakes (Collision.java), as the minimap's floors load (stock/minimapLoad.ts).
import collisionJsonUrl from "@stock/collision.json?url";
import authentic0 from "@stock/collision-authentic-0.bin?url";
import authentic1 from "@stock/collision-authentic-1.bin?url";
import authentic2 from "@stock/collision-authentic-2.bin?url";
import authentic3 from "@stock/collision-authentic-3.bin?url";
import custom0 from "@stock/collision-custom-0.bin?url";
import custom1 from "@stock/collision-custom-1.bin?url";
import custom2 from "@stock/collision-custom-2.bin?url";
import custom3 from "@stock/collision-custom-3.bin?url";
import type {Landscape} from "../stock/minimapLoad.ts";
import {type Collision, type CollisionJson, layoutOf} from "./collision.ts";

const FLOORS: Record<Landscape, string[]> = {
    authentic: [authentic0, authentic1, authentic2, authentic3],
    custom: [custom0, custom1, custom2, custom3],
};

let json: Promise<CollisionJson> | null = null;

function collisionJson(): Promise<CollisionJson> {
    json ??= fetch(collisionJsonUrl)
        .then((r) => {
            if (!r.ok) throw new Error(`${collisionJsonUrl} → ${r.status}`);
            return r.json() as Promise<CollisionJson>;
        })
        .catch((e: unknown) => {
            json = null;
            throw e;
        });
    return json;
}

async function floorOf(url: string, tiles: number): Promise<Uint8Array> {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url} → ${r.status}`);
    const flags = (await r.blob()).stream().pipeThrough(new DecompressionStream("gzip"));
    const out = new Uint8Array(await new Response(flags).arrayBuffer());
    if (out.length !== tiles) throw new Error(`${url}: ${out.length} tiles, not ${tiles}`);
    return out;
}

/**
 * The landscape's collision (a realm's `client.customLandscape` picks it, as the minimap's); each floor is fetched on
 * the first ask for it, and `loaded` told when it is in, for the next sync. A failed fetch is tried again at the next
 * ask.
 */
export async function loadCollision(landscape: Landscape, loaded: () => void): Promise<Collision> {
    const defs = await collisionJson();
    const layout = layoutOf(defs, landscape);
    const ready = new Map<number, Uint8Array>();
    const asked = new Set<number>();
    return {
        layout,
        defs,
        floor(plane) {
            const hit = ready.get(plane);
            if (hit) return hit;
            const url = FLOORS[landscape].at(plane);
            if (plane < 0 || url === undefined || asked.has(plane)) return null;
            asked.add(plane);
            floorOf(url, layout.sizeX * layout.sizeZ).then(
                (flags) => {
                    ready.set(plane, flags);
                    loaded();
                },
                (e: unknown) => {
                    asked.delete(plane);
                    console.warn("collision", e);
                },
            );
            return null;
        },
    };
}
