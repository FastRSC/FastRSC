import {asset} from "@rsc-map-renderer/world3d/api.ts";
import {wasmPlannerHost} from "@rsc-map-renderer/world3d/planner/wasmPlannerHost.ts";
import type {CrossingsFile} from "./crossings.ts";
import type {RoutePlanner} from "./walkTo.ts";
import {crossingsOf, readWalkCrossings} from "./walkFile.ts";

let held: {root: string; planner: RoutePlanner; dispose: () => void} | null = null;

/**
 * The page's route planner: nav-web, the map's planner compiled to WebAssembly, in a worker of its own
 * (rsc-map-renderer viewer `wasmPlannerHost`), reading the realm's bake at `root` (its `api/nav/` files) on the first
 * plan, and the crossings of the realm `key`'s walker file beside it (`api/nav/<key>.walk`). One for the page; another
 * realm's root replaces it.
 */
export function pagePlanner(root: string, key: string): RoutePlanner {
    if (held?.root === root) return held.planner;
    held?.dispose();
    const host = wasmPlannerHost();
    let crossings: Promise<CrossingsFile> | null = null;
    const planner: RoutePlanner = {
        preview: (req) => host.preview(req),
        account: (req) => host.account(req),
        serverTransports: () => host.serverTransports(),
        crossings: () => {
            crossings ??= fetch(asset(`/api/nav/${key}.walk`)).then(async (r) => {
                if (!r.ok) throw new Error(`no walker file (${String(r.status)})`);
                return crossingsOf(readWalkCrossings(new Uint8Array(await r.arrayBuffer())));
            });
            void crossings.catch(() => {
                crossings = null;
            });
            return crossings;
        },
    };
    held = {root, planner, dispose: () => host.dispose()};
    return planner;
}
