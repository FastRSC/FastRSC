import {asset} from "@world3d/api";
import {wasmPlannerHost} from "@world3d/planner/wasmPlannerHost";
import type {CrossingsFile} from "./crossings.ts";
import type {RoutePlanner} from "./walkTo.ts";

let held: {root: string; planner: RoutePlanner; dispose: () => void} | null = null;

/**
 * The page's route planner: nav-web, the map's planner compiled to WebAssembly, in a worker of its own
 * (rsc-map-renderer viewer `wasmPlannerHost`), reading the realm's bake at `root` (its `api/nav/` files) on the first
 * plan, and the bake's crossings beside it (`api/nav/crossings.json`). One for the page; another realm's root replaces
 * it.
 */
export function pagePlanner(root: string): RoutePlanner {
    if (held?.root === root) return held.planner;
    held?.dispose();
    const host = wasmPlannerHost();
    let crossings: Promise<CrossingsFile> | null = null;
    const planner: RoutePlanner = {
        preview: (req) => host.preview(req),
        account: (req) => host.account(req),
        serverTransports: () => host.serverTransports(),
        crossings: () => {
            crossings ??= fetch(asset("/api/nav/crossings.json")).then((r) => {
                if (!r.ok) throw new Error(`no crossings (${r.status})`);
                return r.json() as Promise<CrossingsFile>;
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
